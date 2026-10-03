from dataclasses import replace
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_newc_stream as newc
import probe_harness_newc_stream as probe
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_tar_stream import Entry
from project_env import local_directory


def entry(name="file", kind="file", size=3, target="", stamp=123000000000):
    return Entry(name, kind, 0o640, 12, 34, size, stamp, target)


def decode_fixed(data):
    """Independent fixture inspection by published 110-byte header positions."""
    rows, offset = [], 0
    while offset < len(data):
        assert offset % 4 == 0 and data[offset:offset + 6] == b"070701"
        fields = [int(data[offset + 6 + 8*i:offset + 14 + 8*i], 16) for i in range(13)]
        offset += 110
        name = data[offset:offset + fields[11]]
        assert name[-1:] == b"\0"
        offset += fields[11]
        offset = (offset + 3) // 4 * 4
        body = data[offset:offset + fields[6]]
        offset += fields[6]
        offset = (offset + 3) // 4 * 4
        rows.append((name[:-1].decode(), fields, body))
    assert offset == len(data)
    return rows


class NewcStreamControls(unittest.TestCase):
    def setUp(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        self.temp = tempfile.TemporaryDirectory(dir=parent)
        self.path = Path(self.temp.name)
        self.root = store.Directory.root(self.path)
        self.work = self.root.walk("work", create=True, private=True)

    def tearDown(self):
        self.work.close(); self.root.close(); self.temp.cleanup()

    def plan(self, entries, **limits):
        options = {"maximum_entries": 16, "maximum_output_bytes": 4096, "timestamp_precision": "exact-seconds"}
        options.update(limits)
        return newc.Plan(entries, **options)

    def emit(self, entries, bodies, **limits):
        plan = self.plan(entries, **limits)
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        with files.file("archive", maximum=4096) as output:
            emitter = newc.Emitter(plan, output, deadline=time.monotonic() + 2, cancel=lambda: False)
            while True:
                current = emitter.next_entry()
                if current is None:
                    break
                if current.kind == "file":
                    emitter.write_body(bodies[current.name])
            emitter.finish()
        return plan, emitter.receipt(), files.receipt(), (self.path / "work/archive").read_bytes()

    def test_published_header_fields_body_alignment_and_trailer(self):
        plan, result, storage, data = self.emit([entry()], {"file": b"abc"})
        rows = decode_fixed(data)
        self.assertEqual(rows[0], ("file", [1, 0o100640, 12, 34, 1, 123, 3, 0, 0, 0, 0, 5, 0], b"abc"))
        self.assertEqual(rows[1], ("TRAILER!!!", [2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 11, 0], b""))
        self.assertEqual(len(data), plan.encoded_bytes)
        self.assertTrue(result["complete"])
        self.assertEqual(result["encoded_bytes_known_written"], len(data))
        self.assertFalse(result["source_identity_qualified"])
        self.assertFalse(result["image_qualified"])
        self.assertFalse(result["launch_qualified"])
        self.assertEqual(storage["files"][0]["state"], "complete")
        self.assertEqual((self.path / "work/archive").stat().st_mode & 0o777, 0o600)

    def test_known_hardlink_group_and_literal_guest_symlink(self):
        records = [entry(), entry("alias", "hardlink", 0, "file"), entry("absolute", "symlink", 0, "/file"),
                   entry("dir", "directory", 0)]
        _, _, _, data = self.emit(records, {"file": b"abc"})
        rows = decode_fixed(data)
        self.assertEqual(rows[0][1][0:1] + rows[0][1][4:5], [1, 2])
        self.assertEqual(rows[1][1][0:1] + rows[1][1][4:5], [1, 2])
        self.assertEqual(rows[1][2], b"")
        self.assertEqual(rows[2][1][1], 0o120640)
        self.assertEqual(rows[2][2], b"/file")
        self.assertEqual(rows[3][1][1], 0o040640)
        self.assertEqual(rows[3][1][4], 2)

    def test_explicit_timestamp_precision_before_any_output(self):
        fractional = entry(stamp=123123456789)
        with self.assertRaises(store.Refused):
            self.plan([fractional])
        plan, result, _, data = self.emit([fractional], {"file": b"abc"}, timestamp_precision="seconds-floor")
        self.assertEqual(decode_fixed(data)[0][1][5], 123)
        self.assertEqual(result["fractional_timestamps_floored"], 1)
        self.assertEqual(plan.timestamp_precision, "seconds-floor")
        with self.assertRaises(store.Refused):
            self.plan([entry()], timestamp_precision="implicit")

    def test_invalid_fields_and_known_link_topology_before_creation(self):
        invalid = [replace(entry(), mode=True), replace(entry(), uid=-1), replace(entry(), gid=2**32),
                   replace(entry(), size=newc.MAX_BODY + 1), replace(entry(), mtime_ns=True),
                   replace(entry(), mtime_ns=2**32 * 1000000000), entry("/", "directory", 0),
                   entry("TRAILER!!!", "file", 0), entry("./", "directory", 0), entry("../x"),
                   entry("pipe", "fifo", 0), entry("root", "directory", 1), entry("sym", "symlink", 1, "/file"),
                   entry("file", target="target")]
        for value in invalid:
            with self.subTest(value=value), self.assertRaises(store.Refused):
                self.plan([value])
        for records in ([entry(), entry()], [entry("alias", "hardlink", 0, "file"), entry()],
                        [entry(), replace(entry("alias", "hardlink", 0, "file"), uid=1)],
                        [entry("link", "symlink", 0, "/dir"), entry("link/child")],
                        [entry("link/child"), entry("link", "symlink", 0, "/dir")]):
            with self.assertRaises(store.Refused):
                self.plan(records)

    def test_finite_count_and_exact_encoded_output_reservation(self):
        plan = self.plan([entry()])
        self.assertEqual(self.plan([entry()], maximum_output_bytes=plan.encoded_bytes).encoded_bytes, plan.encoded_bytes)
        for limits in ({"maximum_entries": True}, {"maximum_entries": 0}, {"maximum_entries": 1},
                       {"maximum_output_bytes": plan.encoded_bytes - 1}, {"maximum_output_bytes": False}):
            records = [entry(), entry("second")] if limits.get("maximum_entries") == 1 else [entry()]
            with self.assertRaises(store.Refused):
                self.plan(records, **limits)
        empty = self.plan([])
        self.assertEqual(empty.encoded_bytes, 124)

    def test_incomplete_and_oversized_body_poison_retained_output(self):
        for case in ("incomplete", "oversized", "next"):
            with self.work.walk(case, create=True, private=True) as work:
                files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
                with self.assertRaises(store.Refused):
                    with files.file("archive", maximum=4096) as output:
                        emitter = newc.Emitter(self.plan([entry()]), output, deadline=time.monotonic() + 2, cancel=lambda: False)
                        emitter.next_entry()
                        emitter.write_body(b"a")
                        if case == "oversized":
                            emitter.write_body(b"toolong")
                        elif case == "next":
                            emitter.next_entry()
                        else:
                            emitter.finish()
                self.assertTrue(emitter.receipt()["refused"])
                self.assertFalse(emitter.receipt()["complete"])
                self.assertEqual(files.receipt()["files"][0]["state"], "retained-incomplete")
                self.assertTrue(output.closed)
                with self.assertRaises(store.Refused):
                    emitter.finish()

    def test_cancelled_expired_and_wrong_output_refuse(self):
        with self.assertRaises(store.Refused):
            newc.Emitter(self.plan([entry()]), mock.Mock(), deadline=time.monotonic() + 2, cancel=lambda: False)
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        with files.file("archive", maximum=4096) as output:
            for deadline, cancel in ((float("nan"), lambda: False), (time.monotonic() + 2, None),
                                     (time.monotonic() - 1, lambda: False), (time.monotonic() + 2, lambda: True)):
                with self.assertRaises(store.Refused):
                    newc.Emitter(self.plan([entry()]), output, deadline=deadline, cancel=cancel)
            stopped = [False]
            emitter = newc.Emitter(self.plan([entry()]), output, deadline=time.monotonic() + 2, cancel=lambda: stopped[0])
            stopped[0] = True
            with mock.patch.object(output, "write") as write:
                with self.assertRaises(store.Refused):
                    emitter.next_entry()
                write.assert_not_called()

    def test_partial_real_write_error_retains_accounting_and_closes(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        real_write = os.write
        calls = [0]
        def partial(fd, data):
            calls[0] += 1
            if calls[0] == 1:
                return real_write(fd, data[:2])
            raise OSError("synthetic partial write")
        with self.assertRaises(store.Refused):
            with files.file("archive", maximum=4096) as output:
                emitter = newc.Emitter(self.plan([entry()]), output, deadline=time.monotonic() + 2, cancel=lambda: False)
                with mock.patch("harness_prepared_storage.os.write", side_effect=partial):
                    emitter.next_entry()
        row = files.receipt()["files"][0]
        self.assertEqual(row["known_written_bytes"], 2)
        self.assertEqual(emitter.receipt()["encoded_bytes_known_written"], 2)
        self.assertEqual(emitter.receipt()["encoded_bytes_complete_chunks"], 0)
        self.assertEqual(row["state"], "retained-incomplete")
        self.assertFalse(emitter.receipt()["complete"])
        self.assertEqual((self.path / "work/archive").stat().st_size, 2)
        self.assertTrue(output.closed)


    def test_public_reader_judge_refuses_missing_or_forged_evidence(self):
        import copy
        result = {"scope": "native-synthetic-newc-public-reader", "host_profile": "darwin-arm64",
                  "launch_qualified": False, "image_qualified": False, "vm_children": 0, "provider_calls": 0,
                  "public_reader": "bsdtar 3.5.3 - libarchive 3.7.4 zlib/1.2.12 liblzma/5.4.3 bz2lib/1.0.8",
                  "public_commands_consumed": 4, "fixture_body_sha256": probe.hashlib.sha256(probe.BODY).hexdigest(),
                  "public_names_match": True, "public_hardlink_seen": True,
                  "public_guest_absolute_link_seen": True, "public_regular_body_matches": True,
                  "representation": {"complete": True, "refused": False, "timestamp_precision": "exact-seconds",
                    "entries_started": 4, "encoded_bytes_known_written": 620, "encoded_bytes_planned": 620,
                    "image_qualified": False, "source_identity_qualified": False, "launch_qualified": False},
                  "storage": {"files": [{"state": "complete", "logical_bytes": 620}]},
                  "newc_public_reader_qualified": False}
        self.assertTrue(probe.qualifies(result))
        for field, value in (("public_names_match", False), ("public_hardlink_seen", False),
                             ("public_guest_absolute_link_seen", False), ("public_regular_body_matches", False),
                             ("vm_children", False), ("public_commands_consumed", True), ("fixture_body_sha256", "wrong"),
                             ("public_reader", "unknown"), ("image_qualified", True)):
            forged = copy.deepcopy(result); forged["newc_public_reader_qualified"] = True
            forged[field] = value
            self.assertFalse(probe.qualifies(forged))
        for field, value in (("entries_started", True), ("complete", False), ("encoded_bytes_known_written", 1),
                             ("source_identity_qualified", True), ("encoded_bytes_known_written", None)):
            forged = copy.deepcopy(result)
            forged["representation"][field] = value
            self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({"newc_public_reader_qualified": True}))


if __name__ == "__main__":
    unittest.main()
