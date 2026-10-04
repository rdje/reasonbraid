import copy
import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_apk_to_newc as probe
from harness_private_store import Refused
from harness_tar_to_newc import row_bytes
import test_harness_tar_to_newc as fixtures
from test_harness_apk_stream import drain, package, reader, payload


def rows(target="tool"):
    entries, digests = drain(reader(package(payload(target=target))))
    return b"".join(row_bytes(entry, digest) for entry, digest in zip(entries, digests))


class ApkToNewcProbeControls(unittest.TestCase):
    def test_public_geometry_counts_literal_link_bytes_and_exact_seconds(self):
        snapshot, extent = probe.reference_rows(rows())
        self.assertEqual((len(snapshot.entries), snapshot.file_body_bytes, extent), (4, 3, 616))
        _, changed = probe.reference_rows(rows("/usr/bin/tool"))
        self.assertEqual(changed, 628)
        self.assertEqual(snapshot.entries[-1].target, "tool")

    def test_public_rows_refuse_bad_identity_types_precision_and_extents(self):
        original = rows().splitlines()
        for key, invalid in (("mode", True), ("uid", False), ("size", True), ("mtime_ns", 123000000001),
                             ("name", "../escape"), ("body_sha256", "g" * 64), ("target", "unexpected")):
            values = json.loads(original[0]); values[key] = invalid
            data = (json.dumps(values) + "\n").encode() + b"\n".join(original[1:]) + b"\n"
            with self.assertRaises(Refused): probe.reference_rows(data)
        for data in (b"", b"bad\n", b"{}\n", rows()[:-1], b"x" * 4096 + b"\n"):
            with self.assertRaises(Refused): probe.reference_rows(data)

    def test_public_metadata_checks_all_links_and_numeric_ownership_without_extraction(self):
        snapshot, _ = probe.reference_rows(rows())
        names = b"usr/\nusr/bin/\nusr/bin/tool\nusr/bin/link\n"
        metadata = (b"drwxr-xr-x 2 17 23 0 Jan 1 1970 usr/\n"
                    b"drwxr-xr-x 2 17 23 0 Jan 1 1970 usr/bin/\n"
                    b"-rwxr-xr-x 1 17 23 3 Jan 1 1970 usr/bin/tool\n"
                    b"lrwxrwxrwx 1 17 23 4 Jan 1 1970 usr/bin/link -> tool\n")
        # Fixture link mode is 0755; derive its public spelling from the metadata,
        # then assert a wrong target and UID each refuse the comparison.
        metadata = metadata.replace(b"lrwxrwxrwx", b"lrwxr-xr-x")
        work = mock.Mock()
        with mock.patch.object(probe, "bounded_command", side_effect=((names, b""), (metadata, b""))) as command:
            result = probe.public_metadata(work, snapshot)
        self.assertTrue(result["all_names_match"]); self.assertTrue(result["all_metadata_links_match"])
        self.assertFalse(result["host_extraction"])
        for call in command.call_args_list:
            self.assertIn("--no-recursion", call.args[0]); self.assertNotIn("-x", call.args[0])
        for bad in (metadata.replace(b"-> tool", b"-> other"), metadata.replace(b"17 23", b"18 23")):
            with mock.patch.object(probe, "bounded_command", side_effect=((names, b""), (bad, b""))):
                self.assertFalse(probe.public_metadata(work, snapshot)["all_metadata_links_match"])

    def test_judge_binds_both_passes_exact_reservation_public_fields_and_cleanup(self):
        fixture = fixtures.TarToNewcControls(); fixture.setUp()
        try:
            with fixture.asset(package()) as asset:
                value = fixture.convert(asset, apk_package="e2fsprogs", maximum_output_bytes=probe.MAX_OUTPUT)
            child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True,
                     "group_signals_confirmed": True, "output_complete": True, "final_cpu_observed": True,
                     "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False,
                     "launch_qualified": False, "cpu_guard_seconds": 10, "footprint_guard_bytes": 128 * 1024 * 1024,
                     "cpu_observed_seconds": 0.1, "footprint_max_observed_bytes": 1000000, "sample_count": 3,
                     "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
            result = {"scope": "native-pinned-apk-to-private-newc", "host_profile": "darwin-27.0-arm64",
                      "public_reader": probe.public.PUBLIC_VERSION, "reference_qualified": True, "signature_verified": False,
                      "image_qualified": False, "launch_qualified": False, "vm_children": 0, "provider_calls": 0,
                      "public_commands_consumed": 7, "packages": {}}
            pins, expected = {}, {}
            for name in probe.census.PACKAGES:
                converted = copy.deepcopy(value); converted.update(name=name, apk_package=name[:-4])
                converted["storage"]["files"][0]["name"] = "converted.cpio"
                for phase in ("first_pass", "second_pass"):
                    converted[phase]["apk"]["package_name"] = name[:-4]
                    converted[phase]["apk"]["package_info"]["pkgname"] = name[:-4]
                pins[name] = (converted["source_bytes"], converted["source_sha256"]); expected[name] = (4, 1, 1)
                result["packages"][name] = {"conversion": converted, "child": dict(child), "stderr_empty": True,
                    "private_output_reverified": True, "public_reference_readback_matches": True,
                    "public_metadata": {"scope": "fixed-public-newc-names-metadata", "commands_consumed": 2,
                                        "all_names_match": True, "all_metadata_links_match": True,
                                        "host_extraction": False, "cpu_memory_accounting": None},
                    "reference": {"entries": 4, "file_body_bytes": 3, "dataset_sha256": converted["source_dataset_sha256"],
                                  "encoded_bytes": converted["readback"]["encoded_bytes"]}}
            with mock.patch.object(probe.census, "PACKAGES", pins), mock.patch.object(probe.source_probe, "EXPECTED", expected):
                self.assertTrue(probe.qualifies(result))
                for path, bad in (("conversion.source_identity_qualified", False), ("conversion.entries", True),
                                  ("conversion.first_pass.apk.regular_body_sha1_verified", False),
                                  ("conversion.second_pass.apk.symlink_target_sha1_verified", False),
                                  ("conversion.second_pass.apk.package_info.datahash", "a" * 64),
                                  ("conversion.second_pass.gzip.complete", False),
                                  ("conversion.readback.sha256", None), ("conversion.storage.reserved_logical_bytes", True),
                                  ("public_reference_readback_matches", False), ("public_metadata.all_metadata_links_match", False),
                                  ("child.child_exit", False), ("child.direct_child_reaped", False), ("child.peak_memory_bytes", 0)):
                    forged = copy.deepcopy(result); forged["apk_conversion_qualified"] = True
                    row = forged["packages"][next(iter(pins))]; parts = path.split(".")
                    for part in parts[:-1]: row = row[part]
                    row[parts[-1]] = bad
                    self.assertFalse(probe.qualifies(forged), path)
        finally:
            fixture.tearDown()


if __name__ == "__main__": unittest.main()
