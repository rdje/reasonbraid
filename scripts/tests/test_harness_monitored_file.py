import hashlib
from pathlib import Path
import signal
import sys
import threading
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles, Writer
import harness_private_store as store
from harness_runtime_profile import PinnedAsset
from test_harness_monitored_worker import fixture, arguments, limits, FixtureMetric


class MonitoredFileControls(unittest.TestCase):
    def asset(self, work):
        work.create_file("input", b"pinned input")
        return PinnedAsset(work, "input", (12, hashlib.sha256(b"pinned input").hexdigest()))

    def call(self, work, asset, output, code, **options):
        return monitor.monitored_file_command(arguments(code), work, options.pop("policy", limits()),
                                             input_asset=asset, output=output, strength="monitored",
                                             accounting_scope="trusted-direct-process", **options)

    def test_held_stdin_streams_private_bytes_and_keeps_diagnostics_separate(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=131072, maximum_files=1)
            with files.file("stdout", maximum=131072) as output:
                stdout, stderr, row = self.call(work, asset, output, "import sys;sys.stdout.buffer.write(sys.stdin.buffer.read(12)*8000);sys.stderr.write('diag')")
            self.assertEqual(stdout, b""); self.assertEqual(stderr, b"diag")
            self.assertEqual(work.read_file("stdout", maximum=131072), b"pinned input" * 8000)
            self.assertEqual((row["stdout_known_written_bytes"], row["stdout_observed_bytes"]), (96000, 96000))
            self.assertEqual((row["stderr_retained_bytes"], row["stderr_observed_bytes"]), (4, 4))
            self.assertEqual(row["output_retained_bytes"], 96004)
            self.assertTrue(row["input_identity_verified"] and row["direct_child_reaped"])
            self.assertIsNone(row["input_child_read_bytes"])
            self.assertFalse(row["artifact_qualified"] or row["image_qualified"])

    def test_invalid_source_sink_strength_and_nonempty_output_start_no_child(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            with files.file("stdout", maximum=4096) as output, mock.patch.object(monitor.subprocess, "Popen") as launch:
                for source, sink in ((None, output), (asset, None)):
                    with self.assertRaises(store.Refused):
                        self.call(work, source, sink, "pass")
                with self.assertRaises(store.Refused):
                    monitor.monitored_file_command(arguments("pass"), work, limits(), input_asset=asset, output=output,
                                                   strength="hard", accounting_scope="trusted-direct-process")
                output.write(b"nonempty")
                with self.assertRaises(store.Refused):
                    self.call(work, asset, output, "pass")
                launch.assert_not_called()

    def test_stdout_and_stderr_limits_preserve_observed_witness_and_reap(self):
        for stream in (1, 2):
            with self.subTest(stream=stream), fixture() as work, self.asset(work) as asset:
                files = PreparedFiles(work, maximum_logical_bytes=128, maximum_files=1)
                with self.assertRaises(store.Refused):
                    with files.file("stdout", maximum=128) as output:
                        _, _, row = self.call(work, asset, output, f"import os;os.write({stream},b'x'*160)", policy=limits(output_bytes=128))
                        self.assertEqual(row["outcome"], "output_limit")
                        self.assertEqual(row["stdout_observed_bytes"] if stream == 1 else row["stderr_observed_bytes"], 129)
                        self.assertTrue(row["direct_child_reaped"] and row["group_signals_confirmed"])
                        raise store.Refused("propagate failed stream")
                self.assertEqual(files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_real_partial_output_error_reports_known_os_bytes(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            original = Writer.write
            def partial(writer, data):
                original(writer, data[:2])
                raise OSError("synthetic output failure after real bytes")
            with self.assertRaises(store.Refused):
                with files.file("stdout", maximum=4096) as output, mock.patch.object(Writer, "write", partial):
                    _, _, row = self.call(work, asset, output, "import os;os.write(1,b'payload')")
                    self.assertEqual(row["outcome"], "output_io_unknown")
                    self.assertEqual(row["stdout_known_written_bytes"], 2)
                    self.assertEqual(row["stdout_observed_bytes"], 7)
                    self.assertEqual(row["output_retained_bytes"], 2)
                    self.assertTrue(row["direct_child_reaped"])
                    raise store.Refused("propagate partial stream")
            self.assertEqual(work.read_file("stdout"), b"pa")

    def test_changed_source_and_precancelled_stream_start_no_child(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            with files.file("stdout", maximum=4096) as output, mock.patch.object(monitor.subprocess, "Popen") as launch:
                cancel = threading.Event(); cancel.set()
                with self.assertRaises(store.Refused):
                    self.call(work, asset, output, "pass", cancel=cancel)
                writer = monitor.os.open("input", monitor.os.O_WRONLY, dir_fd=work.fd)
                try:
                    monitor.os.write(writer, b"changed")
                finally:
                    monitor.os.close(writer)
                with self.assertRaises(store.Refused):
                    self.call(work, asset, output, "pass")
                launch.assert_not_called()

    def test_cancelled_term_ignoring_child_keeps_partial_and_reaps(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            cancel = threading.Event(); timer = threading.Timer(0.15, cancel.set); timer.start()
            try:
                with self.assertRaises(store.Refused):
                    with files.file("stdout", maximum=4096) as output:
                        _, _, row = self.call(work, asset, output, "import signal,time,os;signal.signal(signal.SIGTERM,signal.SIG_IGN);os.write(1,b'partial');time.sleep(3)", cancel=cancel)
                        self.assertEqual((row["outcome"], row["child_exit"]), ("cancelled", -signal.SIGKILL))
                        self.assertEqual(row["stdout_known_written_bytes"], 7)
                        self.assertTrue(row["direct_child_reaped"])
                        raise store.Refused("propagate cancelled stream")
            finally:
                timer.join()

    def test_missing_metric_and_late_source_identity_are_not_completed(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=8192, maximum_files=2)
            with files.file("metric", maximum=4096) as output:
                with mock.patch.object(FixtureMetric, "sample", side_effect=store.Refused("metric missing")):
                    _, _, row = self.call(work, asset, output, "pass")
                self.assertEqual(row["outcome"], "observation_unknown")
                self.assertTrue(row["direct_child_reaped"])
            with files.file("identity", maximum=4096) as output:
                original, calls = asset.check, 0
                def changed():
                    nonlocal calls
                    calls += 1
                    if calls >= 3:
                        raise store.Refused("source changed after reader")
                    return original()
                with mock.patch.object(asset, "check", changed):
                    _, _, row = self.call(work, asset, output, "pass")
                self.assertEqual(row["outcome"], "input_or_output_identity_unknown")
                self.assertFalse(row["input_identity_verified"])
                self.assertTrue(row["direct_child_reaped"])

    def test_observation_interrupt_with_uncertain_cleanup_retains_owned_handle(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            launched = []
            original = monitor.subprocess.Popen
            def recorded(*args, **kwargs):
                child = original(*args, **kwargs); launched.append(child); return child
            try:
                with files.file("interrupt", maximum=4096) as output:
                    with mock.patch.object(monitor.subprocess, "Popen", recorded), \
                            mock.patch.object(FixtureMetric, "sample", side_effect=KeyboardInterrupt()), \
                            mock.patch.object(monitor.owned, "kill_and_reap", side_effect=store.Refused("cleanup uncertain")):
                        with self.assertRaises(monitor.CleanupPending) as caught:
                            self.call(work, asset, output, "pass")
                    self.assertIs(caught.exception.child, launched[0])
                    self.assertIsInstance(caught.exception.__cause__, KeyboardInterrupt)
                    self.assertFalse(caught.exception.receipt["direct_child_reaped"])
                    self.assertEqual(caught.exception.receipt["outcome"], "cleanup_unknown")
            finally:
                for child in launched:
                    if child.returncode is None:
                        monitor.owned.kill_and_reap(child, grace=0)

    def test_output_and_cleanup_failures_keep_both_original_causes(self):
        with fixture() as work, self.asset(work) as asset:
            files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
            output_error = OSError("synthetic streamed output failure")
            cleanup_error = store.Refused("synthetic cleanup uncertainty")
            pending = None
            try:
                with files.file("output-failure", maximum=4096) as output, \
                        mock.patch.object(Writer, "write", side_effect=output_error), \
                        mock.patch.object(monitor.owned, "kill_and_reap", side_effect=cleanup_error):
                    with self.assertRaises(monitor.CleanupPending) as caught:
                        self.call(work, asset, output, "import os,time;os.write(1,b'payload');time.sleep(3)")
                    pending = caught.exception
                    self.assertEqual(pending.errors, (output_error, cleanup_error))
            finally:
                if pending is not None and pending.child.returncode is None:
                    monitor.owned.kill_and_reap(pending.child, grace=0)

    def test_cleanup_interrupt_retains_handle_and_successful_cleanup_propagates_original_interrupt(self):
        for uncertain in ("signal", "pipe", False):
            with self.subTest(uncertain=uncertain), fixture() as work, self.asset(work) as asset:
                files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
                launched, patches, original = [], [], monitor.subprocess.Popen
                def recorded(*args, **kwargs):
                    child = original(*args, **kwargs); launched.append(child)
                    if uncertain == "pipe":
                        patch = mock.patch.object(child.stdout, "close", side_effect=KeyboardInterrupt())
                        patch.start(); patches.append(patch)
                    return child
                try:
                    with files.file("interrupt", maximum=4096) as output, mock.patch.object(monitor.subprocess, "Popen", recorded):
                        if uncertain:
                            error = KeyboardInterrupt() if uncertain == "signal" else store.Refused("cleanup uncertain")
                            with mock.patch.object(monitor.owned, "kill_and_reap", side_effect=error):
                                with self.assertRaises(monitor.CleanupPending) as caught:
                                    self.call(work, asset, output, "pass")
                            self.assertIs(caught.exception.child, launched[0])
                            self.assertIsInstance(caught.exception.__cause__, KeyboardInterrupt)
                        else:
                            with mock.patch.object(FixtureMetric, "sample", side_effect=KeyboardInterrupt()):
                                with self.assertRaises(KeyboardInterrupt):
                                    self.call(work, asset, output, "pass")
                            self.assertIsNotNone(launched[0].returncode)
                finally:
                    for patch in patches:
                        patch.stop()
                    for child in launched:
                        if child.returncode is None:
                            monitor.owned.kill_and_reap(child, grace=0)
                        child.stdout.close(); child.stderr.close()

    def test_term_interruption_still_attempts_final_group_signal_before_reaping(self):
        child = monitor.subprocess.Popen(arguments("import time;time.sleep(3)"), start_new_session=True)
        events, real_signal, real_wait = [], monitor.owned.signal_group, child.wait
        def interrupted(process, sig, **options):
            events.append("kill" if sig == signal.SIGKILL else "term")
            result = real_signal(process, sig, **options)
            if sig == signal.SIGTERM:
                raise KeyboardInterrupt()
            return result
        def waited(*args, **kwargs):
            events.append("reap"); return real_wait(*args, **kwargs)
        try:
            with mock.patch.object(monitor.owned, "signal_group", interrupted), mock.patch.object(child, "wait", waited):
                with self.assertRaises(KeyboardInterrupt):
                    monitor.owned.kill_and_reap(child, grace=0)
            self.assertEqual(events, ["term", "kill", "reap"])
        finally:
            if child.returncode is None:
                monitor.owned.kill_and_reap(child, grace=0)


if __name__ == "__main__":
    unittest.main()
