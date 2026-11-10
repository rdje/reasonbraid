import copy
from contextlib import contextmanager
from dataclasses import replace
import json
import hashlib
from pathlib import Path
import signal
import runpy
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_process_metrics import Sample
from project_env import local_directory
import probe_harness_monitored_worker as probe


class FixtureMetric:
    def __init__(self, child, **_kwargs):
        self.child = child
    def sample(self):
        return Sample(self.child.pid, 10_000_000, 10_000_000, 1024 * 1024, 2 * 1024 * 1024,
                      time.monotonic(), 0.001)


@contextmanager
def fixture():
    parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=parent) as temporary:
        with store.Directory.root(Path(temporary)) as root, root.walk("work", create=True, private=True) as work:
            # Simulate only metric/host admission, never global sys.platform or
            # actual filesystem/child lifetime. No native Linux metric claim.
            with mock.patch.object(monitor, "supported_host", return_value=True), \
                    mock.patch.object(monitor, "public_api", return_value=object()), \
                    mock.patch.object(monitor, "OwnedMetrics", FixtureMetric):
                yield work


def arguments(code):
    return [sys.executable, "-B", "-c", code]


def limits(**kwargs):
    return monitor.Limits(**{"cpu_seconds": 1, "footprint_bytes": 16 * 1024 * 1024,
                            "deadline": time.monotonic() + 3, **kwargs})


def run(code, work, policy=None, **kwargs):
    return monitor.monitored_command(arguments(code), work, policy or limits(),
                                     strength="monitored", accounting_scope="trusted-direct-process", **kwargs)


def qualified_report():
    result = {"scope": "native-monitored-trusted-worker", "host_profile": "darwin-27.0-arm64",
              "launch_qualified": False,
              "vm_children": 0, "provider_calls": 0, "hard_tree_preflight_zero_children": True, "cases": {}}
    for name, outcome in probe.CASES.items():
        row = {"outcome": outcome, "strength": "monitored", "accounting_scope": "trusted-direct-process",
               "hard_caps": False, "launch_qualified": False, "direct_child_reaped": True,
               "group_signals_confirmed": True, "child_exit": -15, "elapsed_seconds": 0.4,
               "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None,
               "sample_count": 3, "process_start_token": 123, "cpu_observed_seconds": 0.08,
               "footprint_max_observed_bytes": 8 * 1024 * 1024, "max_query_seconds": 0.001,
               "cpu_guard_seconds": 0.2 if name == "cpu" else 1,
               "footprint_guard_bytes": (48 if name == "footprint" else 128) * 1024 * 1024,
               "interval_seconds": 0.02, "cpu_observed_overshoot_seconds": 0.01,
               "footprint_observed_overshoot_bytes": 0, "final_cpu_observed": False,
               "worker_marker_seen": True, "output_complete": False,
               "output_retained_bytes": 0, "output_observed_bytes": 0}
        if name == "positive":
            row.update(child_exit=0, final_cpu_observed=True, output_complete=True)
        elif name == "failed":
            row.update(child_exit=9, final_cpu_observed=True, output_complete=True)
        elif name in ("deadline", "cancel"):
            row["child_exit"] = -9
        elif name == "cpu":
            row["cpu_observed_seconds"] = 0.21
        elif name == "footprint":
            row.update(footprint_max_observed_bytes=64 * 1024 * 1024,
                       footprint_observed_overshoot_bytes=16 * 1024 * 1024)
        elif name == "output":
            row["output_observed_bytes"] = 129
        elif name == "metric":
            row.update(sample_count=0, cpu_observed_seconds=None,
                       footprint_max_observed_bytes=None, process_start_token=None)
        result["cases"][name] = row
    return result


class MonitoredWorkerControls(unittest.TestCase):
    def test_fixed_child_dispatch_precedes_parent_monitoring_imports(self):
        original_import = __import__
        blocked = {"json", "threading", "unittest", "uuid"}
        def child_import(name, *args, **kwargs):
            if name.split(".")[0] in blocked or name.startswith("harness_"):
                raise AssertionError("parent-only import before fixed worker: " + name)
            return original_import(name, *args, **kwargs)
        with mock.patch.object(sys, "argv", [probe.__file__, "--worker", "failed"]), \
                mock.patch("builtins.__import__", side_effect=child_import):
            with self.assertRaises(SystemExit) as caught:
                runpy.run_path(probe.__file__, run_name="__main__")
        self.assertEqual(caught.exception.code, 9)

    def test_exact_calibrated_host_profiles_and_receipt_labels(self):
        for version, machine, system, expected in (
                ("27.0", "arm64", "darwin", "darwin-27.0-arm64"),
                ("27.0.1", "arm64", "darwin", "darwin-27.0.1-arm64"),
                ("27.2.1", "arm64", "darwin", "darwin-27.2.1-arm64"),
                ("27.2.2", "arm64", "darwin", None),
                ("27.0.2", "arm64", "darwin", None),
                ("27.1", "arm64", "darwin", None),
                ("27.0.1", "x86_64", "darwin", None),
                ("27.0.1", "arm64", "linux", None)):
            with self.subTest(version=version, machine=machine, system=system), \
                    mock.patch.object(monitor.platform, "mac_ver", return_value=(version, (), "")), \
                    mock.patch.object(monitor.platform, "machine", return_value=machine), \
                    mock.patch.object(monitor.sys, "platform", system):
                self.assertEqual(monitor.host_profile(), expected)
                self.assertIs(monitor.supported_host(), expected is not None)
        for profile in ("darwin-27.0-arm64", "darwin-27.0.1-arm64", "darwin-27.2.1-arm64"):
            self.assertTrue(monitor.supported_host_profile(profile))
            report = qualified_report(); report["host_profile"] = profile
            self.assertTrue(probe.qualifies(report))
        for profile in ("darwin-27.0.2-arm64", "darwin-27.0.1-x86_64", None, True, [], {}):
            self.assertFalse(monitor.supported_host_profile(profile))
            report = qualified_report(); report["host_profile"] = profile
            self.assertFalse(probe.qualifies(report))

    def test_native_judge_requires_typed_actual_outcomes_not_forged_qualification(self):
        report = qualified_report(); self.assertTrue(probe.qualifies(report))
        for key, bad in (("vm_children", True), ("provider_calls", 1), ("launch_qualified", True),
                         ("hard_tree_preflight_zero_children", False)):
            changed = copy.deepcopy(report); changed[key] = bad
            changed["monitored_controls_qualified"] = True
            self.assertFalse(probe.qualifies(changed), key)
        for name in probe.CASES:
            for key, bad in (("hard_caps", True), ("direct_child_reaped", False),
                             ("group_signals_confirmed", False), ("child_exit", True),
                             ("elapsed_seconds", float("nan")), ("peak_memory_bytes", 0),
                             ("process_tree_cpu_seconds", 0), ("cpu_guard_seconds", True),
                             ("footprint_guard_bytes", True), ("output_retained_bytes", True)):
                changed = copy.deepcopy(report); changed["cases"][name][key] = bad
                self.assertFalse(probe.qualifies(changed), (name, key))
        for name, key, bad in (("cpu", "cpu_observed_seconds", 0),
                               ("cpu", "cpu_observed_overshoot_seconds", float("inf")),
                               ("footprint", "footprint_max_observed_bytes", 0),
                               ("footprint", "worker_marker_seen", False),
                               ("metric", "cpu_observed_seconds", 0),
                               ("positive", "final_cpu_observed", False),
                               ("output", "output_observed_bytes", 0)):
            changed = copy.deepcopy(report); changed["cases"][name][key] = bad
            self.assertFalse(probe.qualifies(changed), (name, key))
        for bad in (None, {}, {"monitored_controls_qualified": True}):
            self.assertFalse(probe.qualifies(bad))

    def test_hard_tree_invalid_preexpired_and_precancelled_requirements_start_no_child(self):
        with fixture() as work, mock.patch.object(monitor.subprocess, "Popen") as launch:
            for strength, scope in (("hard", "trusted-direct-process"), ("monitored", "whole-tree"),
                                    (True, "trusted-direct-process"), ("monitored", True)):
                with self.assertRaises(store.Refused):
                    monitor.monitored_command(arguments("pass"), work, limits(),
                                              strength=strength, accounting_scope=scope)
            for field, value in (("cpu_seconds", True), ("cpu_seconds", 0), ("cpu_seconds", 31),
                                 ("footprint_bytes", True), ("footprint_bytes", 2**30),
                                 ("deadline", float("inf")), ("deadline", time.monotonic() - 1),
                                 ("deadline", time.monotonic() + 120), ("interval", True),
                                 ("interval", 0), ("output_bytes", True), ("output_bytes", 16385)):
                with self.assertRaises(store.Refused):
                    run("pass", work, replace(limits(), **{field: value}))
            for args in ([], ["\0"], ["x" * 1025], ["x"] * 33):
                with self.assertRaises(store.Refused):
                    monitor.monitored_command(args, work, limits(), strength="monitored",
                                              accounting_scope="trusted-direct-process")
            cancelled = threading.Event(); cancelled.set()
            for cancel in (cancelled, True):
                with self.assertRaises(store.Refused):
                    run("pass", work, cancel=cancel)
            launch.assert_not_called()

    def test_missing_platform_metric_and_changed_work_binding_start_no_child(self):
        with fixture() as work, mock.patch.object(monitor.subprocess, "Popen") as launch:
            with mock.patch.object(monitor, "supported_host", return_value=False):
                with self.assertRaises(store.Refused):
                    run("pass", work)
            with mock.patch.object(monitor, "public_api", side_effect=store.Refused("unavailable")):
                with self.assertRaises(store.Refused):
                    run("pass", work)
            with mock.patch.object(work, "still_named_by", return_value=False):
                with self.assertRaises(store.Refused):
                    run("pass", work)
            with mock.patch.object(monitor.owned, "available", side_effect=store.Refused("unavailable")):
                with self.assertRaises(store.Refused):
                    run("pass", work)
            launch.assert_not_called()

    def test_positive_and_nonzero_completion_keep_unknown_dimensions_and_final_cpu(self):
        with fixture() as work:
            stdout, stderr, row = run("print('positive')", work)
            self.assertEqual((stdout, stderr), (b"positive\n", b""))
            self.assertEqual(row["outcome"], "completed")
            self.assertTrue(row["direct_child_reaped"] and row["group_signals_confirmed"])
            self.assertTrue(row["final_cpu_observed"] and row["output_complete"])
            self.assertEqual(row["output_retained_bytes"], len(stdout))
            self.assertEqual(row["output_observed_bytes"], len(stdout))
            self.assertFalse(row["hard_caps"] or row["launch_qualified"])
            self.assertIsNone(row["peak_memory_bytes"])
            self.assertIsNone(row["process_tree_cpu_seconds"])
            self.assertIsNone(row["process_tree_memory_bytes"])
            _, _, failed = run("raise SystemExit(9)", work)
            self.assertEqual((failed["outcome"], failed["child_exit"]), ("child_failed", 9))

    def test_cpu_footprint_and_unknown_metric_deny_and_consume_actual_child(self):
        with fixture() as work:
            sample = FixtureMetric.sample
            for kind, cpu, memory in (("cpu_guard", 2_000_000_000, 1024),
                                      ("footprint_guard", 10_000_000, 32 * 1024 * 1024)):
                def measured(metric):
                    original = sample(metric)
                    return replace(original, cpu_ns=cpu, footprint_bytes=memory)
                with mock.patch.object(FixtureMetric, "sample", measured):
                    _, _, row = run("import time; time.sleep(3)", work)
                self.assertEqual(row["outcome"], kind)
                self.assertTrue(row["direct_child_reaped"])
                self.assertFalse(row["final_cpu_observed"])
            with mock.patch.object(FixtureMetric, "sample", side_effect=store.Refused("missing")):
                _, _, row = run("import time; time.sleep(3)", work)
            self.assertEqual(row["outcome"], "observation_unknown")
            self.assertIsNone(row["cpu_observed_seconds"])
            self.assertIsNone(row["footprint_max_observed_bytes"])
            self.assertTrue(row["direct_child_reaped"])

    def test_private_collector_keeps_actual_handled_sensor_cause_after_consumed_cleanup(self):
        with fixture() as work:
            failure=store.Refused('private-sensor-cause')
            causes=[]
            with mock.patch.object(FixtureMetric,'sample',side_effect=failure):
                stdout,stderr,row=monitor._run(arguments('import time; time.sleep(3)'),work,limits(),
                    strength='monitored',accounting_scope='trusted-direct-process',cancel=None,_errors=causes)
            self.assertEqual(row['outcome'],'observation_unknown')
            self.assertTrue(row['direct_child_reaped'] and row['group_signals_confirmed'])
            self.assertFalse(row['final_cpu_observed'] or row['output_complete'])
            self.assertEqual(len(causes),1);self.assertIs(causes[0],failure)
            self.assertNotIn('private-sensor-cause',json.dumps(row))
            self.assertIsNone(row['cpu_observed_seconds'])
            self.assertIsNone(row['footprint_max_observed_bytes'])
            self.assertEqual((stdout,stderr),(b'',b''))
            # A previous cause cannot silently become a fresh attempt or vanish.
            with mock.patch.object(monitor.subprocess,'Popen') as launch,self.assertRaises(store.Refused):
                monitor._run(arguments('pass'),work,limits(),strength='monitored',
                    accounting_scope='trusted-direct-process',cancel=None,_errors=causes)
            launch.assert_not_called();self.assertIs(causes[0],failure)

    def test_invalid_private_collectors_refuse_before_child_without_altering_old_contract(self):
        with fixture() as work,mock.patch.object(monitor.subprocess,'Popen') as launch:
            prior=RuntimeError('original cause')
            for collector in ({},(),False,'collector',[prior]):
                with self.assertRaises(store.Refused):
                    monitor._run(arguments('pass'),work,limits(),strength='monitored',
                        accounting_scope='trusted-direct-process',cancel=None,_errors=collector)
            launch.assert_not_called()

    def test_private_collector_preserves_ordered_observation_and_reaped_cleanup_causes(self):
        with fixture() as work:
            observation=OSError('private-observation-cause')
            cleanup=RuntimeError('private-cleanup-cause')
            causes=[];children=[];original=monitor.owned.kill_and_reap
            def consumed_then_failed(child):
                original(child);children.append(child);raise cleanup
            with mock.patch.object(FixtureMetric,'sample',side_effect=observation), \
                    mock.patch.object(monitor.owned,'kill_and_reap',side_effect=consumed_then_failed):
                with self.assertRaises(BaseExceptionGroup) as caught:
                    monitor._run(arguments('import time; time.sleep(3)'),work,limits(),
                        strength='monitored',accounting_scope='trusted-direct-process',cancel=None,_errors=causes)
            self.assertEqual(causes,[observation,cleanup])
            self.assertIs(causes[0],observation);self.assertIs(causes[1],cleanup)
            self.assertEqual(caught.exception.exceptions,(observation,cleanup))
            self.assertEqual(len(children),1);self.assertIsNotNone(children[0].returncode)
            self.assertTrue(children[0].stdout.closed and children[0].stderr.closed)

    def test_private_collector_retains_late_input_identity_error_without_serializing_it(self):
        from harness_runtime_profile import PinnedAsset
        from harness_prepared_storage import PreparedFiles
        with fixture() as work:
            data=b'original controlled input';work.create_file('input',data)
            failure=store.Refused('private-late-input-cause');causes=[]
            with PinnedAsset(work,'input',(len(data),hashlib.sha256(data).hexdigest()),
                             deadline=time.monotonic()+3,cancel=None) as asset:
                files=PreparedFiles(work,maximum_logical_bytes=1024,maximum_files=1)
                with files.file('output',maximum=1024) as output:
                    original=asset.check;calls=0
                    def check():
                        nonlocal calls
                        calls+=1
                        if calls==2:raise failure
                        original()
                    with mock.patch.object(asset,'check',side_effect=check):
                        _,stderr,row=monitor._run(arguments('import sys; sys.stdout.buffer.write(sys.stdin.buffer.read())'),
                            work,limits(),strength='monitored',accounting_scope='trusted-direct-process',
                            cancel=None,input_asset=asset,stdout_file=output,_errors=causes)
            self.assertEqual(row['outcome'],'input_or_output_identity_unknown')
            self.assertTrue(row['direct_child_reaped'] and row['group_signals_confirmed'])
            self.assertFalse(row['input_identity_verified'])
            self.assertEqual(work.read_file('output'),data);self.assertEqual(stderr,b'')
            self.assertEqual(len(causes),1);self.assertIs(causes[0],failure)
            self.assertNotIn('private-late-input-cause',json.dumps(row))

    def test_private_spawn_and_capture_seams_refuse_before_child_without_clearing_data(self):
        with fixture() as work,mock.patch.object(monitor.subprocess,'Popen') as launch:
            prior=[('original prefix',)]
            for kwargs in ({'_before_spawn':False},{'_capture':{}},{'_capture':prior},
                           {'_before_spawn':lambda:False}):
                with self.assertRaises(store.Refused):
                    monitor._run(arguments('pass'),work,limits(),strength='monitored',
                        accounting_scope='trusted-direct-process',cancel=None,**kwargs)
            self.assertEqual(prior,[('original prefix',)])
            launch.assert_not_called()

    def test_output_is_bounded_before_retention_and_denied_observed_bytes_are_preserved(self):
        with fixture() as work:
            code = "import os;os.write(1,b'x'*80);os.write(2,b'y'*80)"
            stdout, stderr, row = run(code, work, limits(output_bytes=128))
            self.assertEqual(row["outcome"], "output_limit")
            self.assertLessEqual(len(stdout) + len(stderr), 128)
            self.assertEqual(row["output_retained_bytes"], len(stdout) + len(stderr))
            self.assertEqual(row["output_observed_bytes"], 129)
            self.assertFalse(row["output_complete"])
            self.assertTrue(row["direct_child_reaped"])

    def test_deadline_and_cancel_escalate_for_actual_term_ignoring_child(self):
        with fixture() as work:
            code = "import signal,time;signal.signal(signal.SIGTERM,signal.SIG_IGN);time.sleep(3)"
            _, _, row = run(code, work, limits(deadline=time.monotonic() + 0.15))
            self.assertEqual((row["outcome"], row["child_exit"]), ("deadline", -signal.SIGKILL))
            cancel = threading.Event(); timer = threading.Timer(0.15, cancel.set); timer.start()
            try:
                _, _, row = run(code, work, cancel=cancel)
            finally:
                timer.join()
            self.assertEqual((row["outcome"], row["child_exit"]), ("cancelled", -signal.SIGKILL))
            self.assertTrue(row["direct_child_reaped"])

    def test_unconfirmed_reaping_keeps_owned_handle_until_caller_finishes_it(self):
        with fixture() as work:
            pending = None
            failure = store.Refused("synthetic cleanup uncertainty")
            try:
                with mock.patch.object(monitor.owned, "kill_and_reap",
                                       side_effect=failure):
                    with self.assertRaises(monitor.CleanupPending) as caught:
                        run("pass", work)
                pending = caught.exception
                self.assertEqual(pending.receipt["outcome"], "cleanup_unknown")
                self.assertIsNone(pending.child.returncode)
                self.assertFalse(pending.receipt["direct_child_reaped"])
                self.assertTrue(pending.child.stdout.closed and pending.child.stderr.closed)
                self.assertEqual(getattr(pending, "errors", ()), (failure,))
            finally:
                if pending is not None:
                    monitor.owned.kill_and_reap(pending.child, grace=0)
            self.assertEqual(pending.child.returncode, 0)

    def test_primary_and_cleanup_causes_survive_pending_or_reaped_uncertainty(self):
        for reaped in (False, True):
            for primary in (store.Refused("synthetic metric refusal"), KeyboardInterrupt()):
                with self.subTest(reaped=reaped, primary=type(primary).__name__), fixture() as work:
                    cleanup = store.Refused("synthetic group/wait uncertainty")
                    children = []
                    original_launch = monitor.subprocess.Popen
                    original_cleanup = monitor.owned.kill_and_reap
                    def launched(*args, **kwargs):
                        child = original_launch(*args, **kwargs)
                        children.append(child)
                        return child
                    def uncertain(child):
                        if reaped:
                            original_cleanup(child, grace=0)
                        raise cleanup
                    observed = None
                    try:
                        with mock.patch.object(monitor.subprocess, "Popen", launched), \
                                mock.patch.object(FixtureMetric, "sample", side_effect=primary), \
                                mock.patch.object(monitor.owned, "kill_and_reap", uncertain):
                            try:
                                run("import time; time.sleep(3)", work)
                            except BaseException as error:
                                observed = error
                    finally:
                        for child in children:
                            if child.returncode is None:
                                original_cleanup(child, grace=0)
                    self.assertEqual(len(children), 1)
                    if reaped:
                        self.assertIsInstance(observed, BaseExceptionGroup)
                        self.assertEqual(observed.exceptions, (primary, cleanup))
                    else:
                        self.assertIsInstance(observed, monitor.CleanupPending)
                        self.assertIs(observed.child, children[0])
                        self.assertEqual(getattr(observed, "errors", ()), (primary, cleanup))

    def test_reaped_cleanup_refusal_keeps_actual_cause_without_retry(self):
        with fixture() as work:
            failure = store.Refused("synthetic reaped cleanup refusal")
            original_cleanup = monitor.owned.kill_and_reap
            children = []
            def uncertain(child):
                original_cleanup(child, grace=0)
                children.append(child)
                raise failure
            with mock.patch.object(monitor.owned, "kill_and_reap", uncertain):
                with self.assertRaises(store.Refused) as caught:
                    run("pass", work)
            self.assertIs(caught.exception, failure)
            self.assertEqual(len(children), 1)
            self.assertIsNotNone(children[0].returncode)
            self.assertTrue(children[0].stdout.closed and children[0].stderr.closed)


if __name__ == "__main__":
    unittest.main()
