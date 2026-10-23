"""Exercise check_book_links.sh through a virtual worktree of this same repository."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECKER = ROOT / "scripts/check_book_links.sh"


class BookLinkTests(unittest.TestCase):
    def setUp(self):
        parent = ROOT / "target/book-link-controls"
        parent.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix="source-", dir=parent))
        self.source = self.root / "docs/book/src"
        self.source.mkdir(parents=True)
        self.env = {key: value for key, value in os.environ.items()
                    if not key.startswith("GIT_")}
        git_dir = subprocess.run(
            ["git", "rev-parse", "--absolute-git-dir"], cwd=ROOT,
            env=self.env, capture_output=True, text=True, check=True,
        ).stdout.strip()
        self.index = Path(git_dir) / "index"
        self.index_before = self.index.read_bytes()
        # rev-parse reads the existing project metadata; no fixture Git repository
        # or alternate index is created, and the checker never mutates the index.
        self.env.update(GIT_DIR=git_dir, GIT_WORK_TREE=str(self.root))
        (self.root / "owner.json").write_text(json.dumps({
            "owner": "DEV-TOOLING.2.3.2.2.2.2",
            "root": str(self.root.relative_to(ROOT)),
            "git_metadata": "same project repository, read-only",
        }, indent=2) + "\n")
        self.success = False

    def tearDown(self):
        try:
            if self.index.read_bytes() != self.index_before:
                self.success = False
                self.fail("the real project index changed during a read-only control")
        finally:
            if self.success:
                shutil.rmtree(self.root)
            else:
                print(f"book-link control retained: {self.root.relative_to(ROOT)}",
                      file=sys.stderr)

    def write(self, relative, text):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def check(self, expected):
        result = subprocess.run(
            ["bash", str(CHECKER)], cwd=self.root, env=self.env,
            capture_output=True, text=True, timeout=15,
        )
        (self.root / "stdout.log").write_text(result.stdout)
        (self.root / "stderr.log").write_text(result.stderr)
        (self.root / "result.json").write_text(json.dumps({
            "repository_relative_command": ["bash", "scripts/check_book_links.sh"],
            "virtual_worktree": str(self.root.relative_to(ROOT)),
            "returncode": result.returncode,
        }, indent=2) + "\n")
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        return result

    def test_accepts_existing_book_page(self):
        self.write("docs/book/src/page.md", "[chapter](chapter.md#section)\n")
        self.write("docs/book/src/chapter.md", "# Chapter\n\n## Section\n")
        self.check(0)
        self.success = True

    def test_refuses_existing_repository_record_outside_book(self):
        self.write("docs/book/src/page.md", "[record](../../../docs/decisions/note.md)\n")
        self.write("docs/decisions/note.md", "# Repository record\n")
        result = self.check(1)
        self.assertIn("outside the book source", result.stderr)
        self.success = True

    def test_refuses_existing_parent_target_outside_source(self):
        self.write("docs/book/src/page.md", "[shared](../shared.md)\n")
        self.write("docs/book/shared.md", "# Not included in the book source\n")
        result = self.check(1)
        self.assertIn("outside the book source", result.stderr)
        self.success = True

    def test_refuses_symlink_to_existing_file_outside_book(self):
        self.write("docs/book/src/page.md", "[linked](linked.md)\n")
        self.write("outside.md", "# Outside the book\n")
        (self.source / "linked.md").symlink_to(self.root / "outside.md")
        result = self.check(1)
        self.assertIn("outside the book source", result.stderr)
        self.success = True

    def test_accepts_normalized_path_inside_book(self):
        self.write("docs/book/src/sub/page.md", "[chapter](../chapter.md)\n")
        self.write("docs/book/src/chapter.md", "# Chapter\n")
        self.check(0)
        self.success = True

    def test_refuses_missing_book_target(self):
        self.write("docs/book/src/page.md", "[missing](missing.md)\n")
        result = self.check(1)
        self.assertIn("missing.md", result.stderr)
        self.success = True

    def test_ignores_external_urls_and_local_anchor(self):
        self.write("docs/book/src/page.md", "\n".join([
            "# Page", "[web](https://example.invalid/page)",
            "[mail](mailto:reader@example.invalid)", "[local](#page)",
            "Repository record: `docs/decisions/note.md`.",
        ]))
        self.check(0)
        self.success = True


if __name__ == "__main__":
    unittest.main()
