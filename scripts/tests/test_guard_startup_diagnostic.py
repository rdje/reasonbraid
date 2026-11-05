"""Subjects: guard_startup_diagnostic.py. Synthetic RAM, actual tiny children."""

from contextlib import contextmanager
import csv
import io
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


def snapshot(**changes):
    values = {"datetime": "2026-11-05T00:00:00Z", "abstime": "1.000",
              "anonymous": 50, "anonymous_purgeable": 0, "cached_files": 10, "free": 10}
    values.update(changes)
    output = io.StringIO()
    writer = csv.writer(output)
    writer.writerow(values)
    writer.writerow(values.values())
    return output.getvalue()


@contextmanager
def fixture():
    base = ROOT / "target/ci-repair_2026-11-05/serial-startup-timeout"
    base.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base, prefix="ram-control-") as name:
        yield Path(name)


class MemoryControls(unittest.TestCase):
    def test_file_cache_is_available_even_when_top_is_nearly_full(self):
        gib = 1024**3
        total = 24 * gib
        # One GiB free, nine cached, and one purgeable leaves thirteen used.
        # The old top-only calculation calls the same host over 96% used.
        csv = ("datetime,abstime,anonymous,anonymous_purgeable,cached_files,free\n"
               f"2026-11-05T00:00:00Z,1,{10*gib},{gib},{9*gib},{gib}\n")

        def query(command, **kwargs):
            if command == ["/usr/sbin/sysctl", "-n", "hw.memsize"]:
                output = str(total)
            elif command == ["/usr/bin/top", "-l", "1", "-n", "0"]:
                output = "PhysMem: 23G used (4G wired, 2G compressor), 1G unused.\n"
            elif command == ["/usr/bin/meminfo", "--csv", "/dev/stdout", "--quiet"]:
                output = csv
            elif command == ["/usr/sbin/sysctl", "-n", "kern.memorystatus_vm_pressure_level"]:
                output = "1\n"
            else:
                raise AssertionError(command)
            return subprocess.CompletedProcess(command, 0, output, "")

        with patch.object(guard.sys, "platform", "darwin"), \
                patch.object(guard.subprocess, "run", side_effect=query):
            value = guard.native_memory()
        self.assertTrue(value.safe_to_start(), "reclaimable cache must not create a false RAM hold")
        self.assertEqual(value.available_bytes, 11 * gib)

    def test_exact_byte_counters_and_policy_boundaries(self):
        value = guard.parse_memory(100, snapshot(), "1\n")
        self.assertEqual(value.available_bytes, 20)
        self.assertEqual(value.used_bytes, 80)
        self.assertEqual(value.metric, guard.METRIC)
        self.assertTrue(value.safe_to_start())
        self.assertTrue(memory(80).safe_to_start())
        self.assertFalse(memory(81).safe_to_start())
        self.assertTrue(memory(85).below(86))
        self.assertFalse(memory(86).below(86))
        self.assertTrue(memory(89).below(90))
        self.assertFalse(memory(90).below(90))

    def test_anonymous_inactive_compression_swap_and_reserved_are_not_free_cache(self):
        # These are disjoint physical categories except purgeable, a subset of
        # anonymous. Logical uncompressed data and disk swap are not extra RAM.
        raw = snapshot(anonymous=40, anonymous_purgeable=5, free=10, cached_files=15,
                       anonymous_inactive=35, wired=20, compressor=10,
                       static_carveouts=5, uncompressed_data=80, swap=200)
        value = guard.parse_memory(100, raw, "1")
        self.assertEqual(value.used_bytes, 70)
        other = raw.replace(",80,200", ",800,2000")
        self.assertNotEqual(raw, other)
        self.assertEqual(guard.parse_memory(100, other, "1").used_bytes, 70)

    def test_missing_duplicate_malformed_and_impossible_readings_refuse(self):
        raw = snapshot()
        cases = ("", raw + raw, raw + "\n", raw.replace("free", "missing"),
                 raw.replace("free", "anonymous"), raw.replace("50", "-1"),
                 raw.replace("50", "NaN"), raw.replace("50", "1.5"),
                 raw.replace("50", "101"), snapshot(anonymous_purgeable=51),
                 snapshot(free=91), raw + '"unterminated')
        for raw in cases:
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                guard.parse_memory(100, raw, "1")
        for pressure in ("", "0", "3", "8", "1.0", True):
            with self.subTest(pressure=pressure), self.assertRaises(ValueError):
                guard.parse_memory(100, snapshot(), pressure)
        with self.assertRaises(ValueError):
            guard.Memory(True, 0, "invalid total")
        with self.assertRaises(ValueError):
            guard.parse_memory(True, snapshot(), "1")

    def test_pressure_warning_and_critical_refuse_start_even_below_percentage_limit(self):
        for level in (2, 4):
            with self.subTest(level=level):
                value = guard.parse_memory(100, snapshot(free=30), str(level))
                self.assertTrue(value.below(80))
                self.assertFalse(value.safe_to_start())

    def test_native_query_failures_retain_actual_output_and_timeout(self):
        commands = (["/usr/sbin/sysctl", "-n", "hw.memsize"],
                    ["/usr/bin/meminfo", "--csv", "/dev/stdout", "--quiet"],
                    ["/usr/sbin/sysctl", "-n", "kern.memorystatus_vm_pressure_level"])
        values = ("100", snapshot(), "1")
        with patch.object(guard.sys, "platform", "darwin"):
            for index, command in enumerate(commands):
                errors = (subprocess.CalledProcessError(3, command, output="actual output", stderr="actual error"),
                          subprocess.TimeoutExpired(command, 2, output=b"partial output", stderr=b"partial error"))
                for error in errors:
                    prior = [subprocess.CompletedProcess(cmd, 0, value, "")
                             for cmd, value in zip(commands[:index], values[:index])]
                    with self.subTest(command=command, error=type(error).__name__), \
                            patch.object(guard.subprocess, "run", side_effect=[*prior, error]):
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
            if isinstance(outcome, guard.Memory):
                return outcome
            return memory(outcome)
        return reading

    def test_86_stops_term_ignoring_child_and_90_skips_grace(self):
        for used, level in ((86, 1), (90, 1), (86, 2), (90, 2)):
            with fixture() as path, self.subTest(used=used, level=level):
                ready = path / "ready"
                original = guard.interrupt_owned
                value = guard.Memory(100, 100 - used, "controlled RAM limit", pressure_level=level)
                with patch.object(guard, "interrupt_owned", wraps=original) as interrupt:
                    result = self.run_owned(self.waiting_command(ready), path,
                                            self.after_ready(ready, value))
                self.assertEqual((result["reason"], result["child_exit"]), ("ram_limit", -signal.SIGKILL))
                self.assertEqual(interrupt.call_count, int(used == 86))

    def test_warning_below_86_is_recorded_without_aborting_owned_work(self):
        for count in (1, 3):
            with fixture() as path, self.subTest(warnings=count):
                ready, release = path / "ready", path / "release"
                code = ("from pathlib import Path; import time; "
                        f"Path({str(ready)!r}).write_text('ready'); "
                        f"release=Path({str(release)!r}); deadline=time.monotonic()+3\n"
                        "while not release.exists() and time.monotonic()<deadline: time.sleep(.005)\n"
                        "raise SystemExit(0 if release.exists() else 9)")
                warnings = []
                deadline = time.monotonic() + 3

                def reading():
                    if time.monotonic() >= deadline:
                        raise AssertionError("controlled warning child did not finish")
                    if ready.exists() and len(warnings) < count:
                        warnings.append(2)
                        if len(warnings) == count:
                            release.write_text("release")
                        return guard.Memory(100, 18, "controlled warning", pressure_level=2)
                    return memory(75)

                result = self.run_owned([sys.executable, "-I", "-B", "-S", "-c", code], path, reading)
                self.assertEqual((result["reason"], result["child_exit"]), ("completed", 0))
                events = [json.loads(line) for line in (path / "events.jsonl").read_text().splitlines()]
                self.assertEqual(sum(row.get("pressure_level") == 2 for row in events), count)

    def test_critical_pressure_stops_owned_child_without_grace(self):
        for used in (75, 90):
            with fixture() as path, self.subTest(used=used):
                ready = path / "ready"
                value = guard.Memory(100, 100 - used, "controlled critical pressure", pressure_level=4)
                with patch.object(guard, "interrupt_owned", wraps=guard.interrupt_owned) as interrupt:
                    result = self.run_owned(self.waiting_command(ready), path,
                                            self.after_ready(ready, value))
                self.assertEqual((result["reason"], result["child_exit"]),
                                 ("memory_pressure", -signal.SIGKILL))
                interrupt.assert_not_called()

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
