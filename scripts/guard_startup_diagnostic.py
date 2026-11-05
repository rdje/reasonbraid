#!/usr/bin/env python3
"""RAM-guarded original startup-bank diagnosis; never product qualification.

macOS top/sysctl are necessary read-only OS inputs. Only the direct, unreaped
session leader and its owned process group are signalled. This is no hostile
descendant confinement or bound on OS process creation/cleanup.
"""

import argparse
from dataclasses import dataclass
from decimal import Decimal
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
UNITS = {unit: 1024**index for index, unit in enumerate("BKMGT")}


@dataclass(frozen=True)
class Memory:
    total_bytes: int
    unused_bytes: int
    source: str

    def __post_init__(self):
        if (type(self.total_bytes) is not int or self.total_bytes <= 0
                or type(self.unused_bytes) is not int
                or not 0 <= self.unused_bytes <= self.total_bytes
                or not isinstance(self.source, str)):
            raise ValueError("valid physical-memory observation required")

    def below(self, percent):
        return 100 * (self.total_bytes - self.unused_bytes) < percent * self.total_bytes

    def safe_to_start(self):
        return 100 * (self.total_bytes - self.unused_bytes) <= 80 * self.total_bytes


def parse_memory(total, output):
    lines = [line for line in output.splitlines() if line.startswith("PhysMem:")]
    if len(lines) != 1:
        raise ValueError("one native physical-memory line required")
    number = r"[0-9]+(?:\.[0-9]+)?"
    match = re.fullmatch(rf"PhysMem: {number}[BKMGT] used \(.+\), ({number})([BKMGT]) unused\.", lines[0])
    if match is None:
        raise ValueError("unrecognized native physical-memory format")
    # Allow one displayed step for rounding uncertainty, then floor to bytes.
    # Policy uses this conservative unused bound, not the rounded 'used' field.
    amount = Decimal(match[1])
    if amount * UNITS[match[2]] > total:
        raise ValueError("reported unused memory exceeds physical total")
    step = Decimal(1).scaleb(amount.as_tuple().exponent)
    unused = int(max(Decimal(0), amount - step) * UNITS[match[2]])
    return Memory(total, unused, output)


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
    output = query(["/usr/bin/top", "-l", "1", "-n", "0"])
    return parse_memory(int(total), output)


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
                           for x in command], "reason": None, "child_exit": None}
    child = first_error = None
    urgent = False

    def observe():
        memory = read_memory()
        if not isinstance(memory, Memory):
            raise ValueError("typed memory observation required")
        event(output, "memory", **memory.__dict__)
        return memory

    try:
        available()
        for sample in range(2):
            if not observe().safe_to_start():
                receipt["reason"] = "unsafe_before_start"
                break
            if sample == 0:
                time.sleep(interval)
        if receipt["reason"] is None:
            with (output / "bank.log").open("wb") as log:
                child = subprocess.Popen(command, cwd=ROOT, stdout=log,
                                         stderr=subprocess.STDOUT, start_new_session=True)
                receipt["pid"] = child.pid
                while not exited_unreaped(child):
                    memory = observe()
                    if not memory.below(86):
                        receipt["reason"] = "ram_limit"
                        urgent = not memory.below(90)
                        break
                    time.sleep(interval)
                if receipt["reason"] is None:
                    receipt["reason"] = "completed"
    except BaseException as error:
        first_error = error
        receipt["reason"] = "interrupted" if isinstance(error, KeyboardInterrupt) else "observation_or_run_failed"
    finally:
        if child is not None:
            if receipt["reason"] != "completed" and not urgent:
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
