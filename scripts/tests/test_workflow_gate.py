"""Exercise the actual gate driver's modes and conservative self-test schedule."""

import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import project_env


class WorkflowGateControls(unittest.TestCase):
    def setUp(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/workflow-gate")
        temporary = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.env = {k: v for k, v in os.environ.items()
                    if not k.startswith("GIT_") and k != "RB_SELF_TEST_GATE"}
        self.env.update({"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull})
        self.run_command(["git", "init", "-q", "--template="])

    def run_command(self, args, expected=0):
        result = subprocess.run(args, cwd=self.root, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        return result

    def write(self, path, text):
        output = self.root / path
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(text)
        output.chmod(0o700)

    def test_actual_driver_full_fast_failure_and_invalid_mode(self):
        source = (ROOT / "scripts/check_doctrines.sh").read_text()
        self.write("scripts/check_doctrines.sh", source)
        self.write("scripts/build_book_pages.py", "from pathlib import Path\n"
                   "with Path('calls').open('a') as stream:\n"
                   "    stream.write('views|prepared\\n')\n")
        registry = source.split("DOCTRINES=(\n", 1)[1].split("\n)", 1)[0]
        paths = re.findall(r'^  "[^|\n]+\|[^|\n]+\|([^"\n]+)"', registry, re.M)
        paths.append("scripts/check_doctrines.project.sh")
        self.assertGreater(len(paths), 20)
        for path in paths:
            self.write(path, "#!/usr/bin/env bash\nprintf '%s|%s\\n' " +
                       shlex.quote(path) + " \"$*\" >> calls\nexit 0\n")
        for args, self_args, project_args in (([], "", "--full"), (["--full"], "", "--full"),
                                               (["--fast"], "--affected", "--fast")):
            with self.subTest(args=args):
                (self.root / "calls").unlink(missing_ok=True)
                result = self.run_command(["bash", "scripts/check_doctrines.sh", *args])
                calls = (self.root / "calls").read_text().splitlines()
                self.assertEqual(len(calls), len(paths) + 1)
                self.assertEqual(calls[0], "views|prepared")
                self.assertIn(f"scripts/check_self_tests.sh|{self_args}", calls)
                self.assertIn(f"scripts/check_doctrines.project.sh|{project_args}", calls)
                self.assertIn("elapsed", result.stdout)
        self.write("scripts/check_docpaths.sh", "#!/usr/bin/env bash\necho first-native-failure\nexit 7\n")
        failed = self.run_command(["bash", "scripts/check_doctrines.sh", "--fast"], 1)
        self.assertIn("first-native-failure", failed.stdout)
        before = (self.root / "calls").read_bytes()
        self.run_command(["bash", "scripts/check_doctrines.sh", "--unknown"], 2)
        self.assertEqual((self.root / "calls").read_bytes(), before)
        self.write("scripts/build_book_pages.py", "import sys\nsys.exit(9)\n")
        self.run_command(["bash", "scripts/check_doctrines.sh", "--fast"], 9)
        self.assertEqual((self.root / "calls").read_bytes(), before,
                         "failed view preparation must stop before checks")
        (self.root / "scripts/build_book_pages.py").unlink()
        bookless = self.run_command(["bash", "scripts/check_doctrines.sh", "--fast"], 1)
        self.assertIn("first-native-failure", bookless.stdout,
                      "a generic spine without a book still runs its gates")

    def test_actual_self_test_runner_defers_unchanged_and_falls_back_for_scripts(self):
        self.write("scripts/check_self_tests.sh", (ROOT / "scripts/check_self_tests.sh").read_text())
        self.write("scripts/check_example.sh", "#!/usr/bin/env bash\n# --self-test\necho ran >> controls\n")
        self.write("src/example.rs", "// original\n")
        self.run_command(["git", "add", "."])
        self.run_command(["git", "-c", "user.name=fixture", "-c",
                          "user.email=fixture@example.invalid", "commit", "-qm", "base"])
        self.write("src/example.rs", "// changed product\n")
        self.run_command(["git", "add", "src/example.rs"])
        deferred = self.run_command(["bash", "scripts/check_self_tests.sh", "--affected"])
        self.assertIn("deferred", deferred.stdout)
        self.assertFalse((self.root / "controls").exists())
        self.write("scripts/harness_feature.py", "# known product module\n")
        self.run_command(["git", "add", "scripts/harness_feature.py"])
        harness = self.run_command(["bash", "scripts/check_self_tests.sh", "--affected"])
        self.assertIn("deferred", harness.stdout)
        self.assertFalse((self.root / "controls").exists())
        self.write("scripts/harness_feature.py", "# --self-test\nfrom pathlib import Path\nPath('product_controls').write_text('ran')\n")
        self.run_command(["git", "add", "scripts/harness_feature.py"])
        self.run_command(["bash", "scripts/check_self_tests.sh", "--affected"])
        self.assertEqual((self.root / "product_controls").read_text(), "ran")
        (self.root / "product_controls").unlink()
        (self.root / "controls").unlink()
        self.write("scripts/harness_feature.py", "# known product module\n")
        self.write("scripts/check_example.sh", "#!/usr/bin/env bash\n# --self-test\n# import harness_feature\necho ran >> controls\n")
        self.run_command(["git", "add", "scripts/check_example.sh", "scripts/harness_feature.py"])
        self.run_command(["git", "-c", "user.name=fixture", "-c",
                          "user.email=fixture@example.invalid", "commit", "-qm", "instrument dependency"])
        self.write("scripts/harness_feature.py", "# changed known product module\n")
        self.run_command(["git", "add", "scripts/harness_feature.py"])
        self.run_command(["bash", "scripts/check_self_tests.sh", "--affected"])
        self.assertEqual((self.root / "controls").read_text(), "ran\n")
        self.write("scripts/shared_helper.py", "# unknown dependency\n")
        self.run_command(["git", "add", "scripts/shared_helper.py"])
        full = self.run_command(["bash", "scripts/check_self_tests.sh", "--affected"])
        self.assertIn("conservative full", full.stdout)
        self.assertEqual((self.root / "controls").read_text(), "ran\nran\n")
        self.run_command(["bash", "scripts/check_self_tests.sh"])
        self.assertEqual((self.root / "controls").read_text(), "ran\nran\nran\n")

    def test_actual_secret_slot_keeps_staged_scan_and_defers_only_history(self):
        source = (ROOT / "scripts/check_doctrines.project.sh").read_text()
        slots = re.findall(r"^if command -v gitleaks\b[^\n]*\n.*?^fi$", source, re.M | re.S)
        self.assertEqual(len(slots), 1, "one complete top-level gitleaks gate is required")
        slot = slots[0]
        self.write("bin/gitleaks", "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> scans\nexit \"${SCAN_STATUS:-0}\"\n")
        self.env["PATH"] = str(self.root / "bin") + os.pathsep + self.env["PATH"]
        for mode, count in (("fast", 1), ("full", 2)):
            with self.subTest(mode=mode):
                (self.root / "scans").unlink(missing_ok=True)
                self.run_command(["bash", "-c", 'mode="$1"\n' + slot, "slot", mode])
                calls = (self.root / "scans").read_text().splitlines()
                self.assertEqual(len(calls), count)
                self.assertIn("--staged", calls[0])
                if mode == "full":
                    self.assertNotIn("--staged", calls[1])
        self.env["SCAN_STATUS"] = "7"
        failed = self.run_command(["bash", "-c", 'mode="$1"\n' + slot, "slot", "fast"], 1)
        self.assertIn("STAGED changes", failed.stderr)


if __name__ == "__main__":
    unittest.main()
