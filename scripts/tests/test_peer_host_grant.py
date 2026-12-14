"""Verify the actual local peer launch against an isolated coordinator queue."""

from dataclasses import replace
import json
from pathlib import Path
import secrets
import select
import socket
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "deploy"))
import coordinate_host as coordinator
from coordinate_host_mailbox import reconcile_managed_grant
from mailbox_worktree import git_at_worktree
import run_peer_host_grant as broker


ENTRYPOINT = [sys.executable, "-B", str(ROOT / "deploy/run_peer_host_grant.py")]


@unittest.skipUnless(sys.platform == "darwin", "requires the native macOS host coordinator")
class PeerHostGrantTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        temporary = tempfile.TemporaryDirectory(dir=target, prefix="pgw.")
        cls.addClassCleanup(temporary.cleanup)
        cls.workspace = Path(temporary.name) / "peer"
        cls.workspace.mkdir()
        initialized = git_at_worktree(cls.workspace, "init", "--quiet")
        if initialized.returncode:
            raise RuntimeError(initialized.stderr.decode(errors="replace"))

    def setUp(self):
        temporary = tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="pgl.")
        self.addCleanup(temporary.cleanup)
        self.storage = Path(temporary.name)
        self.relative = str(self.storage.relative_to(ROOT))
        self.socket = self.storage / "launch.sock"
        self.secret = secrets.token_hex(32) + "\n"
        self.role = f"rol_{uuid4()}"
        self.request = str(uuid4())
        self.log = self.workspace / "target" / f"peer-{uuid4().hex}.log"
        self.log.parent.mkdir(exist_ok=True)
        self.addCleanup(self.log.unlink, missing_ok=True)

    def admit(self, duration=30):
        now = int(time.time())
        terms = SimpleNamespace(role=self.role, duration_seconds=duration, peak_bytes=64 * 1024**2,
                                earliest=0, pausable=False, shared=True, request_id=self.request)
        with coordinator.queue_database(
            self.relative, change=True, create=True, enable_launch_cleanup=True,
        ) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0],
                             coordinator.LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION)
            coordinator.submit(db, terms, now)
            decision = coordinator.grant(db, 86, now, coordinator.native_memory, time.time,
                                         managed_execution=True)
            self.assertEqual(decision["decision"], "granted", decision)
            self.grant = decision["request"]["grant_id"]
            self.pressure(db, coordinator.native_memory)

    def pressure(self, db, read):
        now = int(time.time())
        report = coordinator.describe_pressure(db, 86, now, coordinator.sample_host_memory(read, now, time.time))
        coordinator.record_pressure(db, report, now, coordinator.native_boot_session, time.monotonic_ns, time.time)

    def broker_command(self, managed=False):
        command = [*ENTRYPOINT, "serve-managed" if managed else "serve", "--state-dir", self.relative,
                   self.grant, self.role]
        if not managed:
            command.append(self.socket.relative_to(ROOT).as_posix())
        return command

    def start_broker(self, managed=False):
        host = subprocess.Popen(
            self.broker_command(managed),
            cwd=ROOT, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        self.addCleanup(self.stop_broker, host)
        host.stdin.write(self.secret)
        host.stdin.close()
        host.stdin = None
        self.assertTrue(select.select([host.stdout], [], [], 5)[0], "no broker readiness")
        ready = host.stdout.readline()
        if not ready:
            self.fail(host.communicate(timeout=3)[1])
        self.assertEqual(json.loads(ready)["grant_id"], self.grant)
        return host

    @staticmethod
    def stop_broker(host):
        if host.poll() is None:
            host.kill()
        host.communicate(timeout=5)

    def run_peer(self, command, secret=None, *, read_only=False):
        cli = [*ENTRYPOINT, "run", self.grant, str(self.socket), "--", *command]
        if read_only:
            profile = (f"(version 1)(allow default)(deny file-write* (subpath {json.dumps(str(ROOT))}))"
                       f"(allow file-write* (subpath {json.dumps(str(self.workspace))}))")
            cli = ["/usr/bin/sandbox-exec", "-p", profile, *cli]
        return subprocess.run(cli, cwd=self.workspace, input=secret or self.secret,
                              text=True, capture_output=True, timeout=15)

    def broker_result(self, host, code):
        output, error = host.communicate(timeout=10)
        self.assertEqual(host.returncode, code, error or output)
        return json.loads(output) if output else None

    def assert_unstarted(self):
        with coordinator.queue_database(self.relative, change=False) as db:
            self.assertIsNone(coordinator.grant_row(db, self.grant)["started_at"])
            self.assertIsNone(coordinator.managed_launch(db, self.grant))
            self.assertIsNone(coordinator.launch_recovery(db, self.grant))

    def test_peer_writes_in_its_worktree_while_host_queue_is_read_only(self):
        long_parent = self.storage / ("peer-endpoint-" + "x" * 64)
        long_parent.mkdir(mode=0o700)
        self.socket = long_parent / "launch.sock"
        self.admit()
        host = self.start_broker()
        refusal = self.storage / "peer-write-refused"
        command = [
            sys.executable, "-B", "-c",
            "from pathlib import Path; import sys\n"
            "try:\n Path(sys.argv[1]).write_text('unexpected')\n"
            "except PermissionError:\n Path(sys.argv[2]).write_text(str(Path.cwd()))\n"
            "else:\n raise SystemExit(4)\n",
            str(refusal), str(self.log.relative_to(self.workspace)),
        ]
        peer = self.run_peer(command, read_only=True)
        self.assertEqual(peer.returncode, 0, peer.stderr)
        self.assertEqual(self.log.read_text(), str(self.workspace))
        self.assertFalse(refusal.exists())
        completed = self.broker_result(host, 0)
        self.assertEqual(json.loads(peer.stdout), completed)
        self.assertEqual(completed["decision"], "completed")
        with (coordinator.pin_queue_identity() as (verify, scope),
              coordinator.queue_database(self.relative, change=True, check_identity=verify) as db):
            self.assertIsNone(coordinator.managed_launch(db, self.grant))
            self.assertEqual(coordinator.launch_recovery(db, self.grant)["exit_code"], 0)
            release = reconcile_managed_grant(
                db, coordinator.grant_row(db, self.grant), {"notice_message_id": "fixture-grant-notice"},
                int(time.time()), scope, coordinator.native_boot_session,
            )
            self.assertEqual(release["decision"], "released_completed")
            self.assertEqual(release["request"]["state"], "released")
        self.assertFalse(self.socket.exists())

    def prepare_managed_endpoint(self):
        self.admit()
        self.socket = ROOT / broker.managed_socket(self.relative, self.grant)
        self.socket.parent.mkdir(mode=0o700)

    def test_managed_broker_reclaims_its_socket_after_abrupt_loss(self):
        self.prepare_managed_endpoint()
        host = self.start_broker(managed=True)
        duplicate = subprocess.run(self.broker_command(managed=True), cwd=ROOT, input=self.secret,
                                   capture_output=True, text=True, timeout=5)
        self.assertIn("already owns this grant's endpoint", duplicate.stderr)
        self.assertEqual(duplicate.returncode, 2)
        self.stop_broker(host)
        self.assertTrue(self.socket.is_socket())
        self.assert_unstarted()

        replacement = self.start_broker(managed=True)
        peer = self.run_peer(["/usr/bin/touch", str(self.log)], read_only=True)
        self.assertEqual(peer.returncode, 0, peer.stderr)
        self.assertEqual(self.broker_result(replacement, 0)["decision"], "completed")
        self.assertTrue(self.log.exists())
        self.assertFalse(self.socket.exists())

    def test_managed_broker_refuses_an_unrelated_object(self):
        self.prepare_managed_endpoint()
        self.socket.write_text("unrelated")
        refused = subprocess.run(self.broker_command(managed=True), cwd=ROOT, input=self.secret,
                                 capture_output=True, text=True, timeout=5)
        self.assertEqual(refused.returncode, 2)
        self.assertIn("not a private owned socket", refused.stderr)
        self.assertEqual(self.socket.read_text(), "unrelated")
        self.assert_unstarted()

    def test_wrong_launch_key_cannot_start_the_workload(self):
        self.admit()
        host = self.start_broker()
        peer = self.run_peer(["/usr/bin/touch", str(self.log)], secrets.token_hex(32) + "\n")
        self.assertNotEqual(peer.returncode, 0)
        self.assertIn("authenticated", peer.stderr)
        self.assertFalse(self.log.exists())
        self.broker_result(host, 2)
        self.assert_unstarted()

    def test_host_rechecks_pressure_after_the_broker_becomes_ready(self):
        self.admit()
        host = self.start_broker()
        native = coordinator.native_memory()
        with coordinator.queue_database(self.relative, change=True) as db:
            self.pressure(db, lambda: replace(native, pressure_level=2))
        peer = self.run_peer(["/usr/bin/touch", str(self.log)])
        self.assertNotEqual(peer.returncode, 0)
        self.assertFalse(self.log.exists())
        self.broker_result(host, 2)
        self.assert_unstarted()

    def test_peer_stops_at_the_exact_grant_deadline(self):
        self.admit(duration=5)
        host = self.start_broker()
        peer = self.run_peer(["/bin/sh", "-c", 'touch "$1" && exec /bin/sleep 30', "_", str(self.log)])
        self.assertTrue(self.log.is_file(), peer.stderr)
        self.assertNotEqual(peer.returncode, 0)
        completed = self.broker_result(host, peer.returncode)
        self.assertEqual(completed["decision"], "stopped")
        self.assertEqual(completed["reason"], "window_elapsed")
        self.assertEqual(json.loads(peer.stdout), completed)
        with coordinator.queue_database(self.relative, change=False) as db:
            self.assertIsNone(coordinator.managed_launch(db, self.grant))
            self.assertEqual(coordinator.launch_recovery(db, self.grant)["exit_code"], completed["exit_code"])

    def test_reported_exit_cannot_release_a_live_peer_group(self):
        self.admit()
        host = self.start_broker()
        with socket.socket(socket.AF_UNIX) as connection:
            connection.settimeout(4)
            connection.connect(str(self.socket))
            own_nonce = secrets.token_hex(16)
            broker.send(connection, kind="hello", grant=self.grant, nonce=own_nonce)
            offered = broker.receive(connection, "proof", "nonce", "proof")
            key = bytes.fromhex(self.secret.strip())
            proof = broker.proof(key, "peer", self.grant, own_nonce, offered["nonce"])
            child = subprocess.Popen(["/bin/sleep", "15"], start_new_session=True)
            try:
                broker.send(connection, kind="prepare", proof=proof, group=child.pid)
                broker.receive(connection, "start", "deadline", "cutoff")
                broker.send(connection, kind="exit", code=0, reason=None)
                self.assertEqual(self.broker_result(host, 2)["reason"], "peer_departure_unconfirmed")
                with coordinator.queue_database(self.relative, change=True) as db:
                    self.assertEqual(coordinator.managed_launch(db, self.grant)["observed_pid"], child.pid)
                    with self.assertRaisesRegex(ValueError, "still holds the exact grant"):
                        coordinator.change_grant(db, "release", self.grant, int(time.time()))
            finally:
                broker.kill_and_reap(child, grace=0)

    def test_partial_frame_cannot_extend_the_peer_cutoff(self):
        first, second = socket.socketpair()
        with first, second:
            second.sendall(b'{"kind":"st')
            started = time.monotonic()
            with self.assertRaises(TimeoutError):
                broker.read_frame(first, cutoff=started + 0.1)
            self.assertLess(time.monotonic() - started, 2)

    def test_broker_cannot_write_into_the_peer_or_outside_its_named_files(self):
        self.admit()
        script = """
import os
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import run_peer_host_grant as broker
broker.confine_broker(sys.argv[2],sys.argv[3])
db=os.open(Path(sys.argv[2]) / 'windows.sqlite3', os.O_WRONLY)
os.close(db)
for name in sys.argv[4:]:
    try:
        Path(name).write_text('unexpected write')
    except PermissionError:
        continue
    raise SystemExit('write confinement allowed an unapproved path')
"""
        outside = self.storage / "unapproved-sibling"
        result = subprocess.run(
            [sys.executable, "-B", "-c", script, str(ROOT / "deploy"), self.relative,
             str(self.socket.relative_to(ROOT)), str(self.log), str(outside)],
            cwd=ROOT, text=True, capture_output=True, timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.log.exists())
        self.assertFalse(outside.exists())

    def test_broker_refuses_a_preopened_output_file_in_the_peer_worktree(self):
        self.admit()
        with self.log.open("wb") as log:
            result = subprocess.run(
                [*ENTRYPOINT, "serve", "--state-dir", self.relative, self.grant, self.role,
                 str(self.socket.relative_to(ROOT))],
                cwd=ROOT, input=self.secret, text=True, stdout=log, stderr=subprocess.PIPE, timeout=5,
            )
        self.assertEqual(result.returncode, 2)
        self.assertIn("terminal or pipe", result.stderr)
        self.assertEqual(self.log.stat().st_size, 0)
        self.assertFalse(self.socket.exists())
        self.assert_unstarted()
