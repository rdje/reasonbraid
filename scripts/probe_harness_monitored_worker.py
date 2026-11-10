#!/usr/bin/env python3
"""Finite native controls for explicitly monitored trusted preparation workers."""

import os
import sys
import time


CASES = {"positive": "completed", "cpu": "cpu_guard", "footprint": "footprint_guard",
         "deadline": "deadline", "cancel": "cancelled", "metric": "observation_unknown",
         "output": "output_limit", "failed": "child_failed"}


def worker(case):
    if case not in CASES:
        import harness_private_store as store
        raise store.Refused("fixed monitored worker required")
    if case == "positive":
        data = bytearray(8 * 1024 * 1024)
        for index in range(0, len(data), os.sysconf("SC_PAGESIZE")):
            data[index] = 1
        time.sleep(0.08)
        print("positive", flush=True)
    elif case == "cpu":
        print("cpu", flush=True)
        started = time.process_time()
        while time.process_time() - started < 1:
            pass
    elif case == "footprint":
        print("footprint", flush=True)
        data = bytearray(64 * 1024 * 1024)
        for index in range(0, len(data), os.sysconf("SC_PAGESIZE")):
            data[index] = 1
        time.sleep(0.3)
    elif case in ("deadline", "cancel", "metric"):
        import signal
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        print(case, flush=True)
        time.sleep(3)
    elif case == "output":
        os.write(1, b"x" * 256)
    elif case == "failed":
        raise SystemExit(9)


# A cold-cache worker must reach its marker/TERM handler within the existing
# 0.15s controls. Parent-only monitoring and diagnostic imports otherwise consume
# that budget before the workload begins. Keep the actual child limits intact.
if __name__ == "__main__" and len(sys.argv) == 3 and sys.argv[1] == "--worker":
    worker(sys.argv[2])
    raise SystemExit(0)

import json
import threading
from unittest import mock
import uuid

import harness_monitored_worker as monitor
import harness_private_store as store


def qualifies(result):
    if (not isinstance(result, dict) or result.get("scope") != "native-monitored-trusted-worker"
            or not monitor.supported_host_profile(result.get("host_profile"))):
        return False
    try:
        if (result["launch_qualified"] is not False or type(result["vm_children"]) is not int
                or result["vm_children"] != 0 or type(result["provider_calls"]) is not int
                or result["provider_calls"] != 0 or result["hard_tree_preflight_zero_children"] is not True
                or set(result["cases"]) != set(CASES)):
            return False
        for name, outcome in CASES.items():
            row = result["cases"][name]
            if (row["outcome"] != outcome or row["strength"] != "monitored"
                    or row["accounting_scope"] != "trusted-direct-process"
                    or row["hard_caps"] is not False or row["launch_qualified"] is not False
                    or row["direct_child_reaped"] is not True or row["group_signals_confirmed"] is not True
                    or type(row["child_exit"]) is not int or not monitor.finite(row["elapsed_seconds"], 0, 5)
                    or row["peak_memory_bytes"] is not None or row["process_tree_cpu_seconds"] is not None
                    or row["process_tree_memory_bytes"] is not None):
                return False
            capacity = 128 if name == "output" else 16384
            if (not monitor.finite(row["cpu_guard_seconds"], 0.05, 30)
                    or row["cpu_guard_seconds"] != (0.2 if name == "cpu" else 1)
                    or type(row["footprint_guard_bytes"]) is not int
                    or row["footprint_guard_bytes"] != (48 if name == "footprint" else 128) * 1024 * 1024
                    or not monitor.finite(row["interval_seconds"], 0.01, 0.05)
                    or type(row["output_retained_bytes"]) is not int
                    or type(row["output_observed_bytes"]) is not int
                    or not 0 <= row["output_retained_bytes"] <= row["output_observed_bytes"] <= capacity + 1
                    or row["output_retained_bytes"] > capacity
                    or row["output_complete"] is not (name in ("positive", "failed"))):
                return False
            if name in ("cpu", "footprint", "deadline", "cancel", "metric") and row["child_exit"] >= 0:
                return False
            if name in ("deadline", "cancel") and row["child_exit"] != -9:
                return False
            if name == "output" and row["output_observed_bytes"] != 129:
                return False
            if name == "metric":
                if (type(row["sample_count"]) is not int or row["sample_count"] != 0
                        or row["cpu_observed_seconds"] is not None
                        or row["footprint_max_observed_bytes"] is not None
                        or row["process_start_token"] is not None):
                    return False
            elif (type(row["sample_count"]) is not int or not row["sample_count"] > 0
                  or type(row["process_start_token"]) is not int or row["process_start_token"] <= 0
                  or not monitor.finite(row["cpu_observed_seconds"], 0, 5)
                  or type(row["footprint_max_observed_bytes"]) is not int
                  or row["footprint_max_observed_bytes"] <= 0
                  or not monitor.finite(row["max_query_seconds"], 0, 0.1)):
                return False
            if name in ("positive", "cpu", "footprint", "deadline", "cancel") and row["worker_marker_seen"] is not True:
                return False
            if name == "positive" and (row["child_exit"] != 0 or row["final_cpu_observed"] is not True):
                return False
            if name == "cpu" and (row["cpu_observed_seconds"] < row["cpu_guard_seconds"]
                                  or not monitor.finite(row["cpu_observed_overshoot_seconds"], 0, 1)):
                return False
            if name == "footprint" and (row["footprint_max_observed_bytes"] < row["footprint_guard_bytes"]
                                        or type(row["footprint_observed_overshoot_bytes"]) is not int
                                        or row["footprint_observed_overshoot_bytes"] < 0):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host():
        raise store.Refused("native monitored host qualification required")
    relative = "target/harness-gateway-probes/monitored-worker/" + uuid.uuid4().hex
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        result = {"scope": "native-monitored-trusted-worker", "host_profile": monitor.host_profile(),
                  "cases": {}, "work": relative,
                  "vm_children": 0, "provider_calls": 0, "launch_qualified": False}
        for case in CASES:
            with attempts.walk(case, create=True, private=True) as work:
                limits = monitor.Limits(0.2 if case == "cpu" else 1,
                                        (48 if case == "footprint" else 128) * 1024 * 1024,
                                        time.monotonic() + (0.15 if case == "deadline" else 4),
                                        output_bytes=128 if case == "output" else 16384)
                cancellation = threading.Event() if case == "cancel" else None
                timer = threading.Timer(0.15, cancellation.set) if cancellation else None
                if timer:
                    timer.start()
                arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_monitored_worker.py"),
                             "--worker", case]
                try:
                    if case == "metric":
                        with mock.patch.object(monitor.OwnedMetrics, "sample",
                                               side_effect=store.Refused("synthetic missing metric")):
                            stdout, stderr, row = monitor.monitored_command(
                                arguments, work, limits, strength="monitored",
                                accounting_scope="trusted-direct-process", cancel=cancellation)
                    else:
                        stdout, stderr, row = monitor.monitored_command(
                            arguments, work, limits, strength="monitored",
                            accounting_scope="trusted-direct-process", cancel=cancellation)
                finally:
                    if timer:
                        timer.join()
                row["worker_marker_seen"] = (stdout == b"positive\n" if case == "positive"
                                             else (case + "\n").encode() in stdout)
                if stdout:
                    work.create_file("stdout", stdout, maximum=16384)
                if stderr:
                    work.create_file("stderr", stderr, maximum=16384)
                work.create_file("receipt.json", json.dumps(row, indent=2).encode())
                result["cases"][case] = row
        with mock.patch.object(monitor.subprocess, "Popen") as launch:
            for strength, scope in (("hard", "trusted-direct-process"), ("monitored", "whole-tree")):
                try:
                    monitor.monitored_command([sys.executable], attempts,
                                              monitor.Limits(1, 128 * 1024 * 1024, time.monotonic() + 1),
                                              strength=strength, accounting_scope=scope)
                except store.Refused:
                    pass
                else:
                    raise store.Refused("unsupported guarantee admitted")
            launch.assert_not_called()
        result["hard_tree_preflight_zero_children"] = True
        result["monitored_controls_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode())
        return result


if __name__ == "__main__":
    if len(sys.argv) == 1:
        report = probe(); print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["monitored_controls_qualified"] else 1)
    else:
        raise store.Refused("fixed monitored diagnostic arguments required")
