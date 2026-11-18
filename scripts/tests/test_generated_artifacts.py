"""Exercise complete-index enforcement with real Git staging and forced adds."""

import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest

import project_env


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "artifact_guard", ROOT / ".githooks/check_generated_artifacts.py")
guard = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(guard)


class GeneratedArtifactTests(unittest.TestCase):
    def setUp(self):
        parent = project_env.local_directory(ROOT, "target/doctrine_scratch/artifact-controls")
        self.directory = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.git("init", "-q", "--template=")
        self.write(".gitignore", "/target/\n*.log\n")
        self.write("source.py", "print('authored source')\n")
        self.git("add", ".gitignore", "source.py")

    def git(self, *args):
        return subprocess.check_output(["git", "-C", str(self.root), *args])

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def test_sources_and_ignored_untracked_outputs_pass(self):
        self.write("target/result.json", "{}\n")
        self.write("run.log", "local output\n")
        self.assertEqual(guard.check(self.root), [])

    def test_forced_additions_and_unchanged_index_outputs_refuse(self):
        self.write("target/result.json", "{}\n")
        self.write("run.log", "output\n")
        self.git("add", "-f", "target/result.json", "run.log")
        self.assertEqual(guard.check(self.root), ["run.log", "target/result.json"])
        # It is the complete index, not only this commit's changed paths.
        self.git("-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "-qm", "fixture output")
        self.write("source.py", "print('changed source')\n")
        self.git("add", "source.py")
        self.assertEqual(guard.check(self.root), ["run.log", "target/result.json"])

    def test_known_views_and_renamed_derived_markers_refuse(self):
        self.write("KNOWLEDGE_MAP.md", "# Map\n")
        self.write("renamed.md", "# Index\n\n<!-- derived by scripts/build_book_pages.py -->\n")
        self.git("add", "KNOWLEDGE_MAP.md", "renamed.md")
        self.assertEqual(guard.check(self.root), ["KNOWLEDGE_MAP.md", "renamed.md"])

    def test_working_output_cannot_hide_staged_artifact(self):
        self.write("renamed.md", "<!-- derived by scripts/build_change_views.py -->\n")
        self.git("add", "renamed.md")
        self.write("renamed.md", "Authored replacement only in working tree.\n")
        self.assertEqual(guard.check(self.root), ["renamed.md"])

    def test_unstaged_ignore_rule_changes_refuse(self):
        self.write(".gitignore", "/target/\n")
        # With no HEAD yet, Git still compares the working file to the index.
        with self.assertRaisesRegex(ValueError, "stage ignore-rule edits"):
            guard.check(self.root)


if __name__ == "__main__":
    unittest.main()
