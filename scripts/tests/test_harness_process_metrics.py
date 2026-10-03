import copy
import ctypes
from pathlib import Path
import subprocess
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_process_metrics as metrics
import probe_harness_process_metrics as probe


def fixture():
    a = {"start_token": 17, "cpu_ticks": 100_000_000, "cpu_ns": 100_000_000,
         "footprint_bytes": 16 * 1024 * 1024, "resident_bytes": 20 * 1024 * 1024,
         "observed_at": 1.0, "query_seconds": 0.001, "phase": "baseline"}
    b = {**a, "cpu_ticks": 500_000_000, "cpu_ns": 500_000_000,
         "footprint_bytes": a["footprint_bytes"] + probe.BYTES,
         "observed_at": 2.0, "phase": "done"}
    return {"scope": "trusted-owned-direct-child-calibration", "platform": "darwin",
            "cpu_units": "Mach-ticks-converted-to-nanoseconds-tested",
            "footprint_units": "bytes-tested-current-not-peak",
            "timebase_numer": 1, "timebase_denom": 1,
            "child_exit": 0, "reaped": True, "launch_qualified": False,
            "vm_children": 0, "provider_calls": 0, "stderr_present": False,
            "samples": [a, b, {**b, "observed_at": 2.1}],
            "worker": {"allocated_bytes": probe.BYTES, "page_size": 4096,
                       "pages_touched": probe.BYTES // 4096,
                       "process_cpu_seconds": 0.4, "rusage_cpu_seconds": 0.4}}


def sampler():
    result = object.__new__(metrics.OwnedMetrics)
    result.numer, result.denom, result.previous = 125, 3, None
    return result


class ProcessMetricControls(unittest.TestCase):
    def test_public_abi_shape_and_mach_conversion_are_exact(self):
        self.assertEqual(ctypes.sizeof(metrics.Usage), 96)
        self.assertEqual(metrics.Usage.user_time.offset, 16)
        self.assertEqual(metrics.Usage.proc_start_abstime.offset, 80)
        self.assertEqual(ctypes.sizeof(metrics.Timebase), 8)
        metric = sampler()
        first = metrics.Sample(17, 24_000_000, 1_000_000_000, 32, 64, 1.0, 0.001)
        self.assertEqual(metric._accept(first), first)
        # Footprint may fall; it is current usage, not a monotone peak.
        self.assertEqual(metric._accept(metrics.Sample(17, 48_000_000, 2_000_000_000,
                                                     0, 0, 2.0, 0.001)).footprint_bytes, 0)

    def test_invalid_nonmonotone_or_changed_identity_samples_refuse(self):
        good = metrics.Sample(17, 24_000_000, 1_000_000_000, 32, 64, 1.0, 0.001)
        for field, bad in (("start_token", 0), ("start_token", True), ("cpu_ticks", -1),
                           ("cpu_ns", 1), ("footprint_bytes", True), ("resident_bytes", -1),
                           ("observed_at", float("nan")), ("query_seconds", float("inf")),
                           ("query_seconds", True)):
            metric = sampler()
            with self.assertRaises(store.Refused):
                metric._accept(metrics.Sample(**{**good.__dict__, field: bad}))
        for field, bad in (("start_token", 18), ("cpu_ticks", 0), ("observed_at", 0)):
            metric = sampler(); metric._accept(good)
            updated = {**good.__dict__, field: bad}
            if field == "cpu_ticks":
                updated["cpu_ns"] = 0
            with self.assertRaises(store.Refused):
                metric._accept(metrics.Sample(**updated))
        with self.assertRaises(store.Refused):
            sampler()._accept({"pretend": "sample"})

    def test_unsupported_unowned_or_reaped_objects_never_call_abi(self):
        for child in (None, {"pid": 1}, mock.Mock(pid=1, returncode=0)):
            with mock.patch.object(metrics.ctypes, "CDLL") as library:
                with self.assertRaises(store.Refused):
                    metrics.OwnedMetrics(child)
                library.assert_not_called()
        with mock.patch.object(metrics.sys, "platform", "linux"), \
                mock.patch.object(metrics.ctypes, "CDLL") as library:
            with self.assertRaises(store.Refused):
                metrics.OwnedMetrics(None)
            library.assert_not_called()

    def test_failed_query_and_reaped_child_refuse_without_prior_sample_reuse(self):
        metric = sampler(); metric.child = mock.Mock(pid=7, returncode=None)
        metric.query = mock.Mock(return_value=-1)
        with self.assertRaisesRegex(store.Refused, "unavailable"):
            metric.sample()
        self.assertIsNone(metric.previous)
        metric.child.returncode = 0; metric.query.reset_mock()
        with self.assertRaisesRegex(store.Refused, "reaped"):
            metric.sample()
        metric.query.assert_not_called()

    def test_calibration_requires_independent_living_cpu_and_allocation(self):
        report = fixture(); self.assertTrue(probe.qualifies(report))
        for key, bad in (("reaped", False), ("child_exit", True), ("vm_children", True),
                         ("provider_calls", 1), ("platform", "linux"), ("launch_qualified", True),
                         ("refusal", "unknown"), ("stderr_present", True), ("timebase_denom", 0),
                         ("timebase_numer", True), ("cpu_units", "nanoseconds-tested")):
            changed = copy.deepcopy(report); changed[key] = bad
            changed["metric_qualified"] = True
            self.assertFalse(probe.qualifies(changed), key)
        for key, bad in (("process_cpu_seconds", 0), ("rusage_cpu_seconds", True),
                         ("allocated_bytes", True), ("pages_touched", 1),
                         ("process_cpu_seconds", float("inf"))):
            changed = copy.deepcopy(report); changed["worker"][key] = bad
            self.assertFalse(probe.qualifies(changed), key)

    def test_calibration_rejects_changed_units_identity_missing_or_dead_samples(self):
        report = fixture()
        for key, bad in (("start_token", 18), ("start_token", True), ("cpu_ticks", 0),
                         ("cpu_ns", 1), ("footprint_bytes", 0),
                         ("query_seconds", float("nan")), ("observed_at", float("inf")),
                         ("query_seconds", True), ("query_seconds", 0.5), ("phase", "unknown")):
            changed = copy.deepcopy(report); changed["samples"][1][key] = bad
            self.assertFalse(probe.qualifies(changed), key)
        for bad in (None, {}, {"metric_qualified": True}):
            self.assertFalse(probe.qualifies(bad))
        for field in ("samples", "worker"):
            changed = copy.deepcopy(report); changed[field] = None
            self.assertFalse(probe.qualifies(changed))


if __name__ == "__main__":
    unittest.main()
