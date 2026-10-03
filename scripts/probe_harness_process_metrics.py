#!/usr/bin/env python3
"""Finite trusted paired calibration of public owned-child Darwin metrics."""

from dataclasses import asdict
import json
import math
import os
import platform
import resource
import selectors
import subprocess
import sys
import time
import uuid

import harness_private_store as store
from harness_process_metrics import OwnedMetrics
from harness_runtime_dependencies import kill_and_reap

BYTES = 64 * 1024 * 1024
CPU_SECONDS = 0.4
INTERVAL = 0.02


def worker(relative):
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        os.write(1, b"baseline\n")
        time.sleep(0.3)
        page = os.sysconf("SC_PAGESIZE")
        before = time.process_time()
        before_usage = resource.getrusage(resource.RUSAGE_SELF)
        data = bytearray(BYTES)
        for offset in range(0, BYTES, page):
            data[offset] = 7
        busy = time.process_time()
        while time.process_time() - busy < CPU_SECONDS:
            pass
        after_usage = resource.getrusage(resource.RUSAGE_SELF)
        result = {"allocated_bytes": len(data), "page_size": page,
                  "pages_touched": len(range(0, BYTES, page)),
                  "process_cpu_seconds": time.process_time() - before,
                  "rusage_cpu_seconds": ((after_usage.ru_utime + after_usage.ru_stime)
                                         - (before_usage.ru_utime + before_usage.ru_stime))}
        work.create_file("completed.json", json.dumps(result).encode())
        os.write(1, b"done\n")
        time.sleep(0.3)


def qualifies(result):
    if not isinstance(result, dict):
        return False
    try:
        records, worker_result = result["samples"], result["worker"]
        baseline = [row for row in records if row["phase"] == "baseline"]
        done = [row for row in records if row["phase"] == "done"]
        a, b = baseline[0], done[0]
        observed_cpu = (b["cpu_ns"] - a["cpu_ns"]) / 1e9
        observed_memory = b["footprint_bytes"] - a["footprint_bytes"]
        return (result.get("refusal") is None and result.get("stderr_present") is False and result["scope"] == "trusted-owned-direct-child-calibration"
                and result["cpu_units"] == "Mach-ticks-converted-to-nanoseconds-tested"
                and result["footprint_units"] == "bytes-tested-current-not-peak"
                and result["platform"] == "darwin" and type(result["child_exit"]) is int
                and result["child_exit"] == 0 and result["reaped"] is True
                and result["launch_qualified"] is False
                and type(result["vm_children"]) is int and result["vm_children"] == 0
                and type(result["provider_calls"]) is int and result["provider_calls"] == 0
                and type(result["timebase_numer"]) is int and 0 < result["timebase_numer"] < 2**32
                and type(result["timebase_denom"]) is int and 0 < result["timebase_denom"] < 2**32
                and 3 <= len(records) <= 300
                and all(row["cpu_ns"] == row["cpu_ticks"] * result["timebase_numer"]
                        // result["timebase_denom"] for row in records)
                and all(type(row["start_token"]) is int and row["start_token"] > 0
                        and row["start_token"] == a["start_token"] for row in records)
                and all(type(row[key]) is int and row[key] >= 0 for row in records
                        for key in ("cpu_ticks", "cpu_ns", "footprint_bytes", "resident_bytes"))
                and all(row["phase"] in ("startup", "baseline", "done") for row in records)
                and [row["phase"] for row in records] == sorted(
                    [row["phase"] for row in records], key=("startup", "baseline", "done").index)
                and all(type(row[key]) in (int, float) and math.isfinite(row[key])
                        and row[key] >= 0 for row in records for key in ("observed_at", "query_seconds"))
                and all(row["query_seconds"] < 0.1 for row in records)
                and all(records[i]["cpu_ns"] >= records[i-1]["cpu_ns"]
                        and records[i]["observed_at"] >= records[i-1]["observed_at"]
                        for i in range(1, len(records)))
                and type(worker_result["allocated_bytes"]) is int
                and worker_result["allocated_bytes"] == BYTES
                and type(worker_result["page_size"]) is int and worker_result["page_size"] > 0
                and type(worker_result["pages_touched"]) is int
                and worker_result["pages_touched"] * worker_result["page_size"] == BYTES
                and all(type(worker_result[key]) in (int, float) and math.isfinite(worker_result[key])
                        and CPU_SECONDS <= worker_result[key] < 0.8
                        for key in ("process_cpu_seconds", "rusage_cpu_seconds"))
                and abs(observed_cpu - worker_result["process_cpu_seconds"]) < 0.05
                and abs(observed_cpu - worker_result["rusage_cpu_seconds"]) < 0.05
                and BYTES * 0.9 <= observed_memory <= BYTES * 1.1)
    except (KeyError, TypeError, ValueError, IndexError, ZeroDivisionError, OverflowError):
        return False


def probe():
    if sys.platform != "darwin":
        raise store.Refused("native Darwin metric qualification required")
    relative = "target/harness-gateway-probes/process-metrics/" + uuid.uuid4().hex
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        path = store.ROOT / relative
        env = {"PATH": os.defpath, "LANG": "C", "HOME": str(path), "TMPDIR": str(path)}
        child = subprocess.Popen([sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_process_metrics.py"),
                                  "--worker", relative], cwd=path, env=env, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
        samples, output, stderr, phase = [], bytearray(), bytearray(), "startup"
        refusal, metric = None, None
        deadline = time.monotonic() + 5
        try:
            metric = OwnedMetrics(child)
            with selectors.DefaultSelector() as selector:
                for name in ("stdout", "stderr"):
                    pipe = getattr(child, name)
                    os.set_blocking(pipe.fileno(), False)
                    selector.register(pipe, selectors.EVENT_READ, name)
                while selector.get_map():
                    if time.monotonic() >= deadline or len(samples) >= 300:
                        raise store.Refused("metric calibration deadline refused")
                    for key, _ in selector.select(INTERVAL):
                        data = os.read(key.fd, 129)
                        if not data:
                            selector.unregister(key.fileobj)
                            continue
                        if key.data == "stderr":
                            if len(stderr) + len(data) > 16384:
                                raise store.Refused("metric calibration stderr refused")
                            stderr.extend(data)
                            continue
                        output.extend(data)
                        expected = b"baseline\ndone\n"
                        if len(output) > len(expected) or not expected.startswith(output):
                            raise store.Refused("metric calibration markers refused")
                        if output.startswith(b"baseline\n"):
                            phase = "done" if output == expected else "baseline"
                    # Query before wait/poll reaps the PID; the API permits zombies.
                    samples.append({**asdict(metric.sample()), "phase": phase})
            child.wait(timeout=max(0, deadline - time.monotonic()))
        except (store.Refused, subprocess.TimeoutExpired) as error:
            refusal = str(error) if isinstance(error, store.Refused) else "metric calibration deadline refused"
        finally:
            try:
                kill_and_reap(child)
            finally:
                child.stdout.close(); child.stderr.close()
        if stderr:
            work.create_file("worker.stderr", bytes(stderr), maximum=16384)
        try:
            completion = json.loads(work.read_file("completed.json", maximum=4096))
        except FileNotFoundError:
            completion = None
        result = {"scope": "trusted-owned-direct-child-calibration", "platform": sys.platform,
                  "os_version": platform.mac_ver()[0], "cpu_units": "Mach-ticks-converted-to-nanoseconds-tested",
                  "footprint_units": "bytes-tested-current-not-peak", "sample_interval_seconds": INTERVAL,
                  "timebase_numer": metric.numer if metric else None, "timebase_denom": metric.denom if metric else None,
                  "samples": samples, "worker": completion, "refusal": refusal,
                  "stderr_present": bool(stderr),
                  "child_exit": child.returncode, "reaped": child.returncode is not None,
                  "work": relative, "vm_children": 0, "provider_calls": 0, "launch_qualified": False}
        result["metric_qualified"] = qualifies(result)
        work.create_file("receipt.json", json.dumps(result, indent=2).encode())
        return result


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--worker":
        worker(sys.argv[2])
    elif len(sys.argv) == 1:
        report = probe()
        print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["metric_qualified"] else 1)
    else:
        raise store.Refused("fixed metric diagnostic arguments required")
