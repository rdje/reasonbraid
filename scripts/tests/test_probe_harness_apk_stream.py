import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_apk_stream as apk
from harness_private_store import Refused
import probe_harness_apk_stream as probe
import probe_harness_apk_contract as census
from test_probe_harness_apk_framing import native_fixture as framing_fixture


def native_fixture():
    result = {"scope": "native-pinned-strict-apk-selected-data", "host_profile": "darwin-27.0-arm64", "packages": {},
              "reference_qualified": True, "image_qualified": False, "launch_qualified": False,
              "vm_children": 0, "provider_calls": 0}
    frames = framing_fixture()
    for name, pin in census.PACKAGES.items():
        count, checksums, symlinks = probe.EXPECTED[name]
        reader = {"scope": "bounded-apk-v2-selected-data", "package_name": name[:-4], "complete": True, "refused": False,
                  "signature_verified": False, "source_identity_qualified": False, "image_qualified": False, "launch_qualified": False,
                  "payload_entries": count, "atime_ctime_policy": "measured-zero-not-represented",
                  "regular_body_sha1_fields": checksums, "regular_body_sha1_verified": checksums,
                  "symlink_target_sha1_fields": symlinks, "symlink_target_sha1_verified": symlinks,
                  "gzip": frames["packages"][name]["framing"]["census"]["gzip"],
                  "tar": {"scope": "bounded-tar-measured-subset", "launch_qualified": False,
                          "complete": True, "refused": False, "entry_count": count + 2,
                          "header_count": 2 * (count + 2), "archive_bytes_read":
                          frames["packages"][name]["framing"]["census"]["gzip"]["expanded_bytes"]},
                  "package_info": {"pkgname": name[:-4], "pkgver": "1.47.4-r0", "arch": "aarch64", "datahash": "a" * 64}}
        child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True, "group_signals_confirmed": True,
                 "output_complete": True, "final_cpu_observed": True, "strength": "monitored",
                 "accounting_scope": "trusted-direct-process", "hard_caps": False, "launch_qualified": False,
                 "cpu_guard_seconds": 10, "footprint_guard_bytes": 128 * 1024 * 1024, "cpu_observed_seconds": 0.1,
                 "footprint_max_observed_bytes": 1000000, "sample_count": 2, "peak_memory_bytes": None,
                 "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
        value = {"name": name, "input_bytes": pin[0], "input_sha256": pin[1], "source_pin_verified": True,
                 "image_qualified": False, "launch_qualified": False, "selected_entries": count,
                 "selected_body_bytes": 123, "dataset_sha256": "b" * 64, "reader": reader,
                 "storage": {"launch_qualified": False, "reserved_logical_bytes": census.DATASET_MAX,
                             "files": [{"name": "selected.jsonl", "state": "complete", "logical_bytes": 123}]}}
        result["packages"][name] = {"stream": value, "child": child, "private_dataset_matches_public": True,
                                    "stderr_empty": True, "reference_entries": count, "reference_body_bytes": 123}
    return result


class ApkStreamProbeControls(unittest.TestCase):
    def test_public_reference_selection_keeps_exact_guest_rows_only(self):
        rows = [{"name": ".SIGN.RSA.fixture", "size": 3}, {"name": ".PKGINFO", "size": 20},
                {"name": "usr", "size": 0}, {"name": "usr/bin/tool", "size": 3}]
        lines = [(json.dumps(row) + "\n").encode() for row in rows]
        encoded = b"".join(lines)
        selected, entries, bodies = probe.selected_reference(encoded, encoded)
        self.assertEqual(selected, b"".join(lines[2:]))
        self.assertEqual((entries, bodies), (2, 3))

    def test_public_reference_difference_encoding_and_row_bounds_refuse(self):
        good = b'{"name":"usr","size":0}\n'
        for a, b in ((good, good + b"\n"), (good[:-1], good[:-1]), (b"bad\n", b"bad\n"),
                     (b"x" * 4096 + b"\n", b"x" * 4096 + b"\n"),
                     (good * (apk.MAX_ENTRIES + 1), good * (apk.MAX_ENTRIES + 1)),
                     (b'{"name":"usr","size":true}\n', b'{"name":"usr","size":true}\n')):
            with self.assertRaises(Refused): probe.selected_reference(a, b)

    def test_judge_checks_selected_body_checksums_pins_reference_and_owned_cleanup(self):
        result = native_fixture(); self.assertTrue(probe.qualifies(result))
        mutations = [
            lambda r: r["stream"].update(source_pin_verified=False),
            lambda r: r["stream"].update(input_bytes=True),
            lambda r: r["stream"].update(selected_entries=True),
            lambda r: r["stream"]["reader"].update(symlink_target_sha1_verified=False),
            lambda r: r["stream"]["reader"].update(regular_body_sha1_verified=False),
            lambda r: r["stream"]["reader"].update(signature_verified=True),
            lambda r: r["stream"]["reader"]["package_info"].update(datahash="c" * 64),
            lambda r: r["stream"]["reader"]["gzip"]["members"][0].update(compressed_start=False),
            lambda r: r["stream"]["reader"]["gzip"]["members"][1].update(expanded_sha256=None),
            lambda r: r["stream"]["reader"]["tar"].update(header_count=True),
            lambda r: r["stream"]["storage"]["files"][0].update(state="retained-incomplete"),
            lambda r: r.update(private_dataset_matches_public=False),
            lambda r: r.update(reference_body_bytes=124),
            lambda r: r["child"].update(child_exit=False),
            lambda r: r["child"].update(direct_child_reaped=False),
            lambda r: r["child"].update(final_cpu_observed=False),
            lambda r: r["child"].update(cpu_guard_seconds=True),
            lambda r: r["child"].update(peak_memory_bytes=0),
        ]
        for mutate in mutations:
            forged = copy.deepcopy(result); forged["apk_stream_qualified"] = True
            mutate(forged["packages"]["e2fsprogs.apk"])
            self.assertFalse(probe.qualifies(forged))


if __name__ == "__main__": unittest.main()
