import copy
import io
from pathlib import Path
import sys
import tarfile
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_tar_stream as stream
import probe_harness_tar_stream as probe
from harness_private_store import Refused


def tar_bytes(entries, fmt=tarfile.USTAR_FORMAT):
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w", format=fmt) as archive:
        for name, kind, content in entries:
            member = tarfile.TarInfo(name); member.type = kind; member.mtime = 123
            if kind in (tarfile.LNKTYPE, tarfile.SYMTYPE):
                member.linkname = content
                archive.addfile(member)
            else:
                member.size = len(content)
                archive.addfile(member, io.BytesIO(content))
    return output.getvalue()


def patch_header(data, offset, replacement):
    modified = bytearray(data)
    modified[offset:offset + len(replacement)] = replacement
    modified[148:156] = b" " * 8
    checksum = sum(modified[:512])
    modified[148:156] = ("%06o\0 " % checksum).encode()
    return bytes(modified)


class ShortSource(io.BytesIO):
    def read(self, size):
        return super().read(min(size, 7))


class TarStreamControls(unittest.TestCase):
    def reader(self, data, **limits):
        options = {"maximum_archive_bytes": 1024 * 1024, "maximum_body_bytes": 256 * 1024,
                   "maximum_entries": 32, "maximum_headers": 64, "maximum_metadata_bytes": 1024,
                   "deadline": time.monotonic() + 5, "cancel": lambda: False}
        options.update(limits)
        return stream.Reader(ShortSource(data), **options)

    def drain(self, reader):
        entries = []
        while True:
            entry = reader.next_entry()
            if entry is None:
                return entries
            body = bytearray()
            while True:
                chunk = reader.read_body(31)
                self.assertLessEqual(len(chunk), 31)
                if not chunk:
                    break
                body.extend(chunk)
            entries.append((entry, bytes(body)))

    def refuses(self, data, **limits):
        reader = self.reader(data, **limits)
        with self.assertRaises(Refused):
            self.drain(reader)
        self.assertTrue(reader.failed)
        self.assertFalse(reader.receipt()["complete"])
        with self.assertRaises(Refused):
            reader.next_entry()
        return reader

    def test_public_ustar_gnu_and_pax_time_preserve_metadata_body(self):
        for fmt in (tarfile.USTAR_FORMAT, tarfile.GNU_FORMAT, tarfile.PAX_FORMAT):
            output = io.BytesIO()
            with tarfile.open(fileobj=output, mode="w", format=fmt) as archive:
                member = tarfile.TarInfo("./file"); member.size = 9
                member.mode, member.uid, member.gid = 0o750, 12, 34
                member.mtime = 123.25 if fmt == tarfile.PAX_FORMAT else 123
                archive.addfile(member, io.BytesIO(b"body-data"))
            reader = self.reader(output.getvalue())
            rows = self.drain(reader)
            self.assertEqual(len(rows), 1)
            entry, body = rows[0]
            self.assertEqual((entry.name, entry.kind, entry.mode, entry.uid, entry.gid, entry.size, entry.target),
                             ("file", "file", 0o750, 12, 34, 9, ""))
            self.assertEqual(entry.mtime_ns, 123250000000 if fmt == tarfile.PAX_FORMAT else 123000000000)
            self.assertEqual(body, b"body-data")
            self.assertTrue(reader.receipt()["complete"])
            self.assertFalse(reader.receipt()["launch_qualified"])

    def test_public_ustar_prefix_and_header_admission_witness_bound(self):
        name = "part/" * 20 + "file"
        rows = self.drain(self.reader(tar_bytes([(name, tarfile.REGTYPE, b"body")])))
        self.assertEqual((rows[0][0].name, rows[0][1]), (name, b"body"))
        data = tar_bytes([("first", tarfile.REGTYPE, b""), ("second", tarfile.REGTYPE, b"")])
        reader = self.reader(data, maximum_headers=1)
        self.assertEqual(reader.next_entry().name, "first")
        with mock.patch.object(stream, "header_entry") as parse:
            with self.assertRaises(Refused):
                reader.next_entry()
            parse.assert_not_called()
        self.assertEqual(reader.receipt()["header_count"], 1)
        self.assertEqual(reader.receipt()["nonzero_header_blocks_observed"], 2)
        for header in (None, "x" * 512, b"x" * 511):
            with self.assertRaises(Refused):
                stream.header_entry(header)

    def test_guest_root_absolute_relative_links_and_backward_hardlink(self):
        data = tar_bytes([("./", tarfile.DIRTYPE, b""), ("bin", tarfile.DIRTYPE, b""),
                          ("bin/tool", tarfile.REGTYPE, b"abc"), ("bin/alias", tarfile.LNKTYPE, "./bin/tool"),
                          ("usr/bin/applet", tarfile.SYMTYPE, "/bin/tool"),
                          ("lib/relative", tarfile.SYMTYPE, "../bin/tool")])
        rows = self.drain(self.reader(data))
        self.assertEqual([entry.target for entry, _ in rows], ["", "", "", "bin/tool", "/bin/tool", "../bin/tool"])
        self.assertEqual([body for _, body in rows], [b"", b"", b"abc", b"", b"", b""])
        self.assertEqual(rows[0][0].name, ".")

    def test_absolute_entry_names_traversal_git_and_invalid_root_types(self):
        for name in ("/", "/absolute", "../x", "a/../x", "a/.git/x", "a//b", "a\\b"):
            self.refuses(tar_bytes([(name, tarfile.DIRTYPE, b"")]))
        for name in ("./", "file/"):
            self.refuses(tar_bytes([(name, tarfile.REGTYPE, b"")]))
        for target in ("../../outside", "/../../outside", "../.git/x"):
            self.refuses(tar_bytes([("lib/link", tarfile.SYMTYPE, target)]))

    def test_duplicates_and_ancestor_conflicts_in_both_orders(self):
        for entries in ([("same", tarfile.REGTYPE, b""), ("./same", tarfile.REGTYPE, b"")],
                        [("link", tarfile.SYMTYPE, "/dir"), ("link/file", tarfile.REGTYPE, b"x")],
                        [("link/file", tarfile.REGTYPE, b"x"), ("link", tarfile.SYMTYPE, "/dir")],
                        [("file", tarfile.REGTYPE, b"x"), ("file/child", tarfile.REGTYPE, b"")]):
            self.refuses(tar_bytes(entries))
        good = tar_bytes([("dir/file", tarfile.REGTYPE, b"x"), ("dir", tarfile.DIRTYPE, b"")])
        self.assertEqual(len(self.drain(self.reader(good))), 2)

    def test_forward_nonregular_self_and_inconsistent_hardlinks(self):
        for entries in ([("hard", tarfile.LNKTYPE, "later"), ("later", tarfile.REGTYPE, b"x")],
                        [("dir", tarfile.DIRTYPE, b""), ("hard", tarfile.LNKTYPE, "dir")],
                        [("hard", tarfile.LNKTYPE, "hard")],
                        [("regular", tarfile.REGTYPE, b"x"), ("first", tarfile.LNKTYPE, "regular"),
                         ("second", tarfile.LNKTYPE, "first")]):
            self.refuses(tar_bytes(entries))
        data = tar_bytes([("regular", tarfile.REGTYPE, b"x"), ("hard", tarfile.LNKTYPE, "regular")])
        altered = bytearray(data)
        altered[1024 + 100:1024 + 108] = b"0000755\0"
        second = patch_header(bytes(altered[1024:1536]), 0, b"hard")
        self.refuses(data[:1024] + second + data[1536:])

    def test_unknown_formats_sparse_special_devices_and_extensions(self):
        data = tar_bytes([("file", tarfile.REGTYPE, b"x")])
        for flag in (b"3", b"4", b"6", b"7", b"S", b"g", b"L", b"K", b"?"):
            self.refuses(patch_header(data, 156, flag))
        self.refuses(patch_header(data, 257, b"v7\0\0\0\0\0"))
        self.refuses(patch_header(data, 329, b"0000001\0"))
        self.refuses(patch_header(data, 500, b"x"))
        old = tar_bytes([("file", tarfile.REGTYPE, b"x")], tarfile.GNU_FORMAT)
        self.refuses(patch_header(old, 345, b"x"))
        self.refuses(patch_header(data, 157, b"unexpected"))

    def test_numeric_checksum_string_suffix_and_extent_refusals(self):
        data = tar_bytes([("file", tarfile.REGTYPE, b"x")])
        bad = bytearray(data); bad[0] ^= 1
        self.refuses(bytes(bad))
        for offset, value in ((100, b"0008000\0"), (108, b"\x80"), (124, b"77777777777\0"),
                              (136, b"-0000000001\0"), (5, b"suffix")):
            self.refuses(patch_header(data, offset, value))
        for length in (1, 511, 512, 513, 1024, 1536, len(data) - 1):
            self.refuses(data[:length])
        self.assertEqual(stream.octal(b"\0" * 8, 7), 0)
        with self.assertRaises(Refused):
            stream.octal(b"\0" * 8, 7, blank=False)

    def test_body_padding_end_markers_and_trailing_content(self):
        data = tar_bytes([("file", tarfile.REGTYPE, b"x")])
        for offset in (513, 1024, 1536, 2048, len(data) - 1):
            bad = bytearray(data); bad[offset] = 1
            self.refuses(bytes(bad))
        self.refuses(data + b"\0")
        self.refuses(data + data)

    def test_entry_header_metadata_archive_and_file_bounds(self):
        two = tar_bytes([("one", tarfile.REGTYPE, b"x"), ("two", tarfile.REGTYPE, b"x")])
        self.refuses(two, maximum_entries=1)
        self.refuses(two, maximum_headers=1)
        self.refuses(two, maximum_archive_bytes=2048)
        self.refuses(tar_bytes([("file", tarfile.REGTYPE, b"123")]), maximum_body_bytes=2)
        pax = tar_bytes([("metadata", b"x", b"13 mtime=123\n"), ("file", tarfile.REGTYPE, b"x")])
        self.refuses(pax, maximum_metadata_bytes=12)
        duplicate = tar_bytes([("first", b"x", b"13 mtime=123\n"), ("second", b"x", b"13 mtime=123\n")])
        self.refuses(duplicate)
        self.refuses(tar_bytes([("orphan", b"x", b"13 mtime=123\n")]))

    def test_pax_exact_nanosecond_time_and_unknown_keywords(self):
        self.assertEqual(stream.local_mtime(b"30 mtime=1773418575.493645133\n"), 1773418575493645133)
        self.assertEqual(stream.mtime_ns(b"4294967295.999999999"), 4294967295999999999)
        for value in (b"-1", b"1e2", b"nan", b"inf", b"4294967296", b"1.1234567890"):
            with self.assertRaises(Refused):
                stream.mtime_ns(value)
        for body in (b"13 path=name\n", b"99 mtime=123\n", b"13 mtime=123x", b"13 mtime=123\n13 mtime=123\n"):
            with self.assertRaises(Refused):
                stream.local_mtime(body)
        # Generate a valid public PAX path extension; the unsupported effect refuses.
        self.refuses(tar_bytes([("x" * 120, tarfile.REGTYPE, b"x")], tarfile.PAX_FORMAT))

    def test_invalid_limits_call_order_and_readall_no_io(self):
        data = tar_bytes([("file", tarfile.REGTYPE, b"x")])
        for key, value in (("maximum_archive_bytes", True), ("maximum_archive_bytes", 100),
                           ("maximum_body_bytes", 0), ("maximum_entries", False),
                           ("maximum_headers", 0), ("maximum_metadata_bytes", 16385),
                           ("deadline", float("nan")), ("cancel", None)):
            with self.assertRaises(Refused):
                self.reader(data, **{key: value})
        reader = self.reader(data)
        with mock.patch.object(reader.source, "read") as source:
            for size in (-1, True, None, stream.CHUNK + 1):
                with self.assertRaises(Refused):
                    reader.read_body(size)
            source.assert_not_called()
        reader.next_entry()
        with self.assertRaises(Refused):
            reader.next_entry()
        self.assertTrue(reader.failed)

    def test_cancellation_io_short_reads_and_provisional_body(self):
        data = tar_bytes([("file", tarfile.REGTYPE, b"x" * 100)])
        cancelled = [False]
        reader = self.reader(data, cancel=lambda: cancelled[0])
        reader.next_entry(); self.assertGreater(len(reader.read_body(10)), 0)
        cancelled[0] = True
        with mock.patch.object(reader.source, "read") as source:
            with self.assertRaises(Refused):
                reader.read_body(10)
            source.assert_not_called()
        self.assertFalse(reader.receipt()["complete"])
        reader = self.reader(data)
        with mock.patch.object(reader.source, "read", side_effect=OSError("synthetic")):
            with self.assertRaises(Refused):
                reader.next_entry()
        self.assertTrue(reader.failed)
        reader = self.reader(data)
        reader.deadline = time.monotonic() - 1
        with self.assertRaises(Refused):
            reader.next_entry()
        # An oversized source return is a violated source contract, not accepted IO.
        reader = self.reader(data)
        with mock.patch.object(reader.source, "read", return_value=b"x" * 513):
            with self.assertRaises(Refused):
                reader.next_entry()
        self.assertFalse(reader.receipt()["complete"])


    def test_native_judge_requires_per_entry_dataset_and_consumed_typed_evidence(self):
        reader = self.reader(tar_bytes([("file", tarfile.REGTYPE, b"x")]))
        self.drain(reader)
        parser = reader.receipt()
        result = {"scope": "native-pinned-tar-entry-comparison", "host_profile": "darwin-27.0-arm64",
                  "launch_qualified": False, "vm_children": 0, "provider_calls": 0, "assets": {},
                  "tar_entries_qualified": False}
        for name in probe.NAMES:
            pair = {}
            for kind in probe.KINDS:
                child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True,
                         "group_signals_confirmed": True, "output_complete": True, "final_cpu_observed": True,
                         "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False,
                         "launch_qualified": False, "cpu_observed_seconds": 0.1, "footprint_max_observed_bytes": 1000000,
                         "sample_count": 2, "cpu_guard_seconds": 30, "footprint_guard_bytes": 256 * 1024 * 1024,
                         "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
                row = {"kind": kind, "name": name, "launch_qualified": False, "input_bytes": probe.ASSETS[name][0],
                       "input_sha256": probe.ASSETS[name][1], "entries": 1, "file_body_bytes": 1,
                       "entry_dataset_sha256": "a" * 64, "gzip": {"complete": True, "refused": False,
                         "compressed_read_bytes": probe.ASSETS[name][0], "expanded_bytes": parser["archive_bytes_read"]},
                       "parser": parser if kind == "bounded" else None,
                       "storage": {"launch_qualified": False, "reserved_logical_bytes": probe.DATASET_MAX,
                         "files": [{"state": "complete", "name": "entries.jsonl", "logical_bytes": 100}]}}
                pair[kind] = {"stream": row, "child": child, "stderr_empty": True, "private_dataset_reverified": True}
            result["assets"][name] = pair
        self.assertTrue(probe.qualifies(result))
        for section, key, value in (("child", "child_exit", False), ("child", "direct_child_reaped", False),
                                    ("child", "sample_count", True), ("stream", "entries", True),
                                    ("stream", "entry_dataset_sha256", "b" * 64),
                                    ("row", "private_dataset_reverified", False)):
            forged = copy.deepcopy(result); forged["tar_entries_qualified"] = True
            row = forged["assets"][probe.NAMES[0]]["bounded"]
            target = row if section == "row" else row[section]
            target[key] = value
            self.assertFalse(probe.qualifies(forged))
        forged = copy.deepcopy(result)
        forged["assets"][probe.NAMES[0]]["bounded"]["stream"]["parser"]["complete"] = False
        self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({"tar_entries_qualified": True}))
        with self.assertRaises(Refused):
            probe.worker("unknown", probe.NAMES[0], "unused")


if __name__ == "__main__":
    unittest.main()
