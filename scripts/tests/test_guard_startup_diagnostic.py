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
        self.assertTrue(value.below(90), "reclaimable cache must not create a false RAM hold")
        self.assertEqual(value.available_bytes, 11 * gib)

    def test_exact_byte_counters_and_percentage_comparisons(self):
        value = guard.parse_memory(100, snapshot(), "1\n")
        self.assertEqual(value.available_bytes, 20)
        self.assertEqual(value.used_bytes, 80)
        self.assertEqual(value.metric, guard.METRIC)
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

    def test_pressure_is_preserved_separately_from_usage(self):
        for level in (2, 4):
            with self.subTest(level=level):
                value = guard.parse_memory(100, snapshot(free=30), str(level))
                self.assertTrue(value.below(80))
                self.assertEqual(value.pressure_level, level)

    def test_only_three_above_90_increasing_readings_form_a_stop_trend(self):
        cases = (((), False), ((93,), False), ((91, 92), False),
                 ((89, 90, 91), False), ((90, 91, 92), False),
                 ((91, 92, 93), True), ((93, 92, 91), False),
                 ((92, 92, 92), False), ((91, 93, 92), False),
                 ((89, 95, 89), False), ((96, 97, 98), True))
        for used, expected in cases:
            with self.subTest(used=used):
                self.assertEqual(guard.rising_above_90([memory(x) for x in used]), expected)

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

    def test_rising_above_90_preflight_starts_no_child(self):
        for values in ((91, 92, 93), (96, 97, 98)):
            with fixture() as path, self.subTest(values=values):
                readings = iter(values)
                with patch.object(guard.subprocess, "Popen") as launch:
                    result = guard.run_guarded(["unused"], path,
                        read_memory=lambda: memory(next(readings)), interval=0.01)
                    launch.assert_not_called()
                self.assertEqual(result["reason"], "unsafe_before_start")
                self.assertIsNone(result["child_exit"])

    def test_flat_high_preflight_is_observed_without_an_isolated_reading_hold(self):
        with fixture() as path:
            value = guard.Memory(100, 8, "controlled flat preflight", pressure_level=4)
            result = self.run_owned([sys.executable, "-I", "-B", "-S", "-c", "pass"],
                                    path, lambda: value)
            self.assertEqual((result["reason"], result["child_exit"]), ("completed", 0))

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

    def test_rising_above_90_requests_stop_then_forces_and_reaps_noncooperation(self):
        for level in (1, 2, 4):
            with fixture() as path, self.subTest(level=level):
                ready = path / "ready"
                trend = iter((91, 92, 93))
                deadline = time.monotonic() + 3

                def reading():
                    if time.monotonic() >= deadline:
                        raise AssertionError("controlled trend child never became ready")
                    used = next(trend) if ready.exists() else 75
                    return guard.Memory(100, 100 - used, "controlled rising trend", pressure_level=level)

                with patch.object(guard, "interrupt_owned", wraps=guard.interrupt_owned) as interrupt:
                    result = self.run_owned(self.waiting_command(ready), path,
                                            reading)
                self.assertEqual((result["reason"], result["child_exit"]),
                                 ("ram_rising_above_90", -signal.SIGKILL))
                interrupt.assert_called_once()
                events = [json.loads(line) for line in (path / "events.jsonl").read_text().splitlines()]
                self.assertEqual([100 - row["available_bytes"] for row in events[-3:]], [91, 92, 93])

    def test_rising_ram_requests_cooperation_before_stopping_the_root_group(self):
        with fixture() as path:
            ready, root_ready, stop = path / "leaf-ready", path / "root-ready", path / "stop"
            leaf_code = ("from pathlib import Path; import time; "
                         f"stop=Path({str(stop)!r}); Path({str(ready)!r}).write_text('ready'); "
                         "cut=time.monotonic()+10\n"
                         "while not stop.exists() and time.monotonic()<cut: time.sleep(.005)\n"
                         "raise SystemExit(0 if stop.exists() else 9)")
            # Hold this independent session's actual Child ourselves, so even
            # the old broken guard cannot strand a RED-control process.
            leaf = subprocess.Popen([sys.executable, "-I", "-B", "-S", "-c", leaf_code],
                                    cwd=ROOT, start_new_session=True)
            try:
                root_code = ("from pathlib import Path; import os,signal,time\n"
                             "def interrupted(_signum,_frame):\n"
                             f" Path({str(stop)!r}).write_text('stop')\n"
                             " raise SystemExit(0)\n"
                             "signal.signal(signal.SIGINT,interrupted)\n"
                             f"ready=Path({str(root_ready)!r})\n"
                             "pending=ready.with_suffix('.pending')\n"
                             "pending.write_text(str(os.getpgrp())); pending.replace(ready)\n"
                             "time.sleep(30)\n")
                trend = iter((91, 92, 93))
                cut = time.monotonic() + 3

                def reading():
                    if time.monotonic() >= cut:
                        raise AssertionError("cooperating sessions did not become ready")
                    if ready.exists() and root_ready.exists():
                        self.assertNotEqual(int(root_ready.read_text()), os.getpgid(leaf.pid))
                        return memory(next(trend))
                    return memory(75)

                result = self.run_owned([sys.executable, "-I", "-B", "-S", "-c", root_code],
                                        path, reading)
                self.assertTrue(stop.exists(), "root was killed before forwarding its stop request")
                self.assertEqual((result["reason"], result["child_exit"]),
                                 ("ram_rising_above_90", 0), "cooperation is still a stopped run")
                self.assertTrue(result["cooperative_stop_attempted"])
                self.assertEqual(leaf.wait(timeout=3), 0)
            finally:
                if leaf.poll() is None:
                    leaf.kill()
                leaf.wait(timeout=3)

    def test_refused_ram_stop_request_still_forces_reaping_and_preserves_error(self):
        with fixture() as path:
            ready = path / "ready"
            trend = iter((91, 92, 93))
            cut = time.monotonic() + 3

            def reading():
                if time.monotonic() >= cut:
                    raise AssertionError("controlled stop-refusal child did not become ready")
                return memory(next(trend)) if ready.exists() else memory(75)

            with patch.object(guard, "interrupt_owned", side_effect=RuntimeError("stop request refused")):
                with self.assertRaisesRegex(RuntimeError, "stop request refused"):
                    self.run_owned(self.waiting_command(ready), path, reading)
            receipt = json.loads((path / "receipt.json").read_text())
            self.assertEqual(receipt["child_exit"], -signal.SIGKILL)
            self.assertIn("stop request refused", receipt["error"])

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

    def test_spike_flat_and_falling_readings_do_not_abort_even_with_pressure_flags(self):
        for values, level in (((95, 94, 94), 1), ((92, 92, 92), 2),
                              ((93, 92, 91), 4), ((85, 86, 89), 4)):
            with fixture() as path, self.subTest(used=values, pressure=level):
                ready, release = path / "ready", path / "release"
                code = ("from pathlib import Path; import time; "
                        f"Path({str(ready)!r}).write_text('ready'); "
                        f"release=Path({str(release)!r}); deadline=time.monotonic()+3\n"
                        "while not release.exists() and time.monotonic()<deadline: time.sleep(.005)\n"
                        "raise SystemExit(0 if release.exists() else 9)")
                observed = []
                deadline = time.monotonic() + 3

                def reading():
                    if time.monotonic() >= deadline:
                        raise AssertionError("controlled non-rising child did not finish")
                    if ready.exists() and len(observed) < len(values):
                        used = values[len(observed)]
                        observed.append(used)
                        if len(observed) == len(values):
                            release.write_text("release")
                        return guard.Memory(100, 100 - used, "controlled non-rising usage", pressure_level=level)
                    return memory(75)

                result = self.run_owned([sys.executable, "-I", "-B", "-S", "-c", code], path, reading)
                self.assertEqual((result["reason"], result["child_exit"]), ("completed", 0))
                self.assertEqual(observed, list(values))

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
