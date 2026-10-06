"""Public rotation/check controls for scripts/rotate_changelog.py.

History inputs are mocked; all actual writes use isolated files on the project
volume. The permanent snapshot comes from the real maintained LIVE_STATUS,
including its prose and complete table, rather than a tidier invented section.
"""

from contextlib import redirect_stderr, redirect_stdout
from dataclasses import replace
from io import StringIO
from pathlib import Path
import hashlib
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import rotate_changelog as rotation


class PermanentStatusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        live = (ROOT / "LIVE_STATUS.md").read_text()
        start = live.index("## Current status\n")
        end = live.index("\n## ", start + 1) + 1
        cls.snapshot = live[start:end]
        cls.rows = [line for line in cls.snapshot.splitlines() if line.startswith("|")]
        cls.records = ("## 2026-10-06 — recent\n\n" + "a" * 1500 + "\n\n"
                       + "## 2026-10-05 — earlier\n\n" + "b" * 1500 + "\n\n")
        notice_source = {
            "commit": "c" * 40, "blob": "b" * 40,
            "bytes": len(live.encode()), "lines": live.count("\n"),
            "entries": len(rotation.headings(live)),
            "sha256": hashlib.sha256(live.encode()).hexdigest(), "text": live,
        }
        cls.footer = rotation.render_footer(rotation.LIVE_STATUS, notice_source,
                                            36, 1, 2, "PREVIOUS-OWNER") + "\n"
        cls.valid = "# LIVE_STATUS\n\n" + cls.snapshot + cls.records + cls.footer

    def setUp(self):
        scratch = ROOT / "target" / "doctrine_scratch"
        scratch.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix="permanent-status-", dir=scratch)
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.ledger = replace(rotation.LIVE_STATUS, threshold=len(self.valid.encode()) - 500)
        self.path = self.root / self.ledger.path
        self.predecessor = {
            "commit": "c" * 40, "blob": "b" * 40,
            "bytes": len(self.valid.encode()), "lines": self.valid.count("\n"),
            "entries": 2, "sha256": hashlib.sha256(self.valid.encode()).hexdigest(),
            "text": self.valid,
        }
        for context in (
            patch.object(rotation, "ROOT", self.root),
            patch.object(rotation, "LIVE_STATUS", self.ledger),
            patch.dict(rotation.LEDGERS, {"live-status": self.ledger}),
            patch.object(rotation, "entry_size_p90", return_value=(100, 50, 60)),
            patch.object(rotation, "head_identity", return_value=self.predecessor),
        ):
            context.start()
            self.addCleanup(context.stop)

    def invoke(self, arguments):
        out, err = StringIO(), StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            result = rotation.main(arguments)
        return result, out.getvalue(), err.getvalue()

    def assert_refused_without_write(self, text):
        self.path.write_text(text)
        before = self.path.read_bytes()
        for arm in ("--plan", "--check", "--apply"):
            with self.subTest(arm=arm):
                self.path.write_bytes(before)
                args = ["--ledger", "live-status", arm]
                if arm == "--apply":
                    args.append("PEER-COLLAB.4.3.2.2.2.3.21.1")
                result, _, error = self.invoke(args)
                self.assertEqual(result, 1)
                self.assertIn("LEDGER-STATUS: REFUSED:", error)
                self.assertEqual(self.path.read_bytes(), before)
        self.path.write_bytes(before)
        with redirect_stderr(StringIO()):
            self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
        self.assertEqual(self.path.read_bytes(), before)
        with self.assertRaises(ValueError):
            rotation.plan(self.ledger, text, 100)

    def test_snapshot_embedded_between_records_refuses_all_arms(self):
        first, second = self.records.split("## 2026-10-05", 1)
        self.assert_refused_without_write("# L\n\n" + first + self.snapshot
                                          + "## 2026-10-05" + second + self.footer)

    def test_missing_snapshot_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.records + self.footer)

    def test_missing_live_status_file_refuses_check(self):
        result, _, error = self.invoke(["--ledger", "live-status", "--check"])
        self.assertEqual(result, 1)
        self.assertIn("LIVE_STATUS.md is missing", error)
        self.assertFalse(self.path.exists())

    def test_duplicate_snapshot_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.snapshot + self.snapshot
                                          + self.records + self.footer)

    def test_snapshot_after_notice_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.records + self.footer + self.snapshot)

    def test_missing_table_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n## Current status\n\nprose only\n\n"
                                          + self.records + self.footer)

    def test_duplicate_table_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.snapshot
                                          + "\n".join(self.rows) + "\n\n"
                                          + self.records + self.footer)

    def test_table_without_area_rows_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n## Current status\n\n"
                                          + "\n".join(self.rows[:2]) + "\n\n"
                                          + self.records + self.footer)

    def test_valid_rotation_preserves_complete_section_and_reconstructs(self):
        self.path.write_text(self.valid)
        result, planned, error = self.invoke(["--ledger", "live-status", "--plan"])
        self.assertEqual((result, error), (0, ""))
        self.assertIn("would retire 1 record(s)", planned)
        self.assertEqual(self.path.read_text(), self.valid)
        cut = self.valid.index("## 2026-10-05")
        foot = self.valid.index(rotation.FOOTER_START)
        result, output, error = self.invoke(["--ledger", "live-status", "--apply", "OWNER"])
        self.assertEqual((result, error), (0, ""))
        post = self.path.read_text()
        self.assertIn("**thirty-seventh rotation** (`OWNER`", post)
        self.assertIn("1 record(s) retired, 1 kept", output)
        self.assertEqual(post[:post.index("## 2026-10-06")],
                         self.valid[:self.valid.index("## 2026-10-06")])
        self.assertEqual([line for line in post.splitlines() if line.startswith("|")], self.rows)
        rebuilt = post[:post.index(rotation.FOOTER_START)] + self.valid[cut:foot] + self.valid[foot:]
        self.assertEqual(rebuilt.encode(), self.valid.encode())
        self.assertEqual(self.invoke(["--ledger", "live-status", "--check"])[0], 0)

    def test_candidate_snapshot_mutation_refuses_before_write(self):
        self.path.write_text(self.valid)
        before = self.path.read_bytes()
        # The truncated section still has a valid table: only exact whole-section
        # preservation can detect loss of its final area row.
        bad_cut = self.valid.index(self.rows[-1])
        with patch.object(rotation, "plan", return_value=(bad_cut, ["## 2026-10-05 — earlier"], 0)):
            with redirect_stdout(StringIO()), redirect_stderr(StringIO()) as error:
                self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
        self.assertIn("rotation changed the permanent Current status section", error.getvalue())
        self.assertEqual(self.path.read_bytes(), before)

    def test_other_ledgers_keep_existing_plan_behavior(self):
        text = "# L\n\n" + self.records + self.snapshot + self.footer
        for original in (rotation.CHANGELOG, rotation.DEV_NOTES):
            with self.subTest(ledger=original.path):
                ledger = replace(original, threshold=len(text.encode()) - 500)
                cut, retired, _ = rotation.plan(ledger, text, 100)
                self.assertEqual(text[cut:cut + len("## 2026-10-05")], "## 2026-10-05")
                self.assertEqual(retired, ["## 2026-10-05 — earlier"])
                self.assertEqual(rotation.permanent_section(ledger, text), "")

    def test_zero_and_one_record_public_rotation_refuses_without_write(self):
        first = self.records[:self.records.index("## 2026-10-05")]
        for count, records in ((0, ""), (1, first)):
            text = "# L\n\n" + self.snapshot + records + self.footer
            self.path.write_text(text)
            before = self.path.read_bytes()
            for arm in ("--plan", "--apply"):
                with self.subTest(records=count, arm=arm):
                    self.path.write_bytes(before)
                    args = ["--ledger", "live-status", arm]
                    if arm == "--apply":
                        args.append("OWNER")
                    result, _, error = self.invoke(args)
                    self.assertEqual(result, 1)
                    self.assertIn("LEDGER-ROTATION: REFUSED:", error)
                    self.assertIn("at least two dated records", error)
                    self.assertEqual(self.path.read_bytes(), before)
            error = StringIO()
            with redirect_stderr(error):
                self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
            self.assertIn("LEDGER-ROTATION: REFUSED:", error.getvalue())
            self.assertEqual(self.path.read_bytes(), before)

    def test_small_page_check_passes_and_all_ledgers_refuse_unsafe_cut(self):
        first = self.records[:self.records.index("## 2026-10-05")]
        for records in ("", first):
            text = "# L\n\n" + self.snapshot + records + self.footer
            self.path.write_text(text)
            self.assertEqual(self.invoke(["--ledger", "live-status", "--check"])[0], 0)
            for ledger in rotation.LEDGERS.values():
                with self.subTest(records=bool(records), ledger=ledger.path):
                    with self.assertRaisesRegex(ValueError, "at least two dated records"):
                        rotation.plan(ledger, text, 100)


if __name__ == "__main__":
    unittest.main()
