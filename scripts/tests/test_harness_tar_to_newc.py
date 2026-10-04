from dataclasses import replace
import copy
import gzip
import hashlib
import io
from pathlib import Path
import sys
import tarfile
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_tar_to_newc as codec
import probe_harness_tar_to_newc as probe
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset
import harness_tar_stream as tar
from project_env import local_directory


def fixture(*, fractional=False, body=b"verified body", symlink=True):
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w", format=tarfile.PAX_FORMAT) as archive:
        for name, kind, target in ((".", tarfile.DIRTYPE, ""), ("file", tarfile.REGTYPE, ""),
                                   ("alias", tarfile.LNKTYPE, "file"), ("link", tarfile.SYMTYPE, "/file")):
            if not symlink and name == "link":
                continue
            member = tarfile.TarInfo(name)
            member.type, member.mode, member.uid, member.gid = kind, 0o750, 12, 34
            member.mtime, member.linkname = 123.25 if fractional else 123, target
            member.size = len(body) if kind == tarfile.REGTYPE else 0
            archive.addfile(member, io.BytesIO(body) if kind == tarfile.REGTYPE else None)
    return gzip.compress(output.getvalue())


class TarToNewcControls(unittest.TestCase):
    def setUp(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        self.temp = tempfile.TemporaryDirectory(dir=parent)
        self.root = store.Directory.root(Path(self.temp.name))
        self.work = self.root.walk("work", create=True, private=True)
        self.files = PreparedFiles(self.work, maximum_logical_bytes=1024 * 1024, maximum_files=2)

    def tearDown(self):
        self.work.close(); self.root.close(); self.temp.cleanup()

    def asset(self, data=None):
        data = fixture() if data is None else data
        self.work.create_file("source.gz", data)
        return PinnedAsset(self.work, "source.gz", (len(data), hashlib.sha256(data).hexdigest()))

    def convert(self, asset, **options):
        limits = {"maximum_output_bytes": 1024 * 1024, "timestamp_precision": "exact-seconds",
                  "deadline": time.monotonic() + 5, "cancel": lambda: False}
        limits.update(options)
        return codec.convert(asset, self.files, "archive.cpio", **limits)

    def test_pinned_two_pass_body_metadata_links_and_private_readback(self):
        with self.asset() as asset:
            result = self.convert(asset)
        self.assertTrue(result["complete"])
        self.assertTrue(result["source_identity_qualified"])
        self.assertEqual((result["entries"], result["file_body_bytes"]), (4, 13))
        self.assertEqual(result["readback"]["represented_dataset_sha256"], result["source_dataset_sha256"])
        self.assertEqual(result["readback"]["encoded_bytes"], result["storage"]["reserved_logical_bytes"])
        self.assertLessEqual(result["readback"]["maximum_read_bytes"], 65536)
        for value in (result, result["representation"], result["readback"]):
            self.assertFalse(value["image_qualified"]); self.assertFalse(value["launch_qualified"])
        self.assertFalse(result["representation"]["source_identity_qualified"])
        for value in (result["first_pass"], result["second_pass"]):
            self.assertTrue(value["tar"]["complete"]); self.assertTrue(value["gzip"]["complete"])
        self.assertEqual(self.files.receipt()["files"][0]["state"], "complete")

    def test_precision_and_output_extent_refuse_before_creation(self):
        with self.asset(fixture(fractional=True)) as asset:
            with self.assertRaises(store.Refused):
                self.convert(asset)
            with self.assertRaises(store.Refused):
                self.convert(asset, maximum_output_bytes=124, timestamp_precision="seconds-floor")
            self.assertEqual(self.files.receipt()["files"], [])
            result = self.convert(asset, timestamp_precision="seconds-floor")
            self.assertEqual(result["representation"]["fractional_timestamps_floored"], 4)
            self.assertEqual(result["readback"]["fractional_timestamps_floored"], 4)
            self.assertNotEqual(result["readback"]["represented_dataset_sha256"], result["source_dataset_sha256"])

    def test_bad_framing_cancel_and_invalid_contract_before_output(self):
        corrupt = bytearray(fixture()); corrupt[-8] ^= 1
        with self.asset(bytes(corrupt)) as asset:
            for options in ({}, {"cancel": lambda: True}, {"maximum_output_bytes": True},
                            {"deadline": float("nan")}, {"timestamp_precision": "implicit"}):
                with self.assertRaises(store.Refused):
                    self.convert(asset, **options)
        self.assertEqual(self.files.receipt()["files"], [])

    def test_changed_held_source_refuses_before_output(self):
        with self.asset() as asset:
            fd = codec.os.open("source.gz", codec.os.O_WRONLY, dir_fd=self.work.fd)
            try:
                codec.os.write(fd, b"changed")
            finally:
                codec.os.close(fd)
            with self.assertRaises(store.Refused):
                self.convert(asset)
        self.assertEqual(self.files.receipt()["files"], [])

    def test_changed_body_second_pass_keeps_partial_without_trailer(self):
        original, calls = tar.Reader.read_body, 0

        def changed(reader, size):
            nonlocal calls
            data = original(reader, size)
            if data:
                calls += 1
                if calls == 2:
                    return bytes([data[0] ^ 1]) + data[1:]
            return data

        with self.asset() as asset, mock.patch.object(tar.Reader, "read_body", changed):
            with self.assertRaisesRegex(store.Refused, "second-pass body"):
                self.convert(asset)
        retained = self.files.receipt()["files"][0]
        self.assertEqual(retained["state"], "retained-incomplete")
        self.assertGreater(retained["known_written_bytes"], 0)
        self.assertNotIn(b"TRAILER!!!", self.work.read_file("archive.cpio"))

    def test_changed_metadata_and_extra_entry_second_pass_refuse(self):
        # Each test instance uses one distinct output, preserving prior evidence.
        original = codec.scan
        def changed(*args, **kwargs):
            snapshot = original(*args, **kwargs)
            entries = list(snapshot.entries)
            entries[0] = replace(entries[0], uid=99)
            return replace(snapshot, entries=tuple(entries))
        with self.asset() as asset, mock.patch.object(codec, "scan", changed):
            with self.assertRaisesRegex(store.Refused, "metadata/order"):
                self.convert(asset)
        self.assertEqual(self.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_incomplete_second_pass_withholds_trailer(self):
        original = codec.scan
        def shortened(*args, **kwargs):
            snapshot = original(*args, **kwargs)
            return replace(snapshot, entries=snapshot.entries[:-1], body_digests=snapshot.body_digests[:-1])
        with self.asset() as asset, mock.patch.object(codec, "scan", shortened):
            with self.assertRaisesRegex(store.Refused, "extra entry"):
                self.convert(asset)
        self.assertNotIn(b"TRAILER!!!", self.work.read_file("archive.cpio"))

    def test_cancellation_after_first_body_retains_partial(self):
        def cancelled():
            entries = self.files.entries
            return bool(entries and entries["archive.cpio"]["known_written_bytes"] > 240)
        with self.asset() as asset:
            with self.assertRaises(store.Refused):
                self.convert(asset, cancel=cancelled)
        self.assertEqual(self.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_private_readback_detects_body_field_padding_trailer_and_extent_corruption(self):
        with self.asset() as asset:
            snapshot = codec.scan(asset, deadline=time.monotonic() + 5, cancel=lambda: False)
            result = self.convert(asset)
        data = self.work.read_file("archive.cpio")
        positions = (6, 22, data.index(b"verified body"), data.index(b"file\0") + 5, data.index(b"TRAILER!!!"))
        for index, position in enumerate(positions):
            modified = bytearray(data); modified[position] ^= 1
            name = "bad" + str(index)
            self.work.create_file(name, bytes(modified))
            with self.assertRaises(store.Refused):
                codec.inspect(self.work, name, snapshot, expected_bytes=len(data), deadline=time.monotonic() + 5, cancel=lambda: False)
        self.work.create_file("extended", data + b"\0")
        with self.assertRaises(store.Refused):
            codec.inspect(self.work, "extended", snapshot, expected_bytes=result["readback"]["encoded_bytes"],
                          deadline=time.monotonic() + 5, cancel=lambda: False)

    def test_private_output_mode_and_symlink_refuse_readback(self):
        with self.asset() as asset:
            snapshot = codec.scan(asset, deadline=time.monotonic() + 5, cancel=lambda: False)
            result = self.convert(asset)
        path = Path(self.temp.name) / "work/archive.cpio"
        path.chmod(0o644)
        with self.assertRaises(store.Refused):
            codec.inspect(self.work, "archive.cpio", snapshot, expected_bytes=result["readback"]["encoded_bytes"],
                          deadline=time.monotonic() + 5, cancel=lambda: False)
        codec.os.symlink("archive.cpio", Path(self.temp.name) / "work/link.cpio")
        with self.assertRaises(OSError):
            codec.inspect(self.work, "link.cpio", snapshot, expected_bytes=result["readback"]["encoded_bytes"],
                          deadline=time.monotonic() + 5, cancel=lambda: False)

    def test_large_body_calls_stay_bounded(self):
        original, requests = codec.os.read, []
        def observed(fd, size):
            requests.append(size)
            self.assertLessEqual(size, 65536)
            return original(fd, size)
        with self.asset(fixture(body=b"x" * 200000)) as asset, mock.patch.object(codec.os, "read", observed):
            result = self.convert(asset)
        self.assertEqual(result["file_body_bytes"], 200000)
        self.assertIn(65536, requests)

    def test_second_pass_pin_disagreement_withholds_trailer(self):
        original, calls = codec.PinnedSource.verify, 0
        def refused(source):
            nonlocal calls
            calls += 1
            if calls == 2:
                raise store.Refused("consumed source pin disagreement")
            return original(source)
        with self.asset() as asset, mock.patch.object(codec.PinnedSource, "verify", refused):
            with self.assertRaisesRegex(store.Refused, "source pin"):
                self.convert(asset)
        self.assertNotIn(b"TRAILER!!!", self.work.read_file("archive.cpio"))
        self.assertEqual(self.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_readback_held_file_stamp_changes_even_when_bytes_do_not(self):
        with self.asset() as asset:
            snapshot = codec.scan(asset, deadline=time.monotonic() + 5, cancel=lambda: False)
            result = self.convert(asset)
        original = codec.os.read
        def changed(fd, size):
            if size == 1:
                writer = codec.os.open("archive.cpio", codec.os.O_WRONLY, dir_fd=self.work.fd)
                try:
                    codec.os.write(writer, b"0")
                finally:
                    codec.os.close(writer)
            return original(fd, size)
        with mock.patch.object(codec.os, "read", changed):
            with self.assertRaisesRegex(store.Refused, "changed during inspection"):
                codec.inspect(self.work, "archive.cpio", snapshot, expected_bytes=result["readback"]["encoded_bytes"],
                              deadline=time.monotonic() + 5, cancel=lambda: False)

    def test_public_samples_disable_directory_recursion_and_measure_literal_lengths(self):
        samples = probe.SAMPLES[probe.ALPINE]
        names = b"\n".join(item[0].encode() for item in samples) + b"\n"
        metadata = "\n".join(f"{mode} 1 {uid} {gid} {size} Jan 1 2026 {name}" +
                             (" -> libz.so.1.3.2" if name == "usr/lib/libz.so.1" else
                              " -> /bin/busybox" if name == "usr/bin/yes" else "")
                             for name, mode, uid, gid, size in samples).encode() + b"\n"
        self.assertEqual(samples[0][-1], len("libz.so.1.3.2"))
        with mock.patch.object(probe, "bounded_command", side_effect=[(names, b""), (metadata, b""), (b"3.24.2\n", b"")]) as run:
            result = probe.public_samples("/usr/bin/tar", self.work, probe.ALPINE)
        self.assertTrue(all(result[key] for key in ("sample_names_match", "sample_metadata_match", "literal_guest_links_match", "sample_body_matches")))
        self.assertIn("--no-recursion", run.call_args_list[0].args[0])
        self.assertIn("--no-recursion", run.call_args_list[1].args[0])

    def test_prefix_preserves_bodies_ids_times_and_literal_links_rebases_known_hardlinks(self):
        with self.asset(fixture(fractional=True)) as asset:
            original = codec.scan(asset, deadline=time.monotonic() + 5, cancel=lambda: False)
            result = self.convert(asset, entry_prefix="opt/codex", expected_dataset_digest=original.dataset_digest,
                                  timestamp_precision="seconds-floor")
        data = self.work.read_file("archive.cpio")
        for name in (b"opt/codex\0", b"opt/codex/file\0", b"opt/codex/alias\0", b"opt/codex/link\0"):
            self.assertIn(name, data)
        self.assertIn(b"/file", data)
        self.assertEqual(result["source_dataset_sha256"], original.dataset_digest)
        self.assertNotEqual(result["transformed_dataset_sha256"], original.dataset_digest)
        self.assertEqual(result["readback"]["fractional_timestamps_floored"], 4)
        self.assertTrue(result["literal_symlinks_preserved"])
        self.assertFalse(result["source_names_preserved"])
        self.assertFalse(result["image_qualified"])

    def test_expected_metadata_mismatch_and_invalid_prefix_refuse_before_output(self):
        with self.asset() as asset:
            with self.assertRaisesRegex(store.Refused, "dataset pin"):
                self.convert(asset, entry_prefix="opt/codex", expected_dataset_digest="a" * 64)
            for prefix, digest in (("elsewhere", "a" * 64), (True, "a" * 64),
                                   ("opt/codex", None), ("opt/codex", True), (None, "not-a-digest")):
                with mock.patch.object(codec, "scan", side_effect=AssertionError("scan started")):
                    with self.assertRaises(store.Refused):
                        self.convert(asset, entry_prefix=prefix, expected_dataset_digest=digest)
        self.assertEqual(self.files.receipt()["files"], [])

    def test_prefixed_second_pass_compares_original_source_metadata_before_trailer(self):
        original = codec.scan
        def changed(*args, **kwargs):
            snapshot = original(*args, **kwargs)
            entries = list(snapshot.entries); entries[0] = replace(entries[0], uid=99)
            return replace(snapshot, entries=tuple(entries))
        with self.asset() as asset:
            digest = original(asset, deadline=time.monotonic() + 5, cancel=lambda: False).dataset_digest
            with mock.patch.object(codec, "scan", changed):
                with self.assertRaisesRegex(store.Refused, "metadata/order"):
                    self.convert(asset, entry_prefix="opt/codex", expected_dataset_digest=digest)
        self.assertEqual(self.files.receipt()["files"][0]["state"], "retained-incomplete")
        self.assertNotIn(b"TRAILER!!!", self.work.read_file("archive.cpio"))

    def test_prefix_that_exceeds_guest_path_bound_refuses_before_output(self):
        original = codec.scan
        def extended(*args, **kwargs):
            snapshot = original(*args, **kwargs)
            entries = (replace(snapshot.entries[0], name="x" * 1024),)
            return replace(snapshot, entries=entries, body_digests=snapshot.body_digests[:1])
        with self.asset() as asset, mock.patch.object(codec, "scan", extended):
            snapshot = extended(asset, deadline=time.monotonic() + 5, cancel=lambda: False)
            with self.assertRaises(store.Refused):
                self.convert(asset, entry_prefix="opt/codex", expected_dataset_digest=snapshot.dataset_digest)
        self.assertEqual(self.files.receipt()["files"], [])

    def test_judge_consumes_typed_source_readback_and_child_evidence(self):
        with self.asset() as asset:
            conversion = self.convert(asset, maximum_output_bytes=codec.newc.MAX_OUTPUT, timestamp_precision="seconds-floor")
        child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True,
                 "group_signals_confirmed": True, "output_complete": True, "final_cpu_observed": True,
                 "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False,
                 "launch_qualified": False, "cpu_observed_seconds": 0.1, "footprint_max_observed_bytes": 1000000,
                 "sample_count": 2, "cpu_guard_seconds": 30, "footprint_guard_bytes": 256 * 1024 * 1024,
                 "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
        public = {"scope": "fixed-public-os-reader-samples", "commands_consumed": 3,
                  "sample_names_match": True, "sample_metadata_match": True, "literal_guest_links_match": True,
                  "sample_body_matches": True, "host_extraction": False, "cpu_memory_accounting": None}
        result = {"scope": "native-pinned-tar-to-newc", "host_profile": "darwin-27.0-arm64", "public_reader": probe.PUBLIC_VERSION,
                  "image_qualified": False, "launch_qualified": False, "vm_children": 0, "provider_calls": 0,
                  "public_commands_consumed": 7, "assets": {}, "conversion_qualified": False}
        expected = {}
        for name in probe.NAMES:
            value = copy.deepcopy(conversion)
            value.update(name=name, source_bytes=probe.ASSETS[name][0], source_sha256=probe.ASSETS[name][1])
            value["storage"]["files"][0]["name"] = "converted.cpio"
            for phase in ("first_pass", "second_pass"):
                value[phase]["gzip"]["compressed_read_bytes"] = probe.ASSETS[name][0]
            expected[name] = (4, 13, conversion["readback"]["encoded_bytes"], 0, conversion["source_dataset_sha256"],
                              conversion["readback"]["represented_dataset_sha256"])
            result["assets"][name] = {"conversion": value, "child": copy.deepcopy(child), "public_samples": dict(public),
                                      "private_output_reverified": True, "stderr_empty": True}
        with mock.patch.object(probe, "EXPECTED", expected):
            self.assertTrue(probe.qualifies(result))
            for path, bad in (("conversion.entries", True), ("conversion.source_identity_qualified", False),
                              ("conversion.source_dataset_sha256", "a" * 64), ("conversion.first_pass.tar.complete", False),
                              ("conversion.second_pass.gzip.compressed_read_bytes", True),
                              ("conversion.representation.maximum_output_bytes", conversion["readback"]["encoded_bytes"]),
                              ("conversion.representation.encoded_bytes_planned", True),
                              ("conversion.readback.represented_dataset_sha256", "b" * 64), ("conversion.readback.complete", False),
                              ("private_output_reverified", False), ("child.child_exit", False), ("child.direct_child_reaped", False),
                              ("child.cpu_observed_seconds", float("nan")), ("child.footprint_max_observed_bytes", True),
                              ("child.process_tree_memory_bytes", 1), ("public_samples.sample_body_matches", False),
                              ("public_samples.commands_consumed", True), ("public_samples.host_extraction", True)):
                forged = copy.deepcopy(result); forged["conversion_qualified"] = True
                target = forged["assets"][probe.ALPINE]
                parts = path.split(".")
                for part in parts[:-1]:
                    target = target[part]
                target[parts[-1]] = bad
                self.assertFalse(probe.qualifies(forged), path)
            self.assertFalse(probe.qualifies({"conversion_qualified": True}))


if __name__ == "__main__":
    unittest.main()
