#!/usr/bin/env python3
"""Observe at most twenty original partial-output controls; stop on failure.

Frozen diagnostic for PEER-COLLAB cleanup cause3.12. It delegates every native
call unchanged and retains actual signal, waitid and group-census results. The
wrappers add observation overhead, so an unreproduced bank proves no repair.
"""

import ctypes
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time
import unittest
from unittest import mock


ROOT = Path(__file__).resolve().parents[5]
sys.path[:0] = [str(ROOT / "scripts"), str(ROOT / "scripts/tests")]
import harness_owned_child as owned


def main():
    relative = Path(sys.argv[1])
    if relative.is_absolute() or not (ROOT / relative).resolve().is_relative_to(ROOT):
        raise ValueError("repository-relative owned output required")
    output = ROOT / relative
    sources = [ROOT / "scripts" / name for name in (
        "harness_owned_child.py", "harness_monitored_worker.py",
        "tests/test_harness_monitored_file.py",
    )]
    before = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in sources}
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    context = {"attempt": 0, "signal": None}
    original_killpg, original_waitid = owned.os.killpg, owned.os.waitid
    original_library, original_signal = ctypes.CDLL, owned.signal_group

    with (output / "native-observations.jsonl").open("x") as log:
        pending = []

        def record(kind, **fields):
            # Keep disk I/O outside the observed child-exit/signal boundary.
            pending.append({"kind": kind, "monotonic_ns": time.monotonic_ns(),
                            **context, **fields})

        def flush():
            for row in pending:
                log.write(json.dumps(row) + "\n")
            log.flush()
            pending.clear()

        def killpg(pid, sig):
            try:
                result = original_killpg(pid, sig)
            except OSError as error:
                record("killpg", pid=pid, sig=int(sig), errno=error.errno)
                raise
            record("killpg", pid=pid, sig=int(sig), errno=None)
            return result

        def waitid(*args):
            result = original_waitid(*args)
            record("waitid", pid=args[1], flags=args[2],
                   result=None if result is None else {
                       "pid": result.si_pid, "code": result.si_code, "status": result.si_status})
            return result

        class Census:
            def __init__(self, function):
                object.__setattr__(self, "function", function)

            def __setattr__(self, name, value):
                setattr(self.function, name, value)

            def __call__(self, pid, values, size):
                result = self.function(pid, values, size)
                error = ctypes.get_errno()
                record("proc_listpgrppids", pid=pid, buffer_bytes=size,
                       result=result, errno=error, values=list(values))
                ctypes.set_errno(error)
                return result

        class Library:
            def __init__(self, library):
                self.library = library

            def __getattr__(self, name):
                value = getattr(self.library, name)
                return Census(value) if name == "proc_listpgrppids" else value

        def library(name, *args, **kwargs):
            value = original_library(name, *args, **kwargs)
            return Library(value) if name == "/usr/lib/libproc.dylib" else value

        def signal_group(child, sig, **kwargs):
            context["signal"] = int(sig)
            try:
                result = original_signal(child, sig, **kwargs)
                record("signal_group", pid=child.pid, confirmed=result,
                       child_returncode=child.returncode)
                return result
            finally:
                context["signal"] = None

        attempts = []
        with mock.patch.object(owned.os, "killpg", killpg), \
                mock.patch.object(owned.os, "waitid", waitid), \
                mock.patch.object(ctypes, "CDLL", library), \
                mock.patch.object(owned, "signal_group", signal_group):
            for number in range(1, 21):
                context["attempt"] = number
                print(f"ORIGINAL CONTROL ATTEMPT {number}", flush=True)
                suite = unittest.defaultTestLoader.loadTestsFromName(
                    "test_harness_monitored_file.MonitoredFileControls."
                    "test_real_partial_output_error_reports_known_os_bytes")
                try:
                    result = unittest.TextTestRunner(stream=sys.stdout, verbosity=2).run(suite)
                finally:
                    flush()
                attempts.append({"attempt": number, "run": result.testsRun,
                                 "errors": result.errors, "failures": result.failures})
                if not result.wasSuccessful():
                    break

    after = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in sources}
    assert before == after, "original control and production sources must stay fixed"
    # TestCase instances are process objects; only their stable names are persisted.
    for attempt in attempts:
        for field in ("errors", "failures"):
            attempt[field] = [(case.id(), trace) for case, trace in attempt[field]]
    failed = any(a["errors"] or a["failures"] for a in attempts)
    summary = {"revision": revision, "sources": before, "sources_unchanged": True,
               "attempts": attempts, "result": "failed" if failed else "unreproduced",
               "scope": "native diagnosis only; no repair or qualification"}
    (output / "observed-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({"attempts": len(attempts), "result": summary["result"]}), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
