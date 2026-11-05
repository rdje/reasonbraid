"""Subjects: guard_startup_diagnostic.py. Synthetic RAM, actual tiny children."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import guard_startup_diagnostic as guard


def memory(used):
    return guard.Memory(100, 100 - used, "synthetic control reading")


@contextmanager
def fixture():
    base = ROOT / "target/ci-repair_2026-11-05/serial-startup-timeout"
    base.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base, prefix="ram-control-") as name:
        yield Path(name)


class MemoryControls(unittest.TestCase):
    def test_native_snapshot_uses_unused_bytes_and_exact_policy_boundaries(self):
        raw = "header\nPhysMem: 18G used (4237M wired, 2419M compressor), 5732M unused.\n"
        value = guard.parse_memory(24 * 1024**3, raw)
        self.assertEqual(value.unused_bytes, 5731 * 1024**2)
        fractional = guard.parse_memory(24 * 1024**3, raw.replace("5732M", "1.5G"))
        self.assertEqual(fractional.unused_bytes, int(1.4 * 1024**3))
        self.assertTrue(value.safe_to_start())
        self.assertTrue(memory(80).safe_to_start())
        self.assertFalse(memory(81).safe_to_start())
        self.assertTrue(memory(85).below(86))
        self.assertFalse(memory(86).below(86))
        self.assertTrue(memory(89).below(90))
        self.assertFalse(memory(90).below(90))

    def test_missing_multiple_malformed_and_impossible_readings_refuse(self):
        line = "PhysMem: 18G used (4G wired, 2G compressor), 5G unused."
        for raw in ("", line + "\n" + line, line.replace("5G", "5Z"),
                    line.replace("5G", "NaNG"), line.replace("5G", "1..2G"),
                    line.replace("5G", "25G")):
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                guard.parse_memory(24 * 1024**3, raw)
        with self.assertRaises(ValueError):
            guard.Memory(True, 0, "invalid total")

    def test_native_query_failures_retain_actual_output_and_timeout(self):
        command = ["/usr/sbin/sysctl", "-n", "hw.memsize"]
        errors = (subprocess.CalledProcessError(3, command, output="actual output", stderr="actual error"),
                  subprocess.TimeoutExpired(command, 2, output=b"partial output", stderr=b"partial error"))
        with patch.object(guard.sys, "platform", "darwin"):
            for error in errors:
                with self.subTest(error=type(error).__name__):
                    with patch.object(guard.subprocess, "run", side_effect=error):
                        with self.assertRaisesRegex(RuntimeError, "output.*error") as caught:
                            guard.native_memory()
                    self.assertIs(caught.exception.__cause__, error)


class OwnedBankControls(unittest.TestCase):
    def run_owned(self, command, output, reading):
        launched = []
        native = subprocess.Popen

        def launch(*args, **kwargs):
            child = native(*args, **kwargs)
            launched.append(child)
            return child

        with patch.object(guard.subprocess, "Popen", side_effect=launch):
            try:
                return guard.run_guarded(command, output, read_memory=reading, interval=0.01)
            finally:
                for child in launched:
                    self.assertIsNotNone(child.returncode, "direct child was not consumed")
                    with self.assertRaises(ChildProcessError):
                        os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)

    def test_safe_completion_retains_actual_status_and_unreaped_cleanup(self):
        with fixture() as path:
            original = guard.kill_and_reap
            observed = []

            def cleanup(child, **kwargs):
                self.assertIsNone(child.returncode)
                state = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
                self.assertEqual(state.si_pid, child.pid)
                observed.append(child.pid)
                return original(child, **kwargs)

            command = [sys.executable, "-I", "-B", "-S", "-c", "print('controlled completion'); raise SystemExit(7)"]
            with patch.object(guard, "kill_and_reap", side_effect=cleanup):
                result = self.run_owned(command, path, lambda: memory(75))
            self.assertEqual((result["reason"], result["child_exit"]), ("completed", 7))
            self.assertEqual(observed, [result["pid"]])
            self.assertEqual(json.loads((path / "receipt.json").read_text())["child_exit"], 7)
            self.assertIn("controlled completion", (path / "bank.log").read_text())

    def test_unsafe_first_or_second_sample_starts_no_child(self):
        for values in ((81,), (80, 81)):
            with fixture() as path, self.subTest(values=values):
                readings = iter(values)
                with patch.object(guard.subprocess, "Popen") as launch:
                    result = guard.run_guarded(["unused"], path,
                        read_memory=lambda: memory(next(readings)), interval=0.01)
                    launch.assert_not_called()
                self.assertEqual(result["reason"], "unsafe_before_start")
                self.assertIsNone(result["child_exit"])

    def test_unavailable_preflight_starts_no_child_and_keeps_error(self):
        with fixture() as path, patch.object(guard.subprocess, "Popen") as launch:
            def unreadable():
                raise ValueError("controlled unavailable reading")
            with self.assertRaisesRegex(ValueError, "controlled unavailable"):
                guard.run_guarded(["unused"], path, read_memory=unreadable, interval=0.01)
            launch.assert_not_called()
            self.assertIn("controlled unavailable", json.loads((path / "receipt.json").read_text())["error"])

    def waiting_command(self, ready):
        code = ("import signal,time; signal.signal(signal.SIGINT,signal.SIG_IGN); "
                "signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                f"open({str(ready)!r},'w').write('ready'); time.sleep(30)")
        return [sys.executable, "-I", "-B", "-S", "-c", code]

    def after_ready(self, ready, outcome):
        cut = time.monotonic() + 3
        def reading():
            if time.monotonic() >= cut:
                raise AssertionError("controlled child never became ready")
            if not ready.exists():
                return memory(75)
            if isinstance(outcome, BaseException):
                raise outcome
            return memory(outcome)
        return reading

    def test_86_stops_term_ignoring_child_and_90_skips_grace(self):
        for used in (86, 90):
            with fixture() as path, self.subTest(used=used):
                ready = path / "ready"
                original = guard.interrupt_owned
                with patch.object(guard, "interrupt_owned", wraps=original) as interrupt:
                    result = self.run_owned(self.waiting_command(ready), path,
                                            self.after_ready(ready, used))
                self.assertEqual((result["reason"], result["child_exit"]), ("ram_limit", -signal.SIGKILL))
                self.assertEqual(interrupt.call_count, int(used == 86))

    def test_missing_reading_and_interrupt_consume_child_then_propagate(self):
        for error in (ValueError("lost observation"), KeyboardInterrupt("controlled interrupt")):
            with fixture() as path, self.subTest(error=type(error).__name__):
                ready = path / "ready"
                with self.assertRaises(type(error)):
                    self.run_owned(self.waiting_command(ready), path, self.after_ready(ready, error))
                result = json.loads((path / "receipt.json").read_text())
                self.assertEqual(result["child_exit"], -signal.SIGKILL)
                self.assertIn(str(error), result["error"])

    def test_cleanup_interruption_is_consumed_but_never_becomes_success(self):
        with fixture() as path:
            original = guard.kill_and_reap
            interrupted = []
            def cleanup(child, **kwargs):
                if not interrupted:
                    interrupted.append(child.pid)
                    raise InterruptedError("controlled cleanup interruption")
                return original(child, **kwargs)
            with patch.object(guard, "kill_and_reap", side_effect=cleanup):
                with self.assertRaisesRegex(InterruptedError, "controlled cleanup"):
                    self.run_owned([sys.executable, "-I", "-B", "-S", "-c", "pass"], path, lambda: memory(75))
            result = json.loads((path / "receipt.json").read_text())
            self.assertEqual((result["reason"], result["child_exit"]), ("cleanup_failed", 0))


if __name__ == "__main__":
    unittest.main()
