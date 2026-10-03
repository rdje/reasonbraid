"""A declared limit, startup failure or completed overrun is no enforcement proof."""

import copy
import json
import os
from pathlib import Path
import signal
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import probe_harness_preparation_limits as probe
from project_env import local_directory


def evidence():
    rows = {}
    for name in probe.CASES:
        rows[name] = {"admitted": {"case": name}, "child_exit": 0,
                      "direct_child_reaped": True, "elapsed_seconds": 1.1, "completed": None}
    rows["memory-positive"]["completed"] = {
        "case": "memory-positive", "outcome": "allocated-and-touched", "bytes": probe.ALLOCATION,
        "page_bytes": 4096, "pages_touched": probe.ALLOCATION // 4096}
    rows["memory-limited"]["admitted"]["address_space_limit"] = [probe.MEMORY_LIMIT] * 2
    rows["memory-limited"]["completed"] = {"case": "memory-limited", "outcome": "allocation-refused"}
    rows["cpu-positive"]["completed"] = {
        "case": "cpu-positive", "outcome": "cpu-work-completed", "cpu_work_seconds": probe.CPU_WORK}
    rows["cpu-limited"]["admitted"]["cpu_limit"] = [probe.CPU_LIMIT] * 2
    rows["cpu-limited"].update(child_exit=-signal.SIGXCPU, runner_refusal="public command failed")
    return {"scope": "native preparation limit premise only", "platform": "darwin",
            "vm_workload_starts": 0, "provider_requests": 0, "launch_qualified": False,
            "cases": rows}


class PreparationLimitControls(unittest.TestCase):
    def test_judge_requires_complete_positive_and_enforced_negative_pairs(self):
        report = evidence()
        self.assertTrue(probe.qualifies(report))  # synthetic judge fixture only
        for name in probe.CASES:
            for field, value in (("admitted", None), ("direct_child_reaped", False),
                                 ("child_exit", True), ("elapsed_seconds", float("nan")),
                                 ("elapsed_seconds", float("inf")), ("elapsed_seconds", 5.1),
                                 ("completed", [])):
                changed = copy.deepcopy(report)
                changed["cases"][name][field] = value
                with self.subTest(case=name, field=field):
                    self.assertFalse(probe.qualifies(changed))
        for value in (None, [], True, {"cases": []}):
            self.assertFalse(probe.qualifies(value))
        for field, value in (("vm_workload_starts", False), ("provider_requests", 1),
                             ("launch_qualified", True), ("platform", "other")):
            changed = copy.deepcopy(report); changed[field] = value
            self.assertFalse(probe.qualifies(changed))

    def test_successful_declaration_setup_refusal_and_completed_cpu_overrun_refuse(self):
        for case, completion in (("memory-limited", {"case": "memory-limited", "outcome": "limit-setup-refused"}),
                                 ("memory-limited", {"case": "memory-limited", "outcome": "allocated-and-touched"}),
                                 ("cpu-limited", {"case": "cpu-limited", "outcome": "cpu-work-completed"})):
            report = evidence(); report["cases"][case]["completed"] = completion
            report["cases"][case]["child_exit"] = 0
            report["resource_premise_qualified"] = True  # forged summary ignored
            self.assertFalse(probe.qualifies(report))
        report = evidence(); report["cases"]["cpu-limited"]["admitted"]["cpu_limit"] = [True, True]
        self.assertFalse(probe.qualifies(report))
        report = evidence(); report["cases"]["cpu-limited"]["runner_refusal"] = "public command deadline refused"
        self.assertFalse(probe.qualifies(report))
        report = evidence(); report["cases"]["memory-positive"]["completed"]["pages_touched"] = 1
        self.assertFalse(probe.qualifies(report))
        report = evidence(); report["cases"]["cpu-positive"]["completed"]["cpu_work_seconds"] = 0
        self.assertFalse(probe.qualifies(report))

    def test_setup_error_is_retained_without_allocating_or_faking_admission(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=parent) as name:
            relative = Path(name).relative_to(store.ROOT).as_posix()
            with mock.patch.object(probe.resource, "setrlimit", side_effect=ValueError("setup refused")), \
                    mock.patch.object(probe, "bytearray", create=True) as allocation:
                self.assertEqual(probe.worker("memory-limited", relative), 0)
            allocation.assert_not_called()
            result = json.loads((Path(name) / "completed.json").read_bytes())
            self.assertEqual(result["outcome"], "limit-setup-refused")
            self.assertEqual(result["error_class"], "ValueError")
            self.assertEqual((Path(name) / "admitted.json").stat().st_mode & 0o777, 0o600)
        with self.assertRaises(store.Refused):
            probe.worker("arbitrary", "target")


if __name__ == "__main__":
    unittest.main()
