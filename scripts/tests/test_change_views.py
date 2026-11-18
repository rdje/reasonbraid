"""Change views preserve leaf evidence, pending prose and current book truth."""

from contextlib import redirect_stderr, redirect_stdout
import io
import os
from pathlib import Path
import sys
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import build_change_views as views
import build_book_pages as book_pages
import project_env


def record(leaf="FLOW.1", *, documentation="current", form="heading"):
    opening = f"### {leaf} — Deliver behavior\n- Status: `done`.\n"
    if form == "list":
        opening = f"- ID: `{leaf}`\n  Status: `done`\n"
    return opening + f"""
- Change record: 2026-10-27 | PROJECT-FLOW-0001 | Deliver behavior
- Behavior: The actual new behavior, with `scripts/build_change_views.py` evidence.
- Limits: Synthetic documentation controls, no product qualification.
- Documentation: {documentation}
- [x] **ROOT CAUSE** — the original command returned rc=1.
- [x] **ADDRESSED** — python3 control returned rc=0.
- [x] **NO REGRESSION** — focused control returned rc=0.
"""


class ChangeViewsTests(unittest.TestCase):
    def test_cold_book_views_equal_regeneration_with_existing_outputs(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/book-views")
        with tempfile.TemporaryDirectory(dir=parent) as directory:
            book = Path(directory)
            (book / "SUMMARY.md").write_text(
                "# Summary\n\n- [Contents](contents.md)\n- [Index](book-index.md)\n"
                "- [Glossary](glossary.md)\n")
            (book / "glossary.md").write_text("# Glossary\n\n### Term\n\nA definition.\n")
            with patch.object(book_pages, "BOOK", book):
                cold = book_pages.derive()
                for name, text in cold.items():
                    (book / name).write_text(text)
                self.assertEqual(book_pages.derive(), cold)
                self.assertIn("every term", cold["contents.md"].lower())

    def test_both_leaf_forms_and_attached_evidence_render_once(self):
        for form in ("heading", "list"):
            with self.subTest(form=form):
                text = record(form=form)
                # Attach the same record/evidence to its actual owning leaf.
                prefix, body = text.split("\n- Change record:", 1)
                attached = prefix + "\n## Change record — FLOW.1\n\n- Change record:" + body
                found = views.collect({"docs/tasks/FLOW.md": attached})
                self.assertEqual(len(found), 1)
                rendered = views.render(found)
                self.assertEqual(rendered.count("**NO REGRESSION**"), 1)
                self.assertIn("focused control returned rc=0", rendered)
                self.assertIn("no product qualification", rendered)

    def test_malformed_duplicate_and_missing_fields_refuse(self):
        for text in (
            record().replace("2026-10-27", "2026-99-27"),
            record() + "- Limits: another limit\n",
            record().replace("- Limits:", "- Missing:"),
            record().replace("[x]", "[ ]"),
        ):
            with self.subTest(text=text), self.assertRaises(ValueError):
                views.collect({"docs/tasks/FLOW.md": text})
        with self.assertRaisesRegex(ValueError, "duplicate change unit"):
            views.collect({"a": record(), "b": record("OTHER.1")})

    def test_pending_prose_needs_a_real_live_owner(self):
        pending = record(documentation="pending FLOW.2")
        for status in (None, "done", "deferred", "blocked"):
            text = pending + (f"\n### FLOW.2 — Prose\n- Status: `{status}`.\n" if status else "")
            with self.subTest(status=status), self.assertRaises(ValueError):
                views.collect({"flow": text})
        found = views.collect({"flow": pending + "\n### FLOW.2 — Prose\n- Status: `pending`.\n"})
        self.assertEqual(len(found), 1)

    def test_recent_view_keeps_older_pending_documentation_visible(self):
        original = views.collect({"flow": record()})[0]
        records = [views.Record("2026-10-27", f"UNIT-{n:04}", "A change", "FLOW.1",
                               "flow", original.fields, original.checks) for n in range(25)]
        debt = views.Record("2026-10-26", "OLD-DEBT", "Pending prose", "FLOW.2",
                            "flow", {**original.fields, "Documentation": "pending FLOW.3"},
                            original.checks)
        output = views.render(records + [debt])
        self.assertIn("OLD-DEBT", output)
        self.assertNotIn("UNIT-0024", output)
        self.assertEqual(output.count("OLD-DEBT"), 1)

    def test_prose_batch_is_bounded(self):
        records = {}
        for n in range(views.MAX_PENDING + 1):
            text = record(f"FLOW.{n + 1}", documentation="pending DOCS.1")
            records[str(n)] = text.replace("PROJECT-FLOW-0001", f"PROJECT-FLOW-{n:04}")
        records["docs"] = "### DOCS.1 — Prose\n- Status: `pending`.\n"
        with self.assertRaisesRegex(ValueError, "finish the documentation batch"):
            views.collect(records)

    def test_actual_write_drift_and_complete_gate(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/change-views")
        with tempfile.TemporaryDirectory(dir=parent) as directory:
            root = Path(directory)
            (root / "docs/tasks").mkdir(parents=True)
            (root / "docs/book/src").mkdir(parents=True)
            tree = root / "docs/tasks/FLOW.md"
            tree.write_text(record())
            with patch.object(views, "ROOT", root), redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
                self.assertEqual(views.main([]), 0)
                self.assertEqual(views.main(["--check"]), 0)
                self.assertEqual(views.main(["--complete"]), 0)
                (root / views.OUTPUT).write_text("stale\n")
                self.assertEqual(views.main(["--check"]), 1)
                tree.write_text(record(documentation="pending FLOW.2") +
                                "\n### FLOW.2 — Prose\n- Status: `pending`.\n")
                self.assertEqual(views.main([]), 0)
                self.assertEqual(views.main(["--check"]), 0)
                self.assertEqual(views.main(["--complete"]), 1)

    def test_staged_guard_requires_own_record_and_untracked_view(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/change-views")
        with tempfile.TemporaryDirectory(dir=parent) as directory:
            root = Path(directory)
            env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
            env.update({"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull})
            environment = patch.dict(os.environ, env, clear=True)
            environment.start()
            self.addCleanup(environment.stop)
            def git(*args):
                subprocess.run(["git", *args], cwd=root, env=env, check=True,
                               capture_output=True)
            git("init", "-q", "--template=")
            git("-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                "commit", "--allow-empty", "-qm", "base")
            (root / "docs/tasks").mkdir(parents=True)
            (root / "docs/book/src").mkdir(parents=True)
            tree = root / "docs/tasks/FLOW.md"
            tree.write_text("### FLOW.1 — No record\n- Status: `done`.\n")
            git("add", "docs/tasks/FLOW.md")
            with self.assertRaisesRegex(ValueError, "needs its own change record"):
                views.check_staged(root, [])
            tree.write_text(record())
            found = views.collect({"docs/tasks/FLOW.md": tree.read_text()})
            expected = views.render(found)
            (root / views.OUTPUT).write_text("stale\n")
            git("add", "docs/tasks/FLOW.md", str(views.OUTPUT))
            with self.assertRaisesRegex(ValueError, "must be untracked"):
                views.check_staged(root, found)
            git("rm", "--cached", str(views.OUTPUT))
            (root / views.OUTPUT).write_text(expected)
            views.check_staged(root, found)
            tree.write_text(tree.read_text() + "\nUnstaged change.\n")
            with self.assertRaisesRegex(ValueError, "differs from staged"):
                views.check_staged(root, found)


if __name__ == "__main__":
    unittest.main()
