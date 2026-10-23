"""Exercise the public plan/status gate against a project-local alternate index.

No nested Git repository is created and the real index/working documents are
never edited. RB_PLAN_CHECKER selects a preserved source for counterfactual runs.
"""

from pathlib import Path
import os
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECKER = Path(os.environ.get("RB_PLAN_CHECKER", ROOT / "scripts/check_plan_states_targets.py"))


class PlanStatusTests(unittest.TestCase):
    def setUp(self):
        parent = ROOT / "target/doctrine_scratch/plan-status"
        parent.mkdir(parents=True, exist_ok=True)
        self.assertEqual(parent.stat().st_dev, ROOT.stat().st_dev)
        self.temporary = tempfile.TemporaryDirectory(prefix="index-' ", dir=parent)
        self.addCleanup(self.temporary.cleanup)
        self.env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
        self.real_index = Path(self.git("rev-parse", "--path-format=absolute", "--git-path", "index").strip())
        self.original_index = self.real_index.read_bytes()
        self.addCleanup(lambda: self.assertEqual(self.real_index.read_bytes(), self.original_index))
        self.env["GIT_INDEX_FILE"] = str(Path(self.temporary.name) / "index")
        self.git("read-tree", "HEAD")
        self.registry = self.git("show", "HEAD:docs/TASK_TREE.md")
        # Independent fixture census: do not import the detector's row reader.
        self.roots = re.findall(r"^\| \[`([^`]+)`\]\(tasks/[^)]+\) \|", self.registry, re.M)
        self.assertTrue(self.roots)
        self.status = "# Status\n## Current status\nA stable tree pointer: docs/tasks/RB-SEED.md\n## 2026-10-23\n"
        self.stage("ROADMAP.md", "Roadmap v0.4.1 is the execution baseline.\n")
        self.stage("KICKOFF.md", "See §20.3 and §12.9.\n")
        self.stage("LIVE_STATUS.md", self.status)

    def git(self, *args, data=None):
        result = subprocess.run(["git", *args], cwd=ROOT, env=self.env, input=data,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def stage(self, path, text):
        blob = self.git("hash-object", "-w", "--stdin", data=text).strip()
        self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}")

    def check(self, expected, *args):
        result = subprocess.run(["python3", "-B", str(CHECKER), *args], cwd=ROOT,
                                env=self.env, capture_output=True, text=True, timeout=30)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, expected, output)
        self.assertIn("PLAN-STATES-TARGETS" if not args else "self-test OK", output)
        return output

    def test_all_registered_roots_are_refused_on_each_surface(self):
        for name in ("ROADMAP.md", "KICKOFF.md", "LIVE_STATUS.md"):
            for tree in self.roots:
                with self.subTest(name=name, tree=tree):
                    line = f"Current work resumes at {tree}.1"
                    text = self.status.replace("## 2026-10-23", line+"\n## 2026-10-23") if name == "LIVE_STATUS.md" else line
                    self.stage(name, text)
                    self.assertIn(name+":", self.check(1))
            self.stage(name, self.status if name == "LIVE_STATUS.md" else "Roadmap v0.4.1\n")

    def test_existing_refused_examples_still_refuse(self):
        for line in (
            "Tenant guard primitives are qualified under `SIGNOFF-REPAIR.3.3.4.2`;",
            "grant error classification is qualified under `.3.3.4.3.1` with 56 controls",
            "The scheduled pre-push checkpoint .11.4.3.1 now has a census",
            "resumes after `PHASE-8.5.3`", "owned by PARTICIPATION.4",
            "(.7.2.6) closed", "revocation, fencing, budget and recovery repairs are `.3`–`.4`.",
        ):
            with self.subTest(line=line):
                self.stage("ROADMAP.md", line)
                self.check(1)

    def test_versions_sections_paths_and_root_names_remain_legal(self):
        text = "\n".join((
            "Roadmap v0.4.1 is the execution baseline.", "see §20.3 and §12.9",
            "Document version: 0.4.1", "docs/tasks/SIGNOFF-REPAIR.md owns the corrective programme",
            "the G6/G7 Internet gates", "a 1.5 s wait", "the `.gitignore` and a `0.5` ratio",
            "docs/tasks/RB-SEED.md holds the original census",
            "PEER-COLLAB and NOT-PEER-COLLAB.1 are different names",
        ))
        self.stage("ROADMAP.md", text)
        self.stage("LIVE_STATUS.md", self.status.replace("## 2026-10-23", text+"\n## 2026-10-23"))
        self.check(0)

    def test_leaf_history_is_legal_only_below_the_status_section(self):
        history = "\n".join(f"Historical {tree}.1" for tree in self.roots)
        self.stage("LIVE_STATUS.md", self.status+history)
        self.check(0)
        self.stage("LIVE_STATUS.md", self.status.replace("## 2026-10-23", "Historical RB-SEED.2\n## 2026-10-23"))
        self.assertIn("LIVE_STATUS.md:4:", self.check(1))

    def test_a_missing_status_heading_refuses(self):
        self.stage("LIVE_STATUS.md", self.status.replace("## Current status", "## Renamed"))
        self.assertIn("no `## Current status` heading", self.check(1))

    def test_a_new_root_is_derived_from_the_staged_registry(self):
        line = "Current work resumes at FUTURE-PROBE.1"
        self.assertNotIn("FUTURE-PROBE", (ROOT / "docs/TASK_TREE.md").read_text())
        self.stage("ROADMAP.md", line)
        self.check(0)
        registry = self.registry.replace("## Active Task Trees", "## Active Task Trees\n| [`FUTURE-PROBE`](tasks/FUTURE-PROBE.md) | `active` | next | repo-local |")
        self.stage("docs/TASK_TREE.md", registry)
        self.assertIn("FUTURE-PROBE.1", self.check(1))

    def test_unusable_registry_refuses_instead_of_checking_no_roots(self):
        row = "| [`T`](tasks/T.md) | `active` | next | repo-local |\n"
        for registry in ("", "## Active Task Trees\n", "## Other\n"+row,
                         "## Active Task Trees\n"+row+row,
                         "## Active Task Trees\n"+row.replace("tasks/T.md", "tasks/U.md")):
            with self.subTest(registry=registry):
                self.stage("docs/TASK_TREE.md", registry)
                self.assertIn("docs/TASK_TREE.md", self.check(1))
        self.git("update-index", "--force-remove", "docs/TASK_TREE.md")
        self.assertTrue((ROOT / "docs/TASK_TREE.md").is_file())
        self.assertIn("not available in the staged index", self.check(1))

    def test_staged_documents_win_over_the_unmodified_working_documents(self):
        path = ROOT / "ROADMAP.md"
        before = path.read_bytes()
        self.stage("ROADMAP.md", "Current work resumes at PEER-COLLAB.4.3.2.2.2.3.30")
        self.check(1)
        self.assertEqual(path.read_bytes(), before)

    def test_the_public_self_test(self):
        self.check(0, "--self-test")


if __name__ == "__main__":
    unittest.main()
