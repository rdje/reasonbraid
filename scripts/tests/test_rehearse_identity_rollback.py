"""Controls for rollback evidence and the private synthetic rehearsal fixture."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_identity_pair as pair
import rehearse_identity_rollback as identity
import rehearse_rollback as rollback


class IdentityRollbackControls(unittest.TestCase):
    def test_an_always_successful_reader_cannot_fake_recovery_or_refusal(self):
        # Real synthetic signatures/bytes remain the independent witness when
        # both process-result observations lie about having succeeded.
        executable = Path(__file__).resolve()
        report = None
        try:
            with patch.object(identity, "offline", return_value=0), patch.object(
                    identity, "reader", return_value={"attempted_handshake": True}):
                report = identity.qualify(executable, executable)
            checks = {f"{check['state']}:{check.get('mode', 'refusal')}": check
                      for check in report["checks"]}
            self.assertTrue(checks["no-intent:offline-then-previous"]["held"])
            self.assertTrue(checks["no-intent:new-reader-restart"]["held"])
            self.assertLess(report["passed"], report["total"])
            for name, check in checks.items():
                if not name.startswith("no-intent:"):
                    self.assertFalse(check["held"], name)
            self.assertFalse(checks["certificate-published:offline-then-previous"]["pair_verifies"])
        finally:
            if report:
                shutil.rmtree(pair.ROOT / report["evidence"])

    def test_direct_fixture_is_private_and_coherent_under_umask_zero(self):
        parent = pair.ROOT / "target" / "identity-rollback-controls"
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as workspace:
            directory = Path(workspace) / "node"
            # Change only the child's umask; other tests may run concurrently.
            code = (
                "import os, sys; from pathlib import Path; "
                "sys.path.insert(0, 'scripts'); "
                "from rehearse_rollback import prepare_node_identity; "
                "os.umask(0); prepare_node_identity(Path(sys.argv[1]))"
            )
            subprocess.run([sys.executable, "-B", "-c", code, str(directory)],
                           cwd=pair.ROOT, capture_output=True, check=True, timeout=60)
            self.assertEqual(directory.stat().st_mode & 0o777, 0o700)
            for name in ("key.pem", "cert.pem", "key.der", "cert.der"):
                self.assertEqual((directory / name).stat().st_mode & 0o777, 0o600, name)
            self.assertTrue(pair.pair_verifies(directory))

    def test_both_served_node_versions_are_probed_without_the_retired_secret(self):
        parent = pair.ROOT / "target" / "identity-rollback-controls"
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as workspace:
            root = Path(workspace)
            args = SimpleNamespace(new=Path("new-node"), old=Path("previous-node"))
            done = subprocess.CompletedProcess([], 1,
                "", "rb-node: reconcile failed: connection refused")
            with patch.object(rollback, "prepare_node_identity", side_effect=lambda work:
                    work.mkdir(parents=True)), patch.object(rollback.subprocess, "run",
                    return_value=done) as run, patch("socket.socket") as socket:
                socket.return_value.__enter__.return_value.getsockname.return_value = ("127.0.0.1", 12345)
                code, report = rollback.node_path(args, root)
            self.assertEqual(code, 0)
            self.assertEqual(len(run.call_args_list), 2)
            for call, binary in zip(run.call_args_list, ("new-node", "previous-node")):
                argv = call.args[0]
                self.assertEqual(argv[0], binary)
                self.assertNotIn("--node-secret", argv)
                self.assertIn("--fake-script", argv)
                self.assertEqual(call.kwargs["timeout"], 60)
            self.assertEqual(report["old"]["stage"], "past the journal")

    def test_identity_refusal_is_not_evidence_of_journal_migration(self):
        self.assertEqual(rollback.node_stage(
            "Error: rb-node: could not load the workload certificate: unsafe permissions"), "identity")
        self.assertEqual(rollback.node_stage("Error: key parser failed"), "unknown")
        self.assertEqual(rollback.node_stage("Error: Journal(Migration(VersionMissing(5)))"), "journal")
        self.assertEqual(rollback.node_stage(
            'Error: Channel(Http(reqwest::Error { url: "/v1/nodes/handshake", kind: TimedOut }))'),
            "past the journal")
        self.assertEqual(rollback.node_stage(
            'Error: Channel(Http(reqwest::Error { url: "/v1/nodes/enroll", kind: TimedOut }))'), "unknown")
        self.assertIn("identity before opening the journal", rollback.node_verdict("identity", "past the journal"))
        self.assertIn("no journal rollback verdict", rollback.node_verdict("unknown", "past the journal"))
        self.assertIn("no journal rollback verdict", rollback.node_verdict("past the journal", "arguments"))
        self.assertIn("opened the journal", rollback.node_verdict("past the journal", "past the journal"))


if __name__ == "__main__":
    unittest.main()
