"""Exercise complete-index enforcement with real Git staging and forced adds."""

import importlib.util
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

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

    def commit(self, message):
        self.git("-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "-qm", message)
        return self.git("rev-parse", "HEAD").decode().strip()

    def outgoing(self, tip, base, remote="origin", authorized=False):
        update = f"refs/heads/main {tip} refs/heads/main {base}\n"
        return guard.check_outgoing(self.root, remote, update, authorized)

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

    def test_outgoing_refuses_generated_paths_removed_before_the_tip(self):
        base = self.commit("source baseline")
        self.write("target/result.json", "{}\n")
        self.write("renamed.md", "<!-- derived by scripts/build_change_views.py -->\n")
        self.git("add", "-f", "target/result.json", "renamed.md")
        self.commit("intermediate outputs")
        self.git("rm", "-q", "target/result.json", "renamed.md")
        tip = self.commit("source-only tip")

        self.assertEqual(guard.check(self.root), [])
        self.assertEqual(self.outgoing(tip, base), (["renamed.md", "target/result.json"], False))

    def test_legacy_scope_is_exact_and_future_history_is_checked(self):
        base = self.commit("source baseline")
        self.write("target/legacy.json", "{}\n")
        self.git("add", "-f", "target/legacy.json")
        blob = self.git("rev-parse", ":target/legacy.json").decode().strip()
        self.commit("legacy generated output")
        self.git("rm", "-q", "target/legacy.json")
        legacy_tip = self.commit("remove legacy generated output")
        self.write("source.py", "print('source after the audited prefix')\n")
        self.git("add", "source.py")
        tip = self.commit("source after the audited prefix")
        encoded = json.dumps([["target/legacy.json", blob]], separators=(",", ":")).encode("ascii")
        scope = (1, hashlib.sha256(encoded).hexdigest())
        with mock.patch.multiple(guard, LEGACY_BASE=base, LEGACY_TIP=legacy_tip, LEGACY_SCOPE=scope):
            self.assertEqual(self.outgoing(tip, base), (["target/legacy.json"], False))
            self.assertEqual(self.outgoing(tip, base, remote="another", authorized=True),
                             (["target/legacy.json"], False))
            self.assertEqual(self.outgoing(tip, base, authorized=True), ([], True))
            self.assertEqual(self.outgoing(tip, legacy_tip), ([], False))
            self.git("update-ref", "refs/remotes/origin/main", legacy_tip)
            self.assertEqual(self.outgoing(tip, "0" * 40), ([], False))
            with mock.patch.object(guard, "LEGACY_SCOPE", (1, "0" * 64)):
                with self.assertRaisesRegex(ValueError, "approved scope"):
                    self.outgoing(tip, base, authorized=True)

            self.write("target/legacy.json", "{}\n")
            self.git("add", "-f", "target/legacy.json")
            reused = self.commit("reintroduce the old generated blob")
            self.assertEqual(self.outgoing(reused, base, authorized=True),
                             (["target/legacy.json"], True))
            self.assertEqual(self.outgoing(reused, tip), (["target/legacy.json"], False))

    def test_outgoing_checks_ignore_rules_of_the_pushed_revision(self):
        base = self.commit("source baseline")
        self.write("source.py", "print('updated source')\n")
        self.git("add", "source.py")
        tip = self.commit("source update")
        self.write(".gitignore", "/target/\n")
        with self.assertRaisesRegex(ValueError, "different ignore rules"):
            self.outgoing(tip, base)


if __name__ == "__main__":
    unittest.main()
