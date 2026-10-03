import gzip
import io
import time
from pathlib import Path
import sys
import tarfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_paths as paths
import harness_gzip_stream as framing
import probe_harness_tar_contract as census
from harness_private_store import Refused


class GuestPathControls(unittest.TestCase):
    def test_relative_root_and_publisher_name_normalization(self):
        for name, expected in (("./", "."), ("././", "."), (".", "."),
                               ("./usr/bin/yes", "usr/bin/yes"), ("usr/lib/", "usr/lib"),
                               ("plain-file", "plain-file")):
            self.assertEqual(paths.archive_name(name), expected)
        self.assertIs(census.canonical_guest_name, paths.archive_name)
        self.assertIs(census.guest_link_target, paths.link_target)

    def test_absolute_root_before_trailing_slash_alias_refusal(self):
        for name in ("/", "//", "////", "/bin/", ".///", "././/", "././/bin"):
            with self.subTest(name=name), self.assertRaises(Refused):
                paths.archive_name(name)
        for name in ("/", "//", ".///"):
            with self.assertRaises(Refused):
                census.canonical_guest_name(name)

    def test_finite_ascii_component_and_depth_validation(self):
        for name in (None, True, 1, "", "é", "\udcff", "a\n", "a\0", "a\\b", "../x", "a/../b",
                     "a/.git/b", "a//b", "a/./b", "x" * 1025, "/".join("a" for _ in range(33))):
            with self.subTest(name=repr(name)), self.assertRaises(Refused):
                paths.archive_name(name)
        self.assertEqual(paths.archive_name("x" * 1024), "x" * 1024)
        self.assertEqual(paths.archive_name("/".join("a" for _ in range(32))), "/".join("a" for _ in range(32)))
        for value in (False, "", "x" * 1025, "a\0", "\udcff"):
            with self.assertRaises(Refused):
                paths.link_target("lib/link", value)

    def test_guest_absolute_parent_relative_and_root_links_keep_literal_data(self):
        for name, target, expected in (("usr/bin/yes", "/bin/busybox", "/bin/busybox"),
                                        ("usr/lib/alias", "../../lib/value", "/lib/value"),
                                        ("lib/root", "/", "/"), ("lib/root", "..", "/"),
                                        ("lib/self", "./value", "/lib/value")):
            literal = target
            self.assertEqual(paths.link_target(name, target), expected)
            self.assertEqual(target, literal)

    def test_unsafe_link_names_root_escape_and_git_targets_refuse_without_host_lookup(self):
        with mock.patch.object(Path, "resolve", side_effect=AssertionError("host resolution forbidden")):
            self.assertEqual(paths.link_target("lib/link", "/bin/busybox"), "/bin/busybox")
            for name in ("/", "/lib/link", "./lib/link", "../link", "lib/link/"):
                with self.assertRaises(Refused):
                    paths.link_target(name, "/bin/busybox")
            for target in ("../../outside", "/../outside", "/a/../../outside", "/.git/x", "../.git/x", "a\\b"):
                with self.assertRaises(Refused):
                    paths.link_target("lib/link", target)
            with self.assertRaises(Refused):
                paths.link_target("lib/link", "/" + "/".join("a" for _ in range(33)))

    def test_public_census_slash_only_root_refused_relative_root_preserved(self):
        for name, accepted in (("/", False), ("//", False), ("./", True)):
            target = io.BytesIO()
            with tarfile.open(fileobj=target, mode="w", format=tarfile.USTAR_FORMAT) as archive:
                member = tarfile.TarInfo(name); member.type = tarfile.DIRTYPE
                archive.addfile(member)
            encoded = gzip.compress(target.getvalue(), mtime=0)
            source = framing.Reader(io.BytesIO(encoded), compressed_bytes=len(encoded),
                                    maximum_expanded_bytes=65536, deadline=time.monotonic() + 2,
                                    cancel=lambda: False)
            if accepted:
                result = census.logical_census(source)
                self.assertEqual(result["logical_entries"], 1)
                self.assertFalse(result["strict_parser_qualified"])
            else:
                with self.assertRaises(Refused):
                    census.logical_census(source)


if __name__ == "__main__":
    unittest.main()
