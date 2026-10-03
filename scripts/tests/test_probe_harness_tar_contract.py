import copy
import gzip
import io
from pathlib import Path
import sys
import tarfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_gzip_stream as framing
import probe_harness_tar_contract as census
from harness_private_store import Refused


def archive_bytes(entries, fmt=tarfile.USTAR_FORMAT):
    target = io.BytesIO()
    with tarfile.open(fileobj=target, mode="w", format=fmt) as archive:
        for name, kind, content in entries:
            member = tarfile.TarInfo(name)
            member.type = kind
            if kind in (tarfile.SYMTYPE, tarfile.LNKTYPE):
                member.linkname = content
                archive.addfile(member)
            else:
                member.size = len(content)
                archive.addfile(member, io.BytesIO(content))
    return target.getvalue()


def reader(data):
    encoded = gzip.compress(data, mtime=0)
    return framing.Reader(io.BytesIO(encoded), compressed_bytes=len(encoded),
                          maximum_expanded_bytes=1024 * 1024, deadline=time.monotonic() + 5,
                          cancel=lambda: False)


class TarContractControls(unittest.TestCase):
    def test_raw_and_logical_streams_preserve_counts_and_link_taxonomy(self):
        data = archive_bytes([("./", tarfile.DIRTYPE, b""), ("./bin/", tarfile.DIRTYPE, b""),
                              ("./bin/tool", tarfile.REGTYPE, b"abc"),
                              ("./bin/alias", tarfile.LNKTYPE, "./bin/tool"),
                              ("./lib/absolute", tarfile.SYMTYPE, "/bin/tool"),
                              ("./lib/parent", tarfile.SYMTYPE, "../bin/tool")])
        raw, logical = census.raw_census(reader(data)), census.logical_census(reader(data))
        self.assertEqual(raw["raw_headers"], 6)
        self.assertEqual(logical["logical_entries"], 6)
        self.assertEqual(raw["nonmetadata_body_bytes"], 3)
        self.assertEqual(logical["file_body_bytes"], 3)
        self.assertEqual(raw["decoded_bytes"], len(data))
        self.assertEqual(logical["decoded_bytes_read"], len(data))
        self.assertEqual(raw["magic_version_hex"], {b"ustar\00000".hex(): 6})
        self.assertEqual(logical["absolute_symlinks"], 1)
        self.assertEqual(logical["parent_relative_symlinks"], 1)
        self.assertEqual(logical["backward_regular_hardlinks"], 1)
        self.assertFalse(logical["strict_parser_qualified"])
        self.assertTrue(raw["gzip"]["complete"])
        self.assertTrue(logical["gzip"]["complete"])

    def test_pax_and_gnu_extension_census_not_a_whole_body(self):
        name = "a/" + "x" * 140
        for fmt in (tarfile.PAX_FORMAT, tarfile.GNU_FORMAT):
            with self.subTest(fmt=fmt):
                data = archive_bytes([(name, tarfile.REGTYPE, b"abc")], fmt)
                raw, logical = census.raw_census(reader(data)), census.logical_census(reader(data))
                self.assertEqual(raw["raw_headers"], 2)
                self.assertEqual(logical["logical_entries"], 1)
                self.assertLessEqual(raw["maximum_metadata_body_bytes"], census.MAX_METADATA)
                self.assertEqual(logical["maximum_name_bytes"], len(name))
                self.assertEqual(raw["pax_keywords"], ["path"] if fmt == tarfile.PAX_FORMAT else [])
                self.assertEqual(raw["nonmetadata_body_bytes"], 3)

    def test_header_checksum_truncation_end_padding_and_unsupported_types(self):
        data = archive_bytes([("file", tarfile.REGTYPE, b"abc")])
        bad = bytearray(data); bad[0] ^= 1
        for altered in (bytes(bad), data[:511], data[:513], data[:1024], data[:-1], data[:1024] + b"\0" * 512 + b"bad" + b"\0" * 509):
            with self.subTest(size=len(altered)), self.assertRaises(Refused):
                census.raw_census(reader(altered))
        for kind in (tarfile.CHRTYPE, tarfile.BLKTYPE, tarfile.FIFOTYPE):
            with self.assertRaises(Refused):
                census.raw_census(reader(archive_bytes([("special", kind, b"")])))

    def test_bounded_metadata_entry_count_and_pax_records(self):
        data = archive_bytes([("extended", b"x", b"x" * (census.MAX_METADATA + 1))])
        with self.assertRaises(Refused):
            census.raw_census(reader(data))
        # A valid length-framed independent PAX keyword record.
        self.assertEqual(census.pax_keys(b"13 path=name\n"), {"path"})
        for malformed in (b"0 x=y\n", b"99 x=y\n", b"x path=name\n", b"12 path=name", b"8 a?=x\n"):
            with self.assertRaises(Refused):
                census.pax_keys(malformed)
        from unittest import mock
        two = archive_bytes([("first", tarfile.REGTYPE, b""), ("second", tarfile.REGTYPE, b"")])
        with mock.patch.object(census, "MAX_ENTRIES", 1):
            for parse in (census.raw_census, census.logical_census):
                with self.assertRaises(Refused):
                    parse(reader(two))
        observed = census.Observed(reader(two))
        for size in (-1, True, framing.CHUNK + 1):
            with self.assertRaises(Refused):
                observed.read(size)
        with self.assertRaises(Refused):
            observed.exact(framing.CHUNK + 1)
        with self.assertRaises(Refused):
            observed.skip(census.MAX_EXPANDED + 1)

    def test_guest_name_normalization_and_host_boundary_refusal(self):
        for name, expected in (("././bin/tool", "bin/tool"), ("dir/", "dir"), ("./", ".")):
            self.assertEqual(census.canonical_guest_name(name), expected)
        for name in ("/", "//", ".///", "/absolute", "../outside", "a/../b", "a//b", "a/./b", "a/.git/x", "a\\b", "a\n", "é", "x" * 1025, "/".join("a" for _ in range(33))):
            with self.subTest(name=name), self.assertRaises(Refused):
                census.canonical_guest_name(name)
        with self.assertRaises(Refused):
            census.logical_census(reader(archive_bytes([("../outside", tarfile.REGTYPE, b"")])))

    def test_guest_absolute_and_relative_link_targets_never_use_host_paths(self):
        self.assertEqual(census.guest_link_target("usr/bin/yes", "/bin/busybox"), "/bin/busybox")
        self.assertEqual(census.guest_link_target("lib/alias", "../usr/lib/library"), "/usr/lib/library")
        self.assertEqual(census.guest_link_target("lib/root", "/"), "/")
        for target in ("../../outside", "/../../outside", "../.git/x", "a\\b", "", "x\n", "é"):
            with self.subTest(target=target), self.assertRaises(Refused):
                census.guest_link_target("lib/alias", target)
        with self.assertRaises(Refused):
            census.logical_census(reader(archive_bytes([("lib/alias", tarfile.SYMTYPE, "../../outside")])))

    def test_duplicates_forward_hardlinks_and_symlink_ancestor_census(self):
        for entries in ([("same", tarfile.REGTYPE, b""), ("./same", tarfile.REGTYPE, b"")],
                        [("alias", tarfile.LNKTYPE, "later"), ("later", tarfile.REGTYPE, b"x")],
                        [("alias", tarfile.SYMTYPE, "file"), ("hard", tarfile.LNKTYPE, "alias")]):
            with self.assertRaises(Refused):
                census.logical_census(reader(archive_bytes(entries)))
        result = census.logical_census(reader(archive_bytes([("link", tarfile.SYMTYPE, "dir"),
                                                            ("link/file", tarfile.REGTYPE, b"x")])))
        self.assertEqual(result["entries_beneath_symlink"], 1)
        self.assertFalse(result["strict_parser_qualified"])

    def test_finite_native_judge_separates_census_and_parser_qualification(self):
        data = archive_bytes([("file", tarfile.REGTYPE, b"abc")])
        raw, logical = census.raw_census(reader(data)), census.logical_census(reader(data))
        report = {"scope": "native-pinned-tar-contract-census", "host_profile": "darwin-27.0-arm64",
                  "launch_qualified": False, "strict_parser_qualified": False, "vm_children": 0,
                  "provider_calls": 0, "assets": {}, "contract_census_qualified": False}
        for name in census.NAMES:
            r, l = copy.deepcopy(raw), copy.deepcopy(logical)
            for record in (r, l):
                record["gzip"]["compressed_read_bytes"] = census.ASSETS[name][0]
            child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True,
                     "group_signals_confirmed": True, "output_complete": True, "strength": "monitored",
                     "accounting_scope": "trusted-direct-process", "hard_caps": False,
                     "final_cpu_observed": True, "launch_qualified": False, "sample_count": 2,
                     "cpu_guard_seconds": 30, "footprint_guard_bytes": 256 * 1024 * 1024,
                     "cpu_observed_seconds": 0.1, "footprint_max_observed_bytes": 1000000,
                     "peak_memory_bytes": None, "process_tree_cpu_seconds": None,
                     "process_tree_memory_bytes": None}
            report["assets"][name] = {"archive": {"name": name, "input_bytes": census.ASSETS[name][0],
                "input_sha256": census.ASSETS[name][1], "raw": r, "logical": l}, "child": child, "stderr_empty": True}
        self.assertTrue(census.qualifies(report))
        for section, field, value in (("child", "child_exit", False), ("child", "direct_child_reaped", False),
                                      ("raw", "raw_headers", True), ("raw", "decoded_bytes", 1),
                                      ("logical", "file_body_bytes", 100), ("logical", "strict_parser_qualified", True),
                                      ("raw", "types_hex", {"30": True}),
                                      ("logical", "guest_link_targets_lexically_within_root", False)):
            forged = copy.deepcopy(report); forged["contract_census_qualified"] = True
            row = forged["assets"][census.NAMES[0]]
            target = row["child"] if section == "child" else row["archive"][section]
            target[field] = value
            self.assertFalse(census.qualifies(forged))
        self.assertFalse(census.qualifies({"contract_census_qualified": True}))
        with self.assertRaises(Refused):
            census.worker("unowned-package")


if __name__ == "__main__":
    unittest.main()
