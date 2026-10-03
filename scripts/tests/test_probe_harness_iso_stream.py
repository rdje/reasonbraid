import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_iso_stream as probe
import harness_private_store as store


def child(outcome="completed", maximum=16384, written=1):
    return {"outcome": outcome, "child_exit": 0 if outcome == "completed" else -15,
            "direct_child_reaped": True, "group_signals_confirmed": True,
            "strength": "monitored", "accounting_scope": "trusted-direct-process", "hard_caps": False,
            "launch_qualified": False, "image_qualified": False, "artifact_qualified": False,
            "input_identity_verified": True, "input_child_read_bytes": None,
            "input_asset_bytes": probe.ASSETS[probe.ISO][0], "input_asset_sha256": probe.ASSETS[probe.ISO][1],
            "cpu_observed_seconds": 0.01, "footprint_max_observed_bytes": 1024 * 1024,
            "sample_count": 2, "cpu_guard_seconds": 30, "footprint_guard_bytes": 128 * 1024 * 1024,
            "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None,
            "final_cpu_observed": outcome == "completed", "output_complete": outcome == "completed",
            "stderr_retained_bytes": 0, "stdout_observed_bytes": written, "stdout_known_written_bytes": written,
            "stdout_maximum_bytes": maximum}


def qualified():
    result = {"scope": "native-public-pinned-iso-stream", "host_profile": "darwin-27.0-arm64", "public_reader": probe.PUBLIC_VERSION,
              "launch_qualified": False, "image_qualified": False, "vm_children": 0, "provider_calls": 0,
              "reader_children_consumed": 9, "listing": child(), "members": {}, "negative_controls": {}}
    for member, (name, maximum) in probe.MEMBERS.items():
        size, digest = probe.REFERENCES.get(name, (1, "a" * 64))
        result["members"][member] = {"bytes": size, "sha256": digest, "declared_bytes": size,
                                      "private_output_reverified": True, "child": child(maximum=maximum, written=size)}
    for name, outcome, maximum, written in (("overflow", "output_limit", 128, 0), ("cancel", "cancelled", 32 * 1024 * 1024, 65536)):
        row = child(outcome, maximum, written)
        if name == "overflow":
            row["stdout_observed_bytes"] = 129
        result["negative_controls"][name] = {"child": row, "storage": {"files": [{"state": "retained-incomplete"}]}}
    return result


class IsoStreamProbeControls(unittest.TestCase):
    def test_fixed_public_member_listing_requires_complete_unique_regular_extents(self):
        data = b"\n".join(f"-r--r--r-- 1 0 0 12 Jan 1 2026 {name}".encode() for name in probe.MEMBERS) + b"\n"
        self.assertEqual(probe.member_sizes(data), dict.fromkeys(probe.MEMBERS, 12))
        for bad in (data + data.splitlines()[0] + b"\n", data.split(b"\n", 1)[1], data.replace(b" 12 ", b" 0 ", 1),
                    data.replace(b"-r--r--r--", b"dr--r--r--", 1), data.replace(b"boot/vmlinuz-virt", b"boot/unknown"), b"\xff"):
            with self.assertRaises(store.Refused):
                probe.member_sizes(bad)

    def test_judge_requires_typed_input_extent_storage_and_consumed_controls(self):
        result = qualified(); self.assertTrue(probe.qualifies(result))
        for path, bad in (("reader_children_consumed", True), ("image_qualified", True), ("public_reader", "unknown"),
                          ("listing.input_child_read_bytes", 0), ("listing.input_identity_verified", False),
                          ("negative_controls.overflow.child.stdout_observed_bytes", 128),
                          ("negative_controls.cancel.child.stdout_known_written_bytes", 0),
                          ("negative_controls.cancel.storage.files", [{"state": "complete"}])):
            forged = copy.deepcopy(result); forged["iso_stream_qualified"] = True
            fields = path.split("."); target = forged
            for field in fields[:-1]: target = target[field]
            target[fields[-1]] = bad
            self.assertFalse(probe.qualifies(forged), path)
        for path, bad in (("bytes", True), ("declared_bytes", True), ("sha256", "b" * 64), ("private_output_reverified", False),
                          ("child.direct_child_reaped", False), ("child.input_asset_bytes", True),
                          ("child.cpu_observed_seconds", float("nan")), ("child.peak_memory_bytes", 0),
                          ("child.stdout_known_written_bytes", True), ("child.stderr_retained_bytes", 1)):
            forged = copy.deepcopy(result); target = forged["members"]["boot/vmlinuz-virt"]
            fields = path.split(".")
            for field in fields[:-1]: target = target[field]
            target[fields[-1]] = bad
            self.assertFalse(probe.qualifies(forged), path)
        self.assertFalse(probe.qualifies({"iso_stream_qualified": True}))

    def test_after_exit_zero_current_footprint_does_not_invent_peak_memory(self):
        result = qualified()
        for row in result["members"].values(): row["child"]["footprint_max_observed_bytes"] = 0
        self.assertTrue(probe.qualifies(result))
        result["members"]["boot/vmlinuz-virt"]["child"]["footprint_max_observed_bytes"] = None
        self.assertFalse(probe.qualifies(result))


if __name__ == "__main__":
    unittest.main()
