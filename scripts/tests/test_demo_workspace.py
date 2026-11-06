"""Demo path custody controls; every fixture stays inside the actual repository."""

from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import demo_workspace as workspace
import project_env


class DemoWorkspaceControls(unittest.TestCase):
    def setUp(self):
        parent = project_env.local_directory(project_env.ROOT, "target/demo-workspace-tests")
        self.temporary = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "project"
        self.root.mkdir()

    def test_safe_names_reserve_private_relative_directories_without_changing_cwd(self):
        before = Path.cwd()
        for name in ("20261106-123456", "a_b.c-1", "A"):
            relative = workspace.reserve_run(self.root, name)
            self.assertEqual(relative, f"target/demo/{name}")
            self.assertTrue((self.root / relative).is_dir())
            self.assertEqual((self.root / relative).stat().st_mode & 0o777, 0o700)
            self.assertEqual((self.root / relative).stat().st_dev, self.root.stat().st_dev)
        self.assertEqual(Path.cwd(), before)

    def test_invalid_names_refuse_before_creating_any_directory(self):
        for name in ("", ".", "..", "../escape", "a/b", "/absolute", "-option", "a\\b",
                     "with space", "a\nline", "a\x00nul", "é", None, True):
            with self.subTest(name=repr(name)), self.assertRaises(ValueError):
                workspace.reserve_run(self.root, name)
            self.assertEqual(list(self.root.iterdir()), [])

    def test_collision_never_changes_existing_evidence(self):
        relative = workspace.reserve_run(self.root, "same")
        evidence = self.root / relative / "original.txt"
        evidence.write_bytes(b"original evidence")
        with self.assertRaisesRegex(ValueError, "already exists"):
            workspace.reserve_run(self.root, "same")
        self.assertEqual(evidence.read_bytes(), b"original evidence")
        self.assertEqual(list(evidence.parent.iterdir()), [evidence])

    def test_concurrent_reservations_have_exactly_one_owner(self):
        ready = threading.Barrier(2)
        def reserve():
            ready.wait(timeout=5)
            try:
                return workspace.reserve_run(self.root, "one-owner")
            except ValueError as error:
                self.assertIn("already exists", str(error))
                return "refused"
        with ThreadPoolExecutor(max_workers=2) as workers:
            results = list(workers.map(lambda _index: reserve(), range(2)))
        self.assertCountEqual(results, ["target/demo/one-owner", "refused"])

    def test_links_in_either_parent_or_final_run_are_never_followed(self):
        destination = Path(self.temporary.name) / "owned-destination"
        destination.mkdir()
        for prefix in ("target", "target/demo", "target/demo/run"):
            with self.subTest(prefix=prefix), tempfile.TemporaryDirectory(dir=self.root) as temporary:
                root = Path(temporary)
                link = root / prefix
                link.parent.mkdir(parents=True, exist_ok=True)
                link.symlink_to(destination, target_is_directory=True)
                with self.assertRaises((OSError, ValueError)):
                    workspace.reserve_run(root, "run")
                self.assertTrue(link.is_symlink())
                self.assertEqual(list(destination.iterdir()), [])

    def test_git_markers_in_a_parent_refuse_before_creating_children(self):
        for prefix in ("target", "target/demo"):
            for marker in ("directory", "file", "bare"):
                with self.subTest(prefix=prefix, marker=marker), tempfile.TemporaryDirectory(dir=self.root) as temporary:
                    root = Path(temporary)
                    boundary = root / prefix
                    boundary.mkdir(parents=True)
                    if marker == "directory":
                        (boundary / ".git").mkdir()
                    elif marker == "file":
                        (boundary / ".git").write_text("gitdir: inert-test-marker\n")
                    else:
                        (boundary / "HEAD").write_text("inert test marker\n")
                        (boundary / "objects").mkdir()
                    before = sorted(p.relative_to(root).as_posix() for p in root.rglob("*"))
                    with self.assertRaisesRegex(ValueError, "Git metadata"):
                        workspace.reserve_run(root, "run")
                    self.assertEqual(sorted(p.relative_to(root).as_posix() for p in root.rglob("*")), before)

    def test_changed_device_refuses_before_creating_the_next_child(self):
        (self.root / "target").mkdir()
        original = os.fstat
        calls = []
        def different_device(descriptor):
            value = original(descriptor)
            calls.append(descriptor)
            return value if len(calls) == 1 else SimpleNamespace(st_dev=value.st_dev + 1)
        with mock.patch.object(workspace.os, "fstat", side_effect=different_device):
            with self.assertRaisesRegex(ValueError, "repository volume"):
                workspace.reserve_run(self.root, "run")
        self.assertEqual(list((self.root / "target").iterdir()), [])

    def test_public_helper_refuses_traversal_without_starting_the_demo(self):
        result = subprocess.run([sys.executable, "-B", "scripts/demo_workspace.py", "../escape"],
                                cwd=workspace.ROOT, capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, "")
        self.assertIn("run id must be one ASCII name", result.stderr)

    def test_public_demo_refuses_traversal_before_creating_run_data(self):
        # A private copy exercises the real shell entrypoint. If its guard is
        # removed, any traversal stays inside this project-owned fixture; the
        # missing build/library inputs stop it before servers or nodes can run.
        scripts = self.root / "scripts"
        scripts.mkdir()
        for name in ("demo_two_host.sh", "demo_workspace.py", "backup_receipt.py", "project_env.py"):
            (scripts / name).write_bytes((workspace.ROOT / "scripts" / name).read_bytes())
        shims = Path(self.temporary.name) / "tools"
        shims.mkdir()
        for name in ("jq", "psql"):
            command = shims / name
            command.write_text("#!/bin/sh\nexit 99\n")
            command.chmod(0o700)
        env = {**os.environ, "PATH": str(shims) + os.pathsep + os.environ.get("PATH", os.defpath)}
        result = subprocess.run(["bash", str(scripts / "demo_two_host.sh"), "--run-id", "../escape",
                                 "--database-url", "postgres://postgres@127.0.0.1:1/owned"],
                                cwd=self.root, env=env, capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("run id must be one ASCII name", result.stderr)
        self.assertFalse((self.root / "target").exists())


if __name__ == "__main__":
    unittest.main()
