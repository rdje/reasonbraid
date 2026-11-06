"""Normal-run diagnostic durability; subjects: run_python_tests.py."""

import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import traceback
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import run_python_tests as runner


def suite(cases):
    return unittest.defaultTestLoader.loadTestsFromTestCase(cases)


class ImmediateOutcomeControls(unittest.TestCase):
    def test_completed_error_is_flushed_before_later_interrupt(self):
        transcript, observed = io.StringIO(), []

        class Cases(unittest.TestCase):
            def test_1_error(self):
                raise RuntimeError("original-before-interrupt")

            def test_2_interrupt(self):
                observed.append(transcript.getvalue())
                raise KeyboardInterrupt("later-test-interrupt")

        with self.assertRaisesRegex(KeyboardInterrupt, "later-test-interrupt"):
            runner.ImmediateRunner(stream=transcript, verbosity=2).run(suite(Cases))
        self.assertIn("RuntimeError: original-before-interrupt", observed[0])
        self.assertIn("test_1_error", observed[0])

    def test_stock_verdicts_and_all_unexpected_outcomes(self):
        class Cases(unittest.TestCase):
            def test_error(self):
                raise ValueError("unexpected-error-marker")

            def test_failure(self):
                self.fail("unexpected-failure-marker")

            def test_subtests(self):
                for kind in ("error", "failure", "pass"):
                    with self.subTest(kind=kind):
                        if kind == "error":
                            raise RuntimeError("unexpected-subtest-error")
                        if kind == "failure":
                            self.fail("unexpected-subtest-failure")

            @unittest.expectedFailure
            def test_expected_failure(self):
                self.fail("expected failure")

            @unittest.expectedFailure
            def test_unexpected_success(self):
                pass

            @unittest.skip("expected skip")
            def test_skip(self):
                self.fail("unreachable")

            def test_pass(self):
                pass

        stock = unittest.TextTestRunner(stream=io.StringIO()).run(suite(Cases))
        stream = io.StringIO()
        result = runner.ImmediateRunner(stream=stream).run(suite(Cases))
        for field in ("testsRun", "errors", "failures", "skipped", "expectedFailures",
                      "unexpectedSuccesses"):
            left, right = getattr(stock, field), getattr(result, field)
            self.assertEqual(left if isinstance(left, int) else len(left),
                             right if isinstance(right, int) else len(right), field)
        self.assertFalse(result.wasSuccessful())
        # Stock printErrors starts with its separator after the suite finishes.
        # Inspect only what was emitted before that deferred report.
        immediate = stream.getvalue().split("\n" + "=" * 70, 1)[0]
        for marker in ("unexpected-error-marker", "unexpected-failure-marker",
                       "unexpected-subtest-error", "unexpected-subtest-failure"):
            self.assertIn(marker, immediate)
        self.assertEqual(immediate.count("IMMEDIATE "), 5)
        self.assertIn("IMMEDIATE unexpected success", immediate)

    def test_regular_log_is_synced_before_next_test(self):
        parent = ROOT / "target/python-runner-tests"
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            path = Path(temporary) / "output.log"
            synced = []
            real_sync = os.fsync

            def sync(fd):
                synced.append(path.read_text())
                real_sync(fd)

            class Cases(unittest.TestCase):
                def test_1_error(self):
                    error = RuntimeError("synced-error")
                    error.add_note("retained-note")
                    raise error

                def test_2_check(self):
                    self.assertEqual(len(synced), 1)
                    self.assertIn("RuntimeError: synced-error", synced[0])
                    self.assertIn("retained-note", synced[0])

            with path.open("w") as stream, mock.patch.object(runner.os, "fsync", side_effect=sync):
                result = runner.ImmediateRunner(stream=stream).run(suite(Cases))
            self.assertEqual((result.testsRun, len(result.errors), len(result.failures)), (2, 1, 0))

    def test_persistence_failure_keeps_original_context_and_cannot_pass(self):
        class Cases(unittest.TestCase):
            def test_error(self):
                raise RuntimeError("original-before-write-failure")

        stream = io.StringIO()
        with mock.patch.object(stream, "flush", side_effect=OSError("controlled log failure")):
            with self.assertRaisesRegex(OSError, "controlled log failure") as caught:
                runner.ImmediateRunner(stream=stream, verbosity=0).run(suite(Cases))
        self.assertIn("original-before-write-failure",
                      "".join(traceback.format_exception(caught.exception)))

    def test_actual_cli_discovery_success_failure_and_interrupted_log(self):
        parent = ROOT / "target/python-runner-tests"
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            directory = Path(temporary)
            source = directory / "test_controlled.py"
            source.write_text("import unittest\nclass Cases(unittest.TestCase):\n"
                              " def test_ok(self): pass\n")
            command = [sys.executable, "-B", str(ROOT / "scripts/run_python_tests.py"),
                       "discover", "-s", str(directory), "-p", "test_controlled.py", "-v"]
            green = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=10)
            self.assertEqual(green.returncode, 0, green.stderr)
            self.assertIn(b"Ran 1 test", green.stderr)
            source.write_text("import unittest\nclass Cases(unittest.TestCase):\n"
                              " def test_1_error(self): raise RuntimeError('cli-original-error')\n")
            red = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=10)
            self.assertEqual(red.returncode, 1, red.stderr)
            self.assertIn(b"RuntimeError: cli-original-error", red.stderr)
            source.write_text(source.read_text() + " def test_2_interrupt(self): raise KeyboardInterrupt()\n")
            interrupted = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=10)
            self.assertNotEqual(interrupted.returncode, 0)
            self.assertIn(b"RuntimeError: cli-original-error", interrupted.stderr)
            self.assertIn(b"KeyboardInterrupt", interrupted.stderr)


if __name__ == "__main__":
    unittest.main()
