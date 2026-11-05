"""Controls for immediate diagnostic receipts, using original unittest verdicts."""

from contextlib import redirect_stderr
import json
from pathlib import Path
import sys
import tempfile
import traceback
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from startup_refusal_probe import ROOT, bank


def control_probe():
    # Result persistence needs no native sampler. Keep these controls portable
    # and separate from Probe's explicitly macOS-only child observation.
    parent = ROOT / "target/ci-repair_2026-11-05/serial-startup-timeout"
    parent.mkdir(parents=True, exist_ok=True)
    return SimpleNamespace(output=Path(tempfile.mkdtemp(dir=parent, prefix="result-control-")))


def run_control_bank(probe, suite):
    print("controlled bank evidence:", probe.output.relative_to(ROOT), file=sys.stderr)
    # Original bank discovery normally adds this directory before its import.
    with patch.object(sys, "path", [str(ROOT / "scripts/tests"), *sys.path]):
        with patch.object(unittest.defaultTestLoader, "discover", return_value=suite):
            with (probe.output / "control-runner.log").open("w") as stream:
                with redirect_stderr(stream):
                    return bank(probe)


def receipts(probe):
    return [json.loads(line) for line in
            (probe.output / "failures.jsonl").read_text().splitlines()]


class ImmediateFailureControls(unittest.TestCase):
    def test_original_verdicts_and_only_unexpected_outcomes_are_recorded(self):
        class Cases(unittest.TestCase):
            def test_error(self):
                raise RuntimeError("controlled error marker")

            def test_failure(self):
                self.fail("controlled failure marker")

            def test_subtests(self):
                for mode in ("failure", "error", "pass"):
                    with self.subTest(mode=mode):
                        if mode == "failure":
                            self.fail("controlled subtest failure marker")
                        if mode == "error":
                            raise ValueError("controlled subtest error marker")

            @unittest.expectedFailure
            def test_expected_failure(self):
                self.fail("expected failure stays expected")

            @unittest.expectedFailure
            def test_unexpected_success(self):
                pass

            @unittest.skip("controlled skip")
            def test_skip(self):
                self.fail("skipped test ran")

            def test_pass(self):
                pass

        probe = control_probe()
        self.assertEqual(run_control_bank(probe, unittest.defaultTestLoader.loadTestsFromTestCase(Cases)), 1)
        result = json.loads((probe.output / "bank.json").read_text())
        self.assertEqual((result["tests"], result["failures"], result["errors"]), (7, 2, 2))
        self.assertFalse(result["successful"])
        rows = receipts(probe)
        self.assertCountEqual([row["kind"] for row in rows],
                              ["error", "failure", "subtest_error", "subtest_failure", "unexpected_success"])
        markers = {"controlled error marker": ("error", ".test_error"),
                   "controlled failure marker": ("failure", ".test_failure"),
                   "controlled subtest failure marker": ("subtest_failure", ".test_subtests (mode='failure')"),
                   "controlled subtest error marker": ("subtest_error", ".test_subtests (mode='error')")}
        for row in rows:
            if row["kind"] == "unexpected_success":
                self.assertIsNone(row["traceback"])
                self.assertTrue(row["test"].endswith(".test_unexpected_success"))
            else:
                matches = [value for marker, value in markers.items() if marker in row["traceback"]]
                self.assertEqual(len(matches), 1)
                kind, suffix = matches[0]
                self.assertEqual(row["kind"], kind)
                self.assertTrue(row["test"].endswith(suffix))
                self.assertIn("Traceback", row["traceback"])
        self.assertEqual(result["unexpected_successes"], 1)
        self.assertEqual((result["expected_failures"], result["skipped"]), (1, 1))

    def test_prior_failure_is_persisted_before_a_later_test_interrupts(self):
        probe, observed = control_probe(), []

        class Cases(unittest.TestCase):
            def test_1_error(self):
                raise RuntimeError("before actual interrupt marker")

            def test_2_interrupt(self):
                path = probe.output / "failures.jsonl"
                observed.append(path.read_text() if path.is_file() else None)
                raise KeyboardInterrupt("controlled later interruption")

        with self.assertRaisesRegex(KeyboardInterrupt, "controlled later interruption"):
            run_control_bank(probe, unittest.defaultTestLoader.loadTestsFromTestCase(Cases))
        self.assertIsNotNone(observed[0], "failure was not persisted before the next test")
        self.assertIn("before actual interrupt marker", observed[0])
        self.assertEqual(len(receipts(probe)), 1)
        self.assertFalse((probe.output / "bank.json").exists(), "interrupted bank must have no final result")

    def test_receipt_write_failure_propagates_with_original_error(self):
        probe = control_probe()
        (probe.output / "failures.jsonl").mkdir()

        class Cases(unittest.TestCase):
            def test_failure(self):
                self.fail("original failure before receipt write error")

        with self.assertRaises(OSError) as caught:
            run_control_bank(probe, unittest.defaultTestLoader.loadTestsFromTestCase(Cases))
        self.assertIn("original failure before receipt write error",
                      "".join(traceback.format_exception(caught.exception)))
        self.assertFalse((probe.output / "bank.json").exists())


if __name__ == "__main__":
    unittest.main()
