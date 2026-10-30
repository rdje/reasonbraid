"""Controls for the owned PG library selection/zero-test refusal wrapper."""

import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import run_mailbox_transaction_control as control


class MailboxTransactionControlTests(unittest.TestCase):
    def valid_output(self):
        return [f"test {control.CASE} ... fixture output\n", control.WITNESS + " finished\n",
                "ok\n", "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 304 filtered out;\n"]

    def test_exact_case_requires_body_witness_and_one_pass(self):
        output = self.valid_output()
        self.assertTrue(control.qualified(0, iter(output)))
        for missing in (0, 1, 3):
            with self.subTest(missing=missing):
                self.assertFalse(control.qualified(0, (line for i, line in enumerate(output) if i != missing)))
        self.assertFalse(control.qualified(101, iter(output)))
        self.assertFalse(control.qualified(0, ["test result: ok. 0 passed; 0 failed; 0 ignored;\n"]))
        self.assertFalse(control.qualified(0, [f"test {control.CASE} ... SKIP: DATABASE_URL unset\n",
                                             "test result: ok. 1 passed; 0 failed; 0 ignored;\n"]))
        wrong = self.valid_output()
        wrong[0] = "test another_case ... ok\n"
        self.assertFalse(control.qualified(0, wrong))
        ignored = self.valid_output()
        ignored[3] = "test result: ok. 0 passed; 0 failed; 1 ignored;\n"
        self.assertFalse(control.qualified(0, ignored))

    def test_command_keeps_the_library_filter_exact_and_serial(self):
        self.assertEqual(control.cargo_command(), [
            "cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib", "--",
            "--nocapture", "--test-threads=1", "--exact", control.CASE, "--color", "never",
        ])

    def test_reservation_control_has_its_own_exact_case_and_witness(self):
        case, witness = control.CONTROLS["reservation"]
        output = [f"test {case} ... fixture output\n", witness + " finished\n",
                  "ok\n", "test result: ok. 1 passed; 0 failed; 0 ignored;\n"]
        self.assertTrue(control.qualified(0, output, "reservation"))
        self.assertFalse(control.qualified(0, self.valid_output(), "reservation"))
        self.assertFalse(control.qualified(0, output, "send"))
        self.assertFalse(control.qualified(0, output[:1] + output[2:], "reservation"))
        command = control.cargo_command("reservation")
        self.assertIn("--lib", command)
        self.assertIn("--test-threads=1", command)
        self.assertEqual(command[command.index("--exact") + 1], case)

    def test_admission_requires_its_exact_case_witness_and_one_pass(self):
        case, witness = control.CONTROLS["admission"]
        output = [f"test {case} ... fixture output\n", witness + " finished\n",
                  "test result: ok. 1 passed; 0 failed; 0 ignored;\n"]
        self.assertTrue(control.qualified(0, output, "admission"))
        for missing in range(3):
            self.assertFalse(control.qualified(0, [line for i, line in enumerate(output) if i != missing], "admission"))
        self.assertFalse(control.qualified(101, output, "admission"))
        for other in ("send", "reservation"):
            self.assertFalse(control.qualified(0, output, other))
        command = control.cargo_command("admission")
        self.assertEqual(command[command.index("--exact") + 1], case)
        self.assertIn("--test-threads=1", command)
        with patch.dict(os.environ, {}, clear=True), patch.object(control.subprocess, "run") as run:
            self.assertEqual(control.main(["--control", "admission", "--"]), 2)
        run.assert_not_called()

    def test_private_release_has_its_own_case_witness_and_no_metadata_cross_qualification(self):
        case, witness = control.CONTROLS["private_release"]
        output = [f"test {case} ... fixture output\n", witness + " finished\n",
                  "test result: ok. 1 passed; 0 failed; 0 ignored;\n"]
        self.assertTrue(control.qualified(0, output, "private_release"))
        for missing in range(3):
            self.assertFalse(control.qualified(0, [line for i, line in enumerate(output) if i != missing], "private_release"))
        self.assertFalse(control.qualified(101, output, "private_release"))
        self.assertFalse(control.qualified(0, self.valid_output(), "private_release"))
        for other in ("send", "reservation", "admission"):
            self.assertFalse(control.qualified(0, output, other))
        command = control.cargo_command("private_release")
        self.assertEqual(command[command.index("--exact") + 1], case)
        self.assertIn("--test-threads=1", command)
        with patch.dict(os.environ, {}, clear=True), patch.object(control.subprocess, "run") as run:
            self.assertEqual(control.main(["--control", "private_release", "--"]), 2)
        run.assert_not_called()

    def test_selected_control_accepts_the_parent_terminal_separator(self):
        with patch.dict(os.environ, {}, clear=True), patch.object(control.subprocess, "run") as run:
            self.assertEqual(control.main(["--control", "reservation", "--"]), 2)
        run.assert_not_called()

    def test_unknown_controls_refuse_before_any_child(self):
        with patch.object(control.subprocess, "run") as run, self.assertRaises(SystemExit) as refused:
            control.main(["--control", "unregistered"])
        self.assertEqual(refused.exception.code, 2)
        run.assert_not_called()

    def test_qualification_exit_preserves_native_failures_and_signals(self):
        self.assertEqual(control.qualification_exit(0, True), 0)
        self.assertEqual(control.qualification_exit(0, False), 1)
        self.assertEqual(control.qualification_exit(101, True), 101)
        self.assertEqual(control.qualification_exit(-15, True), 143)

    def test_no_ambient_database_is_used_without_owned_runner_fields(self):
        with patch.dict(os.environ, {"DATABASE_URL": "postgres://foreign/important"}, clear=True), patch.object(control.subprocess, "run") as run:
            self.assertEqual(control.main([]), 2)
        run.assert_not_called()

    def test_parent_command_separator_reaches_owned_environment_preflight(self):
        with patch.dict(os.environ, {}, clear=True), patch.object(control.subprocess, "run") as run:
            self.assertEqual(control.main(["--"]), 2)
        run.assert_not_called()

    def test_native_zero_without_execution_is_retained_as_distinct_qualification_failure(self):
        parent = control.local_directory(control.ROOT, "target/mailbox-transaction-wrapper-controls")
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            root = Path(temporary)

            def cargo(*args, **kwargs):
                kwargs["stdout"].write("test result: ok. 0 passed; 0 failed; 0 ignored;\n")
                return control.subprocess.CompletedProcess(args[0], 0)

            ambient = {name: "fixture" for name in ("DATABASE_URL", "RB_TEST_CLUSTER", "RB_TEST_OWNER", "RB_TEST_DATABASE")}
            with patch.object(control, "ROOT", root), patch.dict(os.environ, ambient, clear=True), patch.object(control, "toolchain_directory"), patch.object(control, "project_environment", return_value={}), patch.object(control.subprocess, "run", side_effect=cargo):
                self.assertEqual(control.main([]), 1)
            receipts = list((root / "target/mailbox-transaction-controls").glob("run-*/result.json"))
            self.assertEqual(len(receipts), 1)
            result = json.loads(receipts[0].read_text())
            self.assertEqual((result["native_exit"], result["qualified"], result["result_exit"]), (0, False, 1))
