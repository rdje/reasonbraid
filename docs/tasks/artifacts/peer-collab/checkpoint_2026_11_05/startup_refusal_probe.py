#!/usr/bin/env python3
"""Diagnostic parent observation only; never qualification or a timeout waiver."""

from functools import partial
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import traceback
import unittest
from unittest.mock import patch


ROOT = next(p for p in Path(__file__).resolve().parents if (p / "Cargo.toml").is_file())


def local(value):
    if isinstance(value, str) and value.startswith(str(ROOT) + "/"):
        return str(Path(value).relative_to(ROOT))
    return value


class Probe:
    def __init__(self):
        if sys.platform != "darwin":
            raise RuntimeError("this native diagnostic requires macOS sample")
        parent = ROOT / "target/ci-repair_2026-11-05/serial-startup-timeout"
        parent.mkdir(parents=True, exist_ok=True)
        self.output = Path(tempfile.mkdtemp(prefix="capture-", dir=parent))
        self.records = []

    def run(self, command, *, cwd, input, capture_output, timeout):
        # This adapter deliberately handles only the original byte-oriented call.
        assert Path(cwd) == ROOT and capture_output is True and timeout == 5
        assert isinstance(input, bytes)
        started = time.monotonic()
        child = subprocess.Popen(command, cwd=cwd, stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        # subprocess.run's communication timeout also starts after Popen returns.
        cut = time.monotonic() + timeout
        number = len(self.records) + 1
        record = {"command": [local(x) for x in command], "pid": child.pid,
                  "sample": None, "timeout": False}
        try:
            try:
                stdout, stderr = child.communicate(input, timeout=2)
            except subprocess.TimeoutExpired:
                # The unreaped original Child owns this PID throughout sampling.
                # No peer/caller-supplied integer selects a process.
                if child.poll() is None:
                    path = self.output / f"child-{number}.sample.txt"
                    try:
                        sample = subprocess.run(
                            ["/usr/bin/sample", str(child.pid), "1", "1", "-file", str(path)],
                            capture_output=True, timeout=1.5,
                        )
                        record["sample"] = {"exit": sample.returncode,
                                            "path": local(str(path)),
                                            "stdout": sample.stdout.decode(errors="replace"),
                                            "stderr": sample.stderr.decode(errors="replace")}
                    except subprocess.TimeoutExpired:
                        # run kills and waits for its own sampler before raising.
                        record["sample"] = {"timeout": True, "path": local(str(path))}
                try:
                    stdout, stderr = child.communicate(timeout=max(.001, cut - time.monotonic()))
                except subprocess.TimeoutExpired as error:
                    record["timeout"] = True
                    child.kill()
                    stdout, stderr = child.communicate()
                    error.output, error.stderr = stdout, stderr
                    raise
            return subprocess.CompletedProcess(command, child.returncode, stdout, stderr)
        finally:
            if child.poll() is None:
                child.kill()
                child.communicate()
            record.update(exit=child.returncode, elapsed_s=round(time.monotonic() - started, 4))
            self.records.append(record)
            (self.output / "children.json").write_text(json.dumps(self.records, indent=2) + "\n")


class ObservedSubprocess:
    def __init__(self, probe):
        self.run = probe.run

    def __getattr__(self, name):
        return getattr(subprocess, name)


class RecordedResult(unittest.TextTestResult):
    """Persist unexpected outcomes before reporting the original verdict.

    A later KeyboardInterrupt may prevent unittest's final traceback report and
    bank.json, but it cannot discard an already returned, flushed receipt.
    Receipt failures propagate; this diagnostic must never claim a bank pass
    after losing evidence. Original exception context remains on that failure.
    """

    def __init__(self, *args, output, **kwargs):
        super().__init__(*args, **kwargs)
        self.output = output

    def record(self, kind, test, error):
        entry = {"kind": kind, "test": test.id(),
                 "traceback": "".join(traceback.format_exception(*error)) if error else None}
        with (self.output / "failures.jsonl").open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(entry) + "\n")
            stream.flush()
            os.fsync(stream.fileno())

    def addError(self, test, err):
        self.record("error", test, err)
        super().addError(test, err)

    def addFailure(self, test, err):
        self.record("failure", test, err)
        super().addFailure(test, err)

    def addSubTest(self, test, subtest, err):
        if err is not None:
            kind = "subtest_failure" if issubclass(err[0], test.failureException) else "subtest_error"
            self.record(kind, subtest, err)
        super().addSubTest(test, subtest, err)

    def addUnexpectedSuccess(self, test):
        self.record("unexpected_success", test, None)
        super().addUnexpectedSuccess(test)


def self_control(probe):
    try:
        probe.run([sys.executable, "-I", "-B", "-S", "-c", "import time; time.sleep(30)"],
                  cwd=ROOT, input=b"", capture_output=True, timeout=5)
    except subprocess.TimeoutExpired:
        pass
    else:
        raise AssertionError("controlled stall must retain the five-second refusal")
    stalled = probe.records[-1]
    assert stalled["timeout"] and stalled["exit"] == -9
    assert stalled["sample"] and stalled["sample"].get("exit") == 0
    assert (ROOT / stalled["sample"]["path"]).is_file()
    result = probe.run([sys.executable, "-B", str(ROOT / "scripts/harness_serial_broker_worker.py")],
                       cwd=ROOT, input=b"not bootstrap", capture_output=True, timeout=5)
    assert result.returncode == 2 and result.stdout == result.stderr == b""
    print("STARTUP-REFUSAL-PROBE: controlled timeout/sample/reap and original quick refusal pass")
    print("probes: 2 pass / 0 fail")
    return 0


def bank(probe):
    # Discover the original bank before observing only the selected method.
    suite = unittest.defaultTestLoader.discover(str(ROOT / "scripts/tests"), pattern="test_*.py")
    import test_harness_serial_broker_worker as subject
    original = subject.SerialBrokerWorkerControls.test_fixed_flags_args_and_wrong_null_roles_refuse

    def observed(self):
        with patch.object(subject, "subprocess", ObservedSubprocess(probe)):
            return original(self)

    with patch.object(subject.SerialBrokerWorkerControls,
                      "test_fixed_flags_args_and_wrong_null_roles_refuse", observed):
        result = unittest.TextTestRunner(
            verbosity=2, resultclass=partial(RecordedResult, output=probe.output)).run(suite)
    (probe.output / "bank.json").write_text(json.dumps({
        "tests": result.testsRun, "failures": len(result.failures), "errors": len(result.errors),
        "unexpected_successes": len(result.unexpectedSuccesses),
        "expected_failures": len(result.expectedFailures), "skipped": len(result.skipped),
        "successful": result.wasSuccessful(), "scope": "diagnostic parent observation; no qualification",
    }, indent=2) + "\n")
    return int(not result.wasSuccessful())


def main():
    if sys.argv[1:] not in (["--self-control"], ["--bank"]):
        raise SystemExit("usage: startup_refusal_probe.py --self-control | --bank")
    probe = Probe()
    print("diagnostic evidence:", probe.output.relative_to(ROOT), flush=True)
    return self_control(probe) if sys.argv[1] == "--self-control" else bank(probe)


if __name__ == "__main__":
    raise SystemExit(main())
