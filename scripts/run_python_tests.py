#!/usr/bin/env python3
"""Run unittest with immediate unexpected-outcome tracebacks.

Accept the standard unittest CLI, including discovery and dotted test names.
The normal final summary and verdict remain unittest's. Immediate diagnostics
also survive a later test's interruption, before that summary can be printed.
"""

import io
import os
from pathlib import Path
import stat
import sys
import unittest


class ImmediateResult(unittest.TextTestResult):
    """Publish stock-formatted failures before advancing to another test.

    Flush pipes for CI and fsync regular checkpoint logs. A failed write/sync
    propagates with the original exception context, never a successful verdict.
    In-memory streams support portable controls without claiming disk durability.
    """

    def _persist(self, kind, test, detail=None):
        self.stream.writeln(f"\nIMMEDIATE {kind}: {self.getDescription(test)}")
        if detail is not None:
            self.stream.writeln(detail)
        self.stream.flush()
        try:
            descriptor = self.stream.fileno()
        except (AttributeError, io.UnsupportedOperation):
            return
        if stat.S_ISREG(os.fstat(descriptor).st_mode):
            os.fsync(descriptor)

    def addError(self, test, err):
        super().addError(test, err)
        self._persist("error", test, self.errors[-1][1])

    def addFailure(self, test, err):
        super().addFailure(test, err)
        self._persist("failure", test, self.failures[-1][1])

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        if err is not None:
            failed = issubclass(err[0], test.failureException)
            collection = self.failures if failed else self.errors
            self._persist("subtest failure" if failed else "subtest error", subtest,
                          collection[-1][1])

    def addUnexpectedSuccess(self, test):
        super().addUnexpectedSuccess(test)
        self._persist("unexpected success", test)


class ImmediateRunner(unittest.TextTestRunner):
    resultclass = ImmediateResult


def main(argv=None):
    # Match python -m unittest's import of names relative to the working tree.
    sys.path.insert(0, str(Path.cwd()))
    program = unittest.main(module=None, argv=[sys.argv[0], *(sys.argv[1:] if argv is None else argv)],
                            testRunner=ImmediateRunner, exit=False)
    return int(not program.result.wasSuccessful())


if __name__ == "__main__":
    raise SystemExit(main())
