"""Exact-input reuse refuses changed context, mismatched index and corrupt evidence."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import control_receipts as receipts
import check_script_controls as controls
import project_env


class ReceiptControls(unittest.TestCase):
    def setUp(self):
        self.actual_runner_inputs = receipts.RUNNER_INPUTS
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/control-receipts")
        temporary = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update({"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull})
        environment = patch.dict(os.environ, self.env, clear=True)
        environment.start()
        self.addCleanup(environment.stop)
        self.git("init", "-q", "--template=")
        (self.root / "subject.py").write_text("original\n")
        self.git("add", "subject.py")
        self.git("-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "-qm", "controlled base")
        self.addCleanup(patch.stopall)
        patch.object(receipts, "CACHEABLE", {"test_fixture.py": ("subject.py",)}).start()
        patch.object(receipts, "RUNNER_INPUTS", ()).start()
        self.command = [sys.executable, "-B", "-c", "print('actual control output')"]

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.root, env=self.env,
                              capture_output=True, check=True)

    def fingerprint(self, *, staged=False):
        return receipts.fingerprint(self.root, "test_fixture.py", self.command, staged=staged)

    def test_actual_native_output_roundtrips_only_for_exact_inputs(self):
        before = self.fingerprint()
        actual = subprocess.run(self.command, capture_output=True, check=True)
        receipts.save(self.root, before, self.command, actual.stdout, 0.01)
        self.assertEqual(receipts.load(self.root, before, self.command), actual.stdout)
        self.assertEqual(before, self.fingerprint(staged=True))
        self.assertIsNone(receipts.load(self.root, before, self.command + ["changed"]))
        (self.root / "subject.py").write_text("changed\n")
        self.assertNotEqual(before, self.fingerprint())
        with self.assertRaisesRegex(ValueError, "differs from the staged"):
            self.fingerprint(staged=True)

    def test_immediate_runner_changes_invalidate_cached_success(self):
        runner = "scripts/run_python_tests.py"
        self.assertIn(runner, self.actual_runner_inputs)
        for name in self.actual_runner_inputs:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("controlled runner input\n")
        self.git("add", "scripts")
        with patch.object(receipts, "RUNNER_INPUTS", self.actual_runner_inputs):
            before = self.fingerprint()
            receipts.save(self.root, before, self.command, b"actual earlier success", 0.01)
            self.assertEqual(receipts.load(self.root, before, self.command), b"actual earlier success")
            (self.root / runner).write_text("changed reporter behavior\n")
            after = self.fingerprint()
            self.assertNotEqual(before, after)
            self.assertIsNone(receipts.load(self.root, after, self.command))
            with self.assertRaisesRegex(ValueError, "differs from the staged"):
                self.fingerprint(staged=True)

    def test_restored_bytes_new_head_and_context_changes_invalidate(self):
        original = self.fingerprint()
        path = self.root / "subject.py"
        path.write_text("changed\n")
        path.write_text("original\n")
        restored = self.fingerprint()
        self.assertNotEqual(original, restored)
        with patch.dict(os.environ, {"REASONBRAID_CONTROL_CONTEXT": "different"}):
            self.assertNotEqual(restored, self.fingerprint())
        self.git("-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "--allow-empty", "-qm", "different unit")
        self.assertNotEqual(restored, self.fingerprint())

    def test_failed_corrupt_or_incomplete_receipts_never_reuse(self):
        key = self.fingerprint()
        receipts.save(self.root, key, self.command, b"output\n", 0.01)
        path = self.root / "target/control-receipts" / f"{key}.json"
        good = json.loads(path.read_text())
        missing_elapsed = {k: v for k, v in good.items() if k != "elapsed_seconds"}
        for value in ("broken", [], {}, missing_elapsed, {**good, "elapsed_seconds": -1},
                      {**good, "returncode": 7},
                      {**good, "returncode": False}, {**good, "output": "%%%"},
                      {**good, "output_sha256": "wrong"}):
            with self.subTest(value=value):
                path.write_text(json.dumps(value))
                self.assertIsNone(receipts.load(self.root, key, self.command))

    def test_actual_python_loader_prefix_and_write_mode_invalidate_receipt_identity(self):
        before = self.fingerprint()
        with patch.object(sys, 'pycache_prefix', str(self.root / 'different-cache')):
            self.assertNotEqual(before, self.fingerprint())
        with patch.object(sys, 'dont_write_bytecode', not sys.dont_write_bytecode):
            self.assertNotEqual(before, self.fingerprint())

    def test_unknown_controls_have_no_cache_and_symlink_store_refuses(self):
        self.assertIsNone(receipts.fingerprint(self.root, "test_native_or_unknown.py", [], staged=True))
        self.assertIsNone(receipts.load(self.root, None, self.command))
        (self.root / "target").mkdir()
        (self.root / "other").mkdir()
        (self.root / "target/control-receipts").symlink_to(self.root / "other", target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "symlink"):
            receipts.save(self.root, "a" * 64, self.command, b"output", 0.01)

    def test_runner_reuses_only_a_success_and_fresh_mode_runs(self):
        cached = b"Ran 1 test\nOK\n"
        with patch.object(controls.control_receipts, "fingerprint", return_value="key"), \
                patch.object(controls.control_receipts, "load", return_value=cached), \
                patch.object(controls.control_receipts, "save") as save, \
                patch.object(controls.subprocess, "run", return_value=
                             subprocess.CompletedProcess([], 0, stdout=cached)) as run:
            ok, output = controls.run_module("test_fixture.py")
            self.assertTrue(ok)
            self.assertIn("reused exact-input receipt", output)
            run.assert_not_called()
            self.assertTrue(controls.run_module("test_fixture.py", fresh=True)[0])
            self.assertEqual(run.call_count, 1)
            save.assert_called_once()

    def test_runner_refuses_input_mutation_after_a_native_success(self):
        with patch.object(controls.control_receipts, "fingerprint", side_effect=["before", "after"]), \
                patch.object(controls.control_receipts, "load", return_value=None), \
                patch.object(controls.control_receipts, "save") as save, \
                patch.object(controls.subprocess, "run", return_value=
                             subprocess.CompletedProcess([], 0, stdout=b"native success\n")):
            ok, output = controls.run_module("test_fixture.py")
            self.assertFalse(ok)
            self.assertIn("inputs changed during check", output)
            save.assert_not_called()

    def test_runner_refuses_mutation_during_receipt_lookup(self):
        with patch.object(controls.control_receipts, "fingerprint", side_effect=["before", "after"]), \
                patch.object(controls.control_receipts, "load", return_value=b"earlier success\n"), \
                patch.object(controls.subprocess, "run") as run:
            ok, output = controls.run_module("test_fixture.py")
            self.assertFalse(ok)
            self.assertIn("inputs changed during receipt lookup", output)
            run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
