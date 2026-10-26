#!/usr/bin/env python3
"""Paired native resource-limit premise probe, not image/launcher qualification."""

import json
import math
import os
import resource
import signal
import sys
import time
import uuid

import harness_private_store as store
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_runtime_profile import relative_path

MEMORY_LIMIT = 48 * 1024 * 1024
ALLOCATION = 128 * 1024 * 1024
CPU_LIMIT = 1
CPU_WORK = 3.2
CASES = ("memory-positive", "memory-limited", "cpu-positive", "cpu-limited")
NATIVE_CASES = ("native-memory", "native-cpu")


def native_worker(case, relative):
    """Independent Darwin public C ABI re-derivation, no private API flags."""
    import ctypes
    if sys.platform != "darwin" or case not in NATIVE_CASES:
        raise store.Refused("Darwin public C ABI control required")
    relative_path(relative)

    class Limit(ctypes.Structure):
        _fields_ = [("current", ctypes.c_uint64), ("maximum", ctypes.c_uint64)]

    library = ctypes.CDLL(None, use_errno=True)
    library.setrlimit.argtypes = [ctypes.c_int, ctypes.POINTER(Limit)]
    library.setrlimit.restype = ctypes.c_int
    kind = resource.RLIMIT_AS if case == "native-memory" else resource.RLIMIT_CPU
    ceiling = MEMORY_LIMIT if case == "native-memory" else CPU_LIMIT
    value = Limit(ceiling, ceiling)
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        ctypes.set_errno(0)
        returned = library.setrlimit(kind, ctypes.byref(value))
        error = ctypes.get_errno()
        work.create_file("admitted.json", json.dumps({
            "case": case, "native_call_return": returned, "native_errno": error,
            "requested_ceiling": ceiling, "observed_limit": list(resource.getrlimit(kind)),
            "xcpu_handler_default": signal.getsignal(signal.SIGXCPU) == signal.SIG_DFL,
            "xcpu_blocked": signal.SIGXCPU in signal.pthread_sigmask(signal.SIG_BLOCK, [])}).encode())
        result = {"case": case, "outcome": "native-limit-setup-refused"}
        if returned == 0 and case == "native-memory":
            try:
                data = bytearray(ALLOCATION)
                page = os.sysconf("SC_PAGE_SIZE")
                for offset in range(0, len(data), page):
                    data[offset] = 1
                result.update(outcome="allocated-and-touched", bytes=len(data))
            except (MemoryError, OSError):
                result["outcome"] = "allocation-refused"
        elif returned == 0:
            started = time.process_time()
            while time.process_time() - started < CPU_WORK:
                pass
            usage = resource.getrusage(resource.RUSAGE_SELF)
            result.update(outcome="cpu-work-completed",
                          cpu_work_seconds=round(time.process_time() - started, 3),
                          rusage_cpu_seconds=round(usage.ru_utime + usage.ru_stime, 3),
                          xcpu_pending=signal.SIGXCPU in signal.sigpending())
        work.create_file("completed.json", json.dumps(result).encode())
    return 0


def worker(case, relative):
    if case not in CASES:
        raise store.Refused("fixed limit control required")
    relative_path(relative)
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        limited = case.endswith("limited")
        if case.startswith("memory"):
            setup = {}
            if limited:
                try:
                    resource.setrlimit(resource.RLIMIT_AS, (MEMORY_LIMIT, MEMORY_LIMIT))
                except (ValueError, OSError) as error:
                    setup = {"outcome": "limit-setup-refused", "error_class": type(error).__name__}
            work.create_file("admitted.json", json.dumps({
                "case": case, "address_space_limit": list(resource.getrlimit(resource.RLIMIT_AS)),
                "requested_bytes": ALLOCATION}).encode())
            if setup:
                work.create_file("completed.json", json.dumps({"case": case, **setup}).encode())
                return 0
            try:
                data = bytearray(ALLOCATION)
                page = os.sysconf("SC_PAGE_SIZE")
                for offset in range(0, len(data), page):
                    data[offset] = 1
                result = {"case": case, "outcome": "allocated-and-touched", "bytes": len(data),
                          "pages_touched": sum(data[offset] for offset in range(0, len(data), page)),
                          "page_bytes": page,
                          "ru_maxrss_raw": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}
            except (MemoryError, OSError):
                result = {"case": case, "outcome": "allocation-refused"}
        else:
            handler = signal.getsignal(signal.SIGXCPU)
            blocked = signal.pthread_sigmask(signal.SIG_BLOCK, [])
            if limited:
                resource.setrlimit(resource.RLIMIT_CPU, (CPU_LIMIT, CPU_LIMIT))
            work.create_file("admitted.json", json.dumps({
                "case": case, "cpu_limit": list(resource.getrlimit(resource.RLIMIT_CPU)),
                "xcpu_handler_default": handler == signal.SIG_DFL,
                "xcpu_handler_ignored": handler == signal.SIG_IGN,
                "xcpu_blocked": signal.SIGXCPU in blocked,
                "requested_cpu_seconds": CPU_WORK}).encode())
            started = time.process_time()
            while time.process_time() - started < CPU_WORK:
                pass
            result = {"case": case, "outcome": "cpu-work-completed",
                      "rusage_cpu_seconds": round(resource.getrusage(resource.RUSAGE_SELF).ru_utime
                                                  + resource.getrusage(resource.RUSAGE_SELF).ru_stime, 3),
                      "xcpu_pending": signal.SIGXCPU in signal.sigpending(),
                      "cpu_work_seconds": round(time.process_time() - started, 3)}
        work.create_file("completed.json", json.dumps(result).encode())
    return 0


def qualifies(report):
    if (not isinstance(report, dict) or report.get("scope") != "native preparation limit premise only"
            or report.get("platform") not in ("darwin", "linux")
            or type(report.get("vm_workload_starts")) is not int or report["vm_workload_starts"] != 0
            or type(report.get("provider_requests")) is not int or report["provider_requests"] != 0
            or report.get("launch_qualified") is not False):
        return False
    cases = report.get("cases")
    if not isinstance(cases, dict) or set(cases) != set(CASES):
        return False
    for name, row in cases.items():
        if (not isinstance(row, dict) or not isinstance(row.get("admitted"), dict)
                or row["admitted"].get("case") != name
                or type(row.get("child_exit")) is not int or row.get("direct_child_reaped") is not True
                or type(row.get("elapsed_seconds")) not in (float, int)
                or not math.isfinite(row["elapsed_seconds"]) or not 0 < row["elapsed_seconds"] < 5
                or (row.get("completed") is not None and not isinstance(row["completed"], dict))):
            return False
    positive = cases["memory-positive"]
    memory = cases["memory-limited"]
    cpu_positive, cpu = cases["cpu-positive"], cases["cpu-limited"]

    def completed(row):
        return row.get("completed") or {}

    def exact_limit(value, expected):
        return (isinstance(value, list) and len(value) == 2
                and all(type(item) is int for item in value) and value == [expected, expected])

    return (positive["child_exit"] == 0 and "runner_refusal" not in positive
            and completed(positive).get("outcome") == "allocated-and-touched"
            and completed(positive).get("case") == "memory-positive"
            and completed(positive).get("bytes") == ALLOCATION
            and type(positive["completed"].get("pages_touched")) is int
            and positive["completed"]["pages_touched"] > 0
            and type(positive["completed"].get("page_bytes")) is int
            and positive["completed"]["pages_touched"] * positive["completed"]["page_bytes"] == ALLOCATION
            and memory["child_exit"] == 0
            and "runner_refusal" not in memory
            and exact_limit(memory["admitted"].get("address_space_limit"), MEMORY_LIMIT)
            and completed(memory).get("outcome") == "allocation-refused"
            and completed(memory).get("case") == "memory-limited"
            and cpu_positive["child_exit"] == 0 and "runner_refusal" not in cpu_positive
            and completed(cpu_positive).get("outcome") == "cpu-work-completed"
            and completed(cpu_positive).get("case") == "cpu-positive"
            and type(completed(cpu_positive).get("cpu_work_seconds")) in (float, int)
            and CPU_WORK <= completed(cpu_positive)["cpu_work_seconds"] < 5
            and exact_limit(cpu["admitted"].get("cpu_limit"), CPU_LIMIT)
            and cpu["child_exit"] in (-signal.SIGKILL, -signal.SIGXCPU)
            and cpu.get("completed") is None
            and cpu.get("runner_refusal") == "public command failed")


def probe():
    # Capture only direct children created by this diagnostic; no process census
    # or signaling of other jobs, no inherited parent environment.
    from unittest import mock
    import harness_runtime_dependencies as runtime
    name = "target/harness-gateway-probes/preparation-limits/" + uuid.uuid4().hex
    result = {"scope": "native preparation limit premise only", "platform": sys.platform,
              "native_rlimit_as": resource.RLIMIT_AS, "native_rlimit_rss": resource.RLIMIT_RSS,
              "vm_workload_starts": 0, "provider_requests": 0, "launch_qualified": False,
              "evidence": name, "cases": {}, "native_api_cases": {}}
    with store.Directory.root() as root, root.walk(name, create=True, private=True) as directory:
        for case in (*CASES, *(NATIVE_CASES if sys.platform == "darwin" else ())):
            with directory.walk(case, create=True, private=True) as work:
                children, real_launch = [], runtime.subprocess.Popen

                def launched(*args, **kwargs):
                    child = real_launch(*args, **kwargs)
                    children.append(child)
                    return child

                started = time.monotonic()
                row = {}
                diagnostics, real_read = bytearray(), runtime.os.read

                def observed_read(fd, count):
                    data = real_read(fd, count)
                    if children and fd == children[0].stderr.fileno():
                        diagnostics.extend(data[:16384 - len(diagnostics)])
                    return data

                try:
                    with mock.patch.object(runtime.subprocess, "Popen", side_effect=launched), \
                            mock.patch.object(runtime.os, "read", side_effect=observed_read):
                        stdout, stderr = bounded_command(
                            [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_preparation_limits.py"),
                             "--native-worker" if case in NATIVE_CASES else "--worker", case, work.relative],
                            work, deadline=started + 5)
                    if stdout or stderr:
                        raise store.Refused("unexpected limit worker diagnostic")
                except store.Refused as error:
                    row["runner_refusal"] = str(error)  # fixed host-side classifications only
                if diagnostics:
                    # Known synthetic worker only; never emit raw stderr or
                    # extend this diagnostic capture to credentialed providers.
                    work.create_file("worker.stderr", bytes(diagnostics), maximum=16384)
                    row["private_stderr_retained"] = True
                row.update({"child_exit": children[0].returncode if children else None,
                            "direct_child_reaped": len(children) == 1 and children[0].returncode is not None,
                            "elapsed_seconds": round(time.monotonic() - started, 3)})
                try:
                    row["admitted"] = json.loads(work.read_file("admitted.json"))
                except FileNotFoundError:
                    row["admitted"] = None  # startup is unknown, never enforcement proof
                try:
                    row["completed"] = json.loads(work.read_file("completed.json"))
                except FileNotFoundError:
                    row["completed"] = None
                result["native_api_cases" if case in NATIVE_CASES else "cases"][case] = row
        result["resource_premise_qualified"] = qualifies(result)
        directory.create_file("receipt.json", json.dumps(result, sort_keys=True).encode())
    return result


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "--worker":
        return worker(sys.argv[2], sys.argv[3])
    if len(sys.argv) == 4 and sys.argv[1] == "--native-worker":
        return native_worker(sys.argv[2], sys.argv[3])
    if len(sys.argv) != 1:
        print("fixed preparation-limit diagnostic required", file=sys.stderr)
        return 2
    report = probe()
    print(json.dumps(report, sort_keys=True))
    return 0 if qualifies(report) else 1


if __name__ == "__main__":
    sys.exit(main())
