"""Exercise check_no_background_jobs.sh with explicit observation failures.

The providers below are synthetic census inputs, not native process evidence.
The real-process self-test and known-holder controls qualify the native path.
"""

from pathlib import Path
import importlib.util
import json
import os
import shutil
import signal
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECKER = ROOT / "scripts/check_no_background_jobs.sh"
SPEC = importlib.util.spec_from_file_location("project_env", ROOT / "scripts/project_env.py")
project_env = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(project_env)

PROVIDER = '''#!/usr/bin/env python3
from pathlib import Path
import json
import sys
import time

root = Path(__file__).resolve().parent.parent
deadline = time.monotonic() + 2
while not (root / "checker.pid").exists():
    if time.monotonic() >= deadline:
        raise SystemExit("fixture never published its checker identity")
    time.sleep(0.01)
pid = int((root / "checker.pid").read_text())
case = json.loads((root / "case.json").read_text())
tool = Path(sys.argv[0]).name
mode = case[tool]
if mode == "fail":
    raise SystemExit(64 if tool == "ps" else 65)
if tool == "ps":
    if "ppid=" in sys.argv:
        print(1)
    elif mode == "malformed":
        print("unusable process row")
    elif mode == "missing_self":
        print("999999 00:01 harmless-work")
    elif mode != "empty":
        print(f"{pid} 00:01 bash scripts/check_no_background_jobs.sh")
        if case["blocked"]:
            print("999999 00:01 harmless-work")
elif mode != "empty":
    print(f"p{pid}\\nfcwd\\nn{root}")
    if mode != "cwd_only":
        fd = 8 if mode == "wrong_fd" else 9
        print(f"f{fd}\\nn{root / 'scripts/check_no_background_jobs.sh'}")
    if case["blocked"]:
        print(f"p999999\\nf4\\nn{root / 'held'}")
'''


class HandoffVisibilityTests(unittest.TestCase):
    def setUp(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/handoff-visibility")
        self.assertEqual(parent.stat().st_dev, ROOT.stat().st_dev)
        self.temporary = tempfile.TemporaryDirectory(prefix="case-' ", dir=parent)
        self.addCleanup(self.temporary.cleanup)
        self.repo = Path(self.temporary.name)
        (self.repo / "scripts").mkdir()
        (self.repo / "bin").mkdir()
        self.checker = self.repo / "scripts/check_no_background_jobs.sh"
        shutil.copyfile(CHECKER, self.checker)
        for name in ("ps", "lsof"):
            tool = self.repo / "bin" / name
            tool.write_text(PROVIDER)
            tool.chmod(0o700)
        self.env = os.environ.copy()
        self.env["PATH"] = str(self.repo / "bin") + os.pathsep + self.env["PATH"]
        self.env["PYTHONDONTWRITEBYTECODE"] = "1"

    def check(self, *, ps="ok", lsof="ok", blocked=False, args=(), expected=3):
        (self.repo / "case.json").write_text(json.dumps({
            "ps": ps, "lsof": lsof, "blocked": blocked,
        }))
        identity = self.repo / "checker.pid"
        identity.unlink(missing_ok=True)
        child = subprocess.Popen(
            ["bash", str(self.checker), *args], cwd=self.repo, env=self.env,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            start_new_session=True,
        )
        identity.write_text(str(child.pid))
        try:
            stdout, stderr = child.communicate(timeout=20)
            self.assertEqual(child.returncode, expected, stdout + stderr)
            if expected == 3:
                self.assertIn("handoff: UNVERIFIED", stderr)
                self.assertNotIn("handoff: OK", stdout + stderr)
            return stdout + stderr
        finally:
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGKILL)
                child.communicate(timeout=5)
            try:
                os.killpg(child.pid, 0)
            except ProcessLookupError:
                pass
            else:
                os.killpg(child.pid, signal.SIGKILL)
                self.fail("the checker left a process in its owned test session")

    def test_a_verified_empty_census_succeeds(self):
        self.assertIn("handoff: OK", self.check(expected=0))

    def test_a_repository_file_holder_still_blocks(self):
        output = self.check(blocked=True, expected=1)
        self.assertIn("999999", output)
        self.assertIn("STILL RUNNING", output)

    def test_process_command_failure_is_unverified(self):
        self.check(ps="fail")

    def test_handle_command_failure_is_unverified(self):
        self.check(lsof="fail")

    def test_successful_empty_process_output_is_unverified(self):
        self.check(ps="empty")

    def test_successful_empty_handle_output_is_unverified(self):
        self.check(lsof="empty")

    def test_malformed_process_output_is_unverified(self):
        self.check(ps="malformed")

    def test_process_output_without_the_checker_is_unverified(self):
        self.check(ps="missing_self")

    def test_an_inherited_cwd_is_not_the_known_file_descriptor(self):
        self.check(lsof="cwd_only")

    def test_a_different_file_descriptor_does_not_qualify_visibility(self):
        self.check(lsof="wrong_fd")

    def test_help_and_usage_do_not_require_process_access(self):
        help_output = ""
        for args, expected in ((("--help",), 0), (("-h",), 0), (("--unknown",), 2)):
            with self.subTest(args=args):
                output = self.check(ps="fail", lsof="fail", args=args, expected=expected)
                if expected == 0:
                    help_output += output
        self.assertIn("Usage:", help_output)
        self.assertIn("3 = UNVERIFIED", help_output)

    def test_a_denied_self_test_reaps_its_probes(self):
        self.check(ps="fail", args=("--self-test",))
        scratch = self.repo / "target/handoff-self-test"
        self.assertEqual(list(scratch.glob("run-*")), [])


if __name__ == "__main__":
    unittest.main()
