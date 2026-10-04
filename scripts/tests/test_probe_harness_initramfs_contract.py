import copy
import gzip
import hashlib
import io
import json
from pathlib import Path
import stat
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_initramfs_contract as probe
from harness_private_store import Refused


def record(name, body=b"", *, mode=stat.S_IFREG | 0o640, magic=b"070701", inode=1, nlink=1, extra_nuls=0, checksum=None):
    encoded = name.encode("ascii") + b"\0" * (1 + extra_nuls)
    if checksum is None: checksum = sum(body) & 0xffffffff if magic == b"070702" else 0
    values = (inode, mode, 12, 34, nlink, 123, len(body), 0, 0, 0, 0, len(encoded), checksum)
    header = magic + b"".join(f"{v:08x}".encode() for v in values) + encoded
    return header + bytes(-len(header) % 4) + body + bytes(-len(body) % 4)


def archive(*rows):
    return b"".join(rows) + record("TRAILER!!!", mode=0) + bytes(16)


def scan(data):
    output = io.BytesIO()
    result, rows = probe.census(io.BytesIO(data), output)
    return result, rows, output.getvalue()


class InitramfsContractControls(unittest.TestCase):
    def test_public_geometry_fields_extra_name_nuls_and_zero_tail(self):
        data = archive(record("./file", b"abc", extra_nuls=2))
        measured, rows, dataset = scan(data)
        self.assertEqual(rows[0]["name"], "file")
        self.assertEqual((rows[0]["uid"], rows[0]["gid"], rows[0]["mtime"], rows[0]["size"]), (12, 34, 123, 3))
        self.assertEqual(measured["decoded_sha256"], hashlib.sha256(data).hexdigest())
        self.assertEqual(measured["dataset_sha256"], hashlib.sha256(dataset).hexdigest())
        self.assertEqual(measured["post_trailer_zero_bytes"], 16)
        self.assertFalse(measured["host_extraction"])

    def test_crc_is_byte_sum_not_crc32_and_hardlink_groups_are_observed(self):
        measured, rows, _ = scan(archive(record("a", b"abc", magic=b"070702", nlink=2), record("b", nlink=2)))
        self.assertEqual(rows[0]["checksum"], 294)
        self.assertEqual(len(measured["hardlink_groups"]), 1)
        self.assertEqual([r["name"] for r in measured["hardlink_groups"][0]], ["a", "b"])
        with self.assertRaises(Refused): scan(archive(record("a", b"abc", magic=b"070702", checksum=0)))
        with self.assertRaises(Refused): scan(archive(record("a", checksum=1)))

    def test_guest_links_never_resolve_host_and_special_body_refuses(self):
        _, rows, _ = scan(archive(record("lib/link", b"/usr/lib/tool", mode=stat.S_IFLNK | 0o777)))
        self.assertEqual(rows[0]["target"], "/usr/lib/tool")
        for data in (archive(record("link", b"../escape", mode=stat.S_IFLNK | 0o777)),
                     archive(record("fifo", b"a", mode=stat.S_IFIFO | 0o600)),
                     archive(record("link", mode=stat.S_IFLNK | 0o777))):
            with self.assertRaises(Refused): scan(data)

    def test_bad_fields_paths_duplicates_truncation_padding_and_tail_refuse(self):
        good = archive(record("file", b"abc"))
        for data in (good[:-17], b"bad" + good[3:], good[:7] + b"g" + good[8:],
                     archive(record("/file")), archive(record("../file")), archive(record("file"), record("file")),
                     good[:-1] + b"x", record("TRAILER!!!", b"x"), record("TRAILER!!!", checksum=1),
                     archive(record("file", nlink=0))):
            with self.assertRaises(Refused): scan(data)
        altered = bytearray(good); altered[115] = 1
        with self.assertRaises(Refused): scan(bytes(altered))
        with mock.patch.object(probe, "MAX_ENTRIES", 1):
            with self.assertRaises(Refused): scan(good)

    def test_sources_cannot_overreturn_or_smuggle_unbounded_read(self):
        class Bad:
            def read(self, size): return b"x" * (size + 1)
        with self.assertRaises(Refused): probe.census(Bad(), io.BytesIO())
        with self.assertRaises(Refused): probe.Observed(io.BytesIO()).exact(probe.gzip.CHUNK + 1)

    def test_independent_gzip_digest_handles_members_corruption_and_deadline(self):
        a, b = gzip.compress(b"first"), gzip.compress(b"second")
        measured = probe.public_digest(io.BytesIO(a + b), len(a + b), time.monotonic() + 2)
        self.assertEqual(measured, {"decoded_bytes": 11, "decoded_sha256": hashlib.sha256(b"firstsecond").hexdigest(), "members": 2})
        for data in (a[:-1], a[:10] + bytes([a[10] ^ 1]) + a[11:], a + b"junk"):
            with self.assertRaises(Refused): probe.public_digest(io.BytesIO(data), len(data), time.monotonic() + 2)
        with self.assertRaises(Refused): probe.public_digest(io.BytesIO(a), len(a), time.monotonic() - 1)
        with mock.patch.object(probe, "MAX_EXPANDED", 3):
            with self.assertRaises(Refused): probe.public_digest(io.BytesIO(a), len(a), time.monotonic() + 2)

    def test_cancelled_framing_cannot_complete_or_create_dataset_rows(self):
        data = gzip.compress(archive(record("file", b"abc")))
        source = probe.gzip.Reader(io.BytesIO(data), compressed_bytes=len(data), maximum_expanded_bytes=4096,
                                   deadline=time.monotonic() + 2, cancel=lambda: False)
        source.cancel = lambda: True
        output = io.BytesIO()
        with self.assertRaises(Refused): probe.census(source, output)
        self.assertEqual(output.getvalue(), b"")
        self.assertFalse(source.receipt()["complete"])
        self.assertTrue(source.receipt()["refused"])

    def test_public_sample_options_precede_first_path_and_regular_bounds(self):
        row = {"kind": "file", "size": 3, "literal_name": "./file", "name": "file", "body_sha256": "a" * 64}
        self.assertEqual(probe.sample_arguments(row), ["-xOf", "-", "--no-recursion", "./file"])
        for key, bad in (("kind", "symlink"), ("size", True), ("literal_name", "/file"), ("body_sha256", "bad")):
            forged = dict(row); forged[key] = bad
            with self.assertRaises(Refused): probe.sample_arguments(forged)

    def test_private_dataset_rederives_all_geometry_and_typed_counters(self):
        measured, rows, dataset = scan(archive(record("file", b"abc")))
        self.assertEqual(probe.verify_dataset(dataset, measured), rows)
        for key, bad in (("body_bytes", True), ("entries", True), ("decoded_bytes", 999),
                         ("kinds", {"file": 2}), ("kinds", {"file": True}),
                         ("dataset_sha256", "a" * 64), ("hardlink_groups", [[{}]])):
            forged = copy.deepcopy(measured); forged[key] = bad
            with self.assertRaises(Refused): probe.verify_dataset(dataset, forged)
        for key, bad in (("mode", True), ("size", True), ("offset", 4), ("end", 1), ("kind", None),
                         ("target", "/unexpected"), ("body_sha256", "bad")):
            forged = copy.deepcopy(rows); forged[0][key] = bad
            data = (json.dumps(forged[0]) + "\n").encode()
            with self.assertRaises(Refused): probe.verify_dataset(data, measured)

    def test_qualified_census_needs_full_source_storage_public_and_lifecycle(self):
        data = archive(record("one", b"abc"), record("two", b"xyz"))
        observed, _, dataset = scan(data); compressed = gzip.compress(data)
        frame = probe.gzip.Reader(io.BytesIO(compressed), compressed_bytes=len(compressed), maximum_expanded_bytes=probe.MAX_EXPANDED,
                                  deadline=time.monotonic() + 2, cancel=lambda: False)
        while frame.read(probe.gzip.CHUNK): pass
        pin = (len(compressed), hashlib.sha256(compressed).hexdigest())
        row = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True, "group_signals_confirmed": True,
               "output_complete": True, "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False,
               "launch_qualified": False, "cpu_observed_seconds": .1, "final_cpu_observed": True,
               "footprint_max_observed_bytes": 100000, "sample_count": 3, "cpu_guard_seconds": 10,
               "footprint_guard_bytes": 128 * 1024 * 1024, "peak_memory_bytes": None,
               "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
        stream = dict(row, cpu_guard_seconds=30, image_qualified=False, artifact_qualified=False,
                      input_identity_verified=True, input_child_read_bytes=None, input_asset_bytes=pin[0],
                      input_asset_sha256=pin[1], stderr_retained_bytes=0)
        value = {"census": observed, "gzip": frame.receipt(),
                 "public_gzip": probe.public_digest(io.BytesIO(compressed), len(compressed), time.monotonic() + 2),
                 "storage": {"reserved_logical_bytes": probe.DATASET_MAX, "launch_qualified": False,
                             "files": [{"state": "complete", "name": "entries.jsonl", "logical_bytes": len(dataset)}]},
                 "source_identity_qualified": True, "source_bytes": pin[0], "source_sha256": pin[1],
                 "image_qualified": False, "launch_qualified": False}
        result = {"scope": "native-pinned-base-initramfs-contract", "host_profile": "darwin-27.0-arm64",
                  "public_reader": probe.public.PUBLIC_VERSION, "image_qualified": False, "launch_qualified": False,
                  "vm_children": 0, "provider_calls": 0, "stderr_empty": True, "private_dataset_sha_matches": True,
                  "private_dataset_summary_matches": True, "all_public_names_match": True, "public_commands_consumed": 4,
                  "measurement": value, "child": row, "listing_child": stream,
                  "samples": [{"name": name, "bytes": 3, "sha256": "a" * 64,
                               "public_body_sha_matches": True, "child": stream} for name in ("one", "two")]}
        with mock.patch.object(probe, "PIN", pin):
            self.assertTrue(probe.qualifies(result))
            for path, bad in (("public_commands_consumed", False), ("vm_children", False), ("private_dataset_summary_matches", False),
                              ("measurement.source_identity_qualified", False), ("measurement.gzip.complete", False),
                              ("measurement.public_gzip.decoded_sha256", "a" * 64), ("measurement.census.maximum_read_bytes", True),
                              ("measurement.storage.reserved_logical_bytes", True), ("child.direct_child_reaped", False),
                              ("listing_child.child_exit", 1)):
                forged = copy.deepcopy(result); forged["initramfs_contract_qualified"] = True
                current = forged; parts = path.split(".")
                for part in parts[:-1]: current = current[part]
                current[parts[-1]] = bad
                self.assertFalse(probe.qualifies(forged), path)

    def test_worker_receipts_require_direct_metrics_and_streamed_pin(self):
        row = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True, "group_signals_confirmed": True,
               "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False, "output_complete": True,
               "launch_qualified": False, "image_qualified": False, "artifact_qualified": False,
               "cpu_observed_seconds": .1, "final_cpu_observed": True, "footprint_max_observed_bytes": 100000,
               "sample_count": 3, "cpu_guard_seconds": 10, "footprint_guard_bytes": 128 * 1024 * 1024,
               "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
        self.assertTrue(probe.child_ok(row))
        for key, bad in (("child_exit", False), ("sample_count", True), ("direct_child_reaped", False),
                         ("cpu_observed_seconds", None), ("peak_memory_bytes", 1), ("footprint_max_observed_bytes", True)):
            forged = dict(row); forged[key] = bad
            self.assertFalse(probe.child_ok(forged), key)
        row.update(cpu_guard_seconds=30, input_identity_verified=True, input_child_read_bytes=None,
                   input_asset_bytes=probe.PIN[0], input_asset_sha256=probe.PIN[1], output_complete=True, stderr_retained_bytes=0)
        self.assertTrue(probe.child_ok(row, streamed=True))
        for key, bad in (("input_asset_bytes", True), ("input_identity_verified", False), ("output_complete", False)):
            forged = dict(row); forged[key] = bad
            self.assertFalse(probe.child_ok(forged, streamed=True), key)


if __name__ == "__main__": unittest.main()
