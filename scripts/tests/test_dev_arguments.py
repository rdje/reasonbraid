"""Subjects: dev.sh."""

import os
from pathlib import Path
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[2]
LAUNCHER = ROOT / "scripts" / "dev.sh"


class DevArgumentTests(unittest.TestCase):
    def run_launcher(self, *args):
        return subprocess.run(
            ["bash", str(LAUNCHER), *args],
            cwd=ROOT,
            env={**os.environ, "PG_BIN": str(LAUNCHER), "PG_PREFIX": str(LAUNCHER)},
            capture_output=True,
            text=True,
            timeout=5,
        )

    def test_help_before_startup(self):
        for flag in ("--help", "-h"):
            with self.subTest(flag=flag):
                result = self.run_launcher(flag)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("--port N", result.stdout)
                self.assertIn("--pg-port N", result.stdout)
                self.assertIn("--retain-data", result.stdout)
                self.assertEqual(result.stderr, "")

    def test_both_port_flags_require_a_value(self):
        for flag in ("--port", "--pg-port"):
            for following in ((), ("--prebuilt",), ("-h",)):
                with self.subTest(flag=flag, following=following):
                    result = self.run_launcher(flag, *following)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn(f"{flag} requires a port number", result.stderr)

    def test_port_validation_still_checks_range_and_distinctness(self):
        for args in (("--port", "65536"), ("--pg-port", "0"), ("--pg-port", "4310")):
            with self.subTest(args=args):
                result = self.run_launcher(*args)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("two different port numbers from 1 to 65535", result.stderr)

    def test_retention_still_requires_prebuilt_without_check(self):
        for other_flags in ((), ("--prebuilt", "--check")):
            with self.subTest(other_flags=other_flags):
                result = self.run_launcher("--retain-data", *other_flags)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("make start", result.stderr)
