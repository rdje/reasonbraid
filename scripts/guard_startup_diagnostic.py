#!/usr/bin/env python3
"""RAM-guarded original startup-bank diagnosis; never product qualification.

macOS meminfo/sysctl are necessary read-only OS inputs. Only the direct, unreaped
session leader and its owned process group are signalled. This is no hostile
descendant confinement or bound on OS process creation/cleanup.
"""

import argparse
from collections import deque
import csv
from dataclasses import dataclass
import io
import json
import math
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time
import traceback

from harness_owned_child import available, exited_unreaped, kill_and_reap, signal_group
from run_checkpoint import git, now

ROOT = Path(__file__).resolve().parents[1]
METRIC = "macos_cache_excluding_physical_v1"
RAM_POLICY = "above90_three_increasing_v1"


@dataclass(frozen=True)
class Memory:
    total_bytes: int
    available_bytes: int
    source: str
    pressure_level: int = 1
    metric: str = METRIC

    def __post_init__(self):
        if (type(self.total_bytes) is not int or self.total_bytes <= 0
                or type(self.available_bytes) is not int
                or not 0 <= self.available_bytes <= self.total_bytes
                or not isinstance(self.source, str)
                or type(self.pressure_level) is not int or self.pressure_level not in (1, 2, 4)
                or self.metric != METRIC):
            raise ValueError("valid physical-memory observation required")

    @property
    def used_bytes(self):
        return self.total_bytes - self.available_bytes

    def below(self, percent):
        return 100 * self.used_bytes < percent * self.total_bytes


def rising_above_90(readings):
    """Three consecutive above-90% observations, each higher than the last.

    Pressure flags are retained separately; neither a flag nor an isolated
    percentage is a trend. Compare exact fractions, without display rounding.
    """
    return (len(readings) == 3
            and all(100 * value.used_bytes > 90 * value.total_bytes for value in readings)
            and all(right.used_bytes * left.total_bytes > left.used_bytes * right.total_bytes
                    for left, right in zip(readings, list(readings)[1:])))


def parse_memory(total, output, pressure):
    """Exact byte counters, excluding reclaimable cache rather than all inactive pages.

    meminfo(1) defines the CSV categories/units. Purgeable is a subset of
    anonymous, not an additional physical category. Reserved/unaccounted RAM
    stays used; compressed physical storage stays used; on-disk swap is not RAM.
    This conservative headroom metric is not a byte-exact Activity Monitor API.
    """
    if (type(total) is not int or total <= 0 or not isinstance(output, str)
            or not isinstance(pressure, str) or pressure.strip() not in ("1", "2", "4")):
        raise ValueError("valid physical total and native pressure level required")
    try:
        rows = list(csv.reader(io.StringIO(output), strict=True))
    except csv.Error as error:
        raise ValueError("invalid native memory CSV") from error
    if (len(rows) != 2 or len(rows[0]) != len(rows[1])
            or len(set(rows[0])) != len(rows[0])):
        raise ValueError("one unambiguous native memory CSV sample required")
    values = dict(zip(rows[0], rows[1]))
    required = ("free", "cached_files", "anonymous_purgeable", "anonymous")
    if any(re.fullmatch(r"[0-9]+", values.get(name, "")) is None for name in required):
        raise ValueError("native memory byte counters required")
    counts = {name: int(values[name]) for name in required}
    if (any(value > total for value in counts.values())
            or counts["anonymous_purgeable"] > counts["anonymous"]):
        raise ValueError("impossible native memory byte counters")
    available = sum(counts[name] for name in required[:3])
    source = json.dumps({"meminfo_csv": output, "pressure": pressure})
    return Memory(total, available, source, pressure_level=int(pressure))


def native_memory():
    if sys.platform != "darwin":
        raise RuntimeError("native startup diagnosis requires macOS")
    options = dict(stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=2, check=True)
    def query(command):
        try:
            return subprocess.run(command, **options).stdout
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
            def text(value):
                return value.decode(errors="replace") if isinstance(value, bytes) else value
            details = {"command": command, "stdout": text(error.stdout), "stderr": text(error.stderr),
                       "status": getattr(error, "returncode", "timeout")}
            raise RuntimeError("native memory query failed: " + json.dumps(details)) from error
    total = query(["/usr/sbin/sysctl", "-n", "hw.memsize"]).strip()
    # /dev/stdout is the child's output stream, not an off-volume data store.
    # No rounded display values, cache flush, allocation or pressure simulation.
    output = query(["/usr/bin/meminfo", "--csv", "/dev/stdout", "--quiet"])
    pressure = query(["/usr/sbin/sysctl", "-n", "kern.memorystatus_vm_pressure_level"])
    return parse_memory(int(total), output, pressure)


def event(output, kind, **fields):
    with (output / "events.jsonl").open("a", encoding="utf-8") as stream:
        stream.write(json.dumps({"time": now(), "kind": kind, **fields}) + "\n")
        stream.flush()
        os.fsync(stream.fileno())


def finish_owned(child):
    """Keep the original PID until final group signals and direct wait finish.

    Retain the first cleanup failure and refuse success even after recovery.
    Unconfirmed, unreaped cleanup stays on this stack; no command is retried.
    """
    first_error = None
    while child.returncode is None:
        try:
            kill_and_reap(child, grace=0)
        except BaseException as error:
            if first_error is None:
                first_error = error
            if child.returncode is None:
                try:
                    time.sleep(0.05)
                except BaseException as interrupted:
                    if first_error is None:
                        first_error = interrupted
    if first_error is not None:
        raise first_error


def interrupt_owned(child):
    if not signal_group(child, signal.SIGINT):
        raise RuntimeError("owned diagnostic interruption unconfirmed")
    until = time.monotonic() + 0.5
    while not exited_unreaped(child) and time.monotonic() < until:
        time.sleep(0.01)


def run_guarded(command, output, *, read_memory=native_memory, interval=1):
    """One trusted diagnostic command; injected readings are for tiny controls."""
    if (not isinstance(command, list) or not command
            or any(not isinstance(value, str) or "\0" in value for value in command)):
        raise ValueError("nonempty diagnostic argument list required")
    if type(interval) not in (int, float) or not math.isfinite(interval) or not 0 < interval <= 1:
        raise ValueError("positive monitoring interval at most one second required")
    output.mkdir(parents=True, exist_ok=True)
    receipt = {"scope": "diagnostic only; no qualification", "started_at": now(),
               "command": [str(Path(x).relative_to(ROOT)) if str(x).startswith(str(ROOT) + "/") else x
                           for x in command], "reason": None, "child_exit": None,
               "ram_policy": RAM_POLICY, "interval_seconds": interval,
               "cooperative_stop_attempted": False}
    child = first_error = None
    readings = deque(maxlen=3)

    def observe():
        memory = read_memory()
        if not isinstance(memory, Memory):
            raise ValueError("typed memory observation required")
        event(output, "memory", **memory.__dict__)
        readings.append(memory)
        return memory

    try:
        available()
        for sample in range(3):
            observe()
            if rising_above_90(readings):
                receipt["reason"] = "unsafe_before_start"
                break
            if sample < 2:
                time.sleep(interval)
        if receipt["reason"] is None:
            with (output / "bank.log").open("wb") as log:
                child = subprocess.Popen(command, cwd=ROOT, stdout=log,
                                         stderr=subprocess.STDOUT, start_new_session=True)
                receipt["pid"] = child.pid
                while not exited_unreaped(child):
                    observe()
                    if rising_above_90(readings):
                        receipt["reason"] = "ram_rising_above_90"
                        break
                    time.sleep(interval)
                if receipt["reason"] is None:
                    receipt["reason"] = "completed"
    except BaseException as error:
        first_error = error
        receipt["reason"] = "interrupted" if isinstance(error, KeyboardInterrupt) else "observation_or_run_failed"
    finally:
        if child is not None:
            if receipt["reason"] != "completed":
                # Trusted wrappers supervise commands in separate sessions.
                # Give their existing bounded SIGINT path a chance to forward
                # stop before final group cleanup kills the wrapper itself.
                # This is cooperation, not whole-tree containment evidence.
                receipt["cooperative_stop_attempted"] = True
                try:
                    interrupt_owned(child)
                except BaseException as error:
                    if first_error is None:
                        first_error = error
            try:
                finish_owned(child)
            except BaseException as error:
                if first_error is None:
                    first_error = error
                receipt["reason"] = "cleanup_failed"
            receipt["child_exit"] = child.returncode
        receipt["ended_at"] = now()
        if first_error is not None:
            receipt["error"] = "".join(traceback.format_exception(first_error))
        try:
            (output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
        except BaseException as write_error:
            if first_error is not None:
                raise BaseExceptionGroup("diagnostic and receipt failures", [first_error, write_error]) from None
            raise
    if first_error is not None:
        raise first_error
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--banks", type=int, choices=(1, 2, 3), default=3)
    args = parser.parse_args()
    revision = git("rev-parse", "HEAD", cwd=ROOT)
    if git("status", "--porcelain", cwd=ROOT):
        parser.error("commit before native bank capture; clean revision required")
    base = ROOT / "target/ci-repair_2026-11-05/serial-startup-timeout"
    base.mkdir(parents=True, exist_ok=True)
    output = Path(tempfile.mkdtemp(dir=base, prefix="ram-guarded-"))
    (output / "scope.json").write_text(json.dumps({
        "revision": revision, "clean_tree": True, "banks_maximum": args.banks,
        "full_checkpoint": False, "fix_or_push_authority": False,
    }, indent=2) + "\n")
    print("DIAGNOSTIC ONLY; evidence:", output.relative_to(ROOT), flush=True)
    command = [sys.executable, "-B", str(ROOT / "docs/tasks/artifacts/peer-collab/"
                                      "checkpoint_2026_11_05/startup_refusal_probe.py"), "--bank"]
    for number in range(1, args.banks + 1):
        receipt = run_guarded(command, output / f"bank-{number}")
        print(json.dumps({"bank": number, "reason": receipt["reason"],
                          "child_exit": receipt["child_exit"]}), flush=True)
        if receipt["reason"] != "completed" or receipt["child_exit"] != 0:
            return 1
    print("Diagnostic banks completed; no causal repair or checkpoint qualification", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
