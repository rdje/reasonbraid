"""Independent byte census and refusal controls; no guest or provider starts."""

import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import assess_harness_guest as census
from project_env import local_directory


class GuestAssessmentControls(unittest.TestCase):
    def test_known_binary_bytes_and_sparse_attempt_have_independent_totals(self):
        parent = local_directory(census.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=parent) as name:
            root = Path(name)
            data = b"synthetic public binary\x00\xff"
            (root / "asset").write_bytes(data)
            row = census.asset_row(root, "asset", (len(data), hashlib.sha256(data).hexdigest()))
            self.assertEqual(row["logical_bytes"], len(data))
            attempt = root / "attempt"
            attempt.mkdir()
            with (attempt / "disk").open("wb") as file:
                file.truncate(1024 * 1024)
            (attempt / "record").write_bytes(b"abc")
            os.mkfifo(attempt / "pipe", mode=0o600)
            rows = census.attempt_rows(root, "attempt")
            self.assertEqual(census.totals(rows)["logical_bytes"], 1024 * 1024 + 3)
            self.assertEqual(census.totals(rows)["allocated_bytes"],
                             sum(path.stat().st_blocks * 512 for path in attempt.iterdir()))
            (attempt / "redirect").symlink_to(root / "asset")
            with self.assertRaises(ValueError):
                census.attempt_rows(root, "attempt")

    def test_symlink_traversal_wrong_digest_and_unqualified_receipt_refuse(self):
        parent = local_directory(census.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=parent) as name:
            root = Path(name)
            (root / "asset").write_bytes(b"known")
            (root / "alias").symlink_to(root, target_is_directory=True)
            for relative in ("../asset", str(root / "asset"), "alias/asset"):
                with self.assertRaises(ValueError):
                    census.safe_path(root, relative)
            for expected in ((4, hashlib.sha256(b"known").hexdigest()), (5, "0" * 64)):
                with self.assertRaises(ValueError):
                    census.asset_row(root, "asset", expected)
            with self.assertRaises(ValueError):
                census.attempt_rows(root, ".")
            receipt = root / "receipt.json"
            receipt.write_text(json.dumps({"run": {"exit": 0}}))
            with mock.patch.object(census, "ROOT", root):
                with self.assertRaisesRegex(ValueError, "unqualified"):
                    census.assess("receipt.json")


if __name__ == "__main__":
    unittest.main()
