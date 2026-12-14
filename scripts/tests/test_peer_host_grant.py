"""Verify the actual local peer launch against an isolated coordinator queue."""

from contextlib import contextmanager
from dataclasses import replace
import json
import os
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
from unittest.mock import patch
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "deploy"))
import coordinate_host as coordinator
import coordinate_host_mailbox as dispatcher
from coordinate_host_mailbox import reconcile_managed_grant
from mailbox_worktree import git_at_worktree
from peer_host_grant_offer import PeerLaunchOffers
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

    def admit(self, duration=30, *, queued=False):
        now = int(time.time())
        terms = SimpleNamespace(role=self.role, duration_seconds=duration, peak_bytes=64 * 1024**2,
                                earliest=0, pausable=False, shared=True, request_id=self.request)
        with coordinator.queue_database(
            self.relative, change=True, create=True, enable_launch_cleanup=True,
        ) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0],
                             coordinator.LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION)
            coordinator.submit(db, terms, now)
            if not queued:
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
        workload = (
            "from pathlib import Path\n"
            "import subprocess, sys, time\n"
            "memory = bytearray(b'x') * (8 * 1024**2)\n"
            "for _ in range(10):\n"
            " subprocess.run(['/usr/bin/true'], check=True)\n"
            " time.sleep(0.02)\n"
            "Path(sys.argv[1]).touch()\n"
        )
        peer = self.run_peer([sys.executable, "-B", "-c", workload, str(self.log)], read_only=True)
        self.assertEqual(peer.returncode, 0, peer.stderr)
        self.assertEqual(self.broker_result(replacement, 0)["decision"], "completed")
        self.assertTrue(self.log.exists())
        self.assertFalse(self.socket.exists())

    def test_managed_budget_stops_the_nonpausable_group_and_allows_release(self):
        self.prepare_managed_endpoint()
        host = self.start_broker(managed=True)
        allocate = (
            "import time\n"
            "blocks = []\n"
            "for _ in range(8):\n"
            " blocks.append(bytearray(b'x') * (4 * 1024**2))\n"
            " time.sleep(0.025)\n"
            "time.sleep(1.0)\n"
        )
        workload = (
            "from pathlib import Path\n"
            "import subprocess, sys\n"
            "children = [subprocess.Popen([sys.executable, '-B', '-c', sys.argv[2]]) for _ in range(2)]\n"
            "assert [child.wait() for child in children] == [0, 0]\n"
            "Path(sys.argv[1]).touch()\n"
        )
        peer = self.run_peer([sys.executable, "-B", "-c", workload, str(self.log), allocate], read_only=True)
        self.assertNotEqual(peer.returncode, 0, peer.stdout or peer.stderr)
        self.assertFalse(self.log.exists())
        stopped = self.broker_result(host, peer.returncode)
        self.assertEqual(json.loads(peer.stdout), stopped)
        self.assertEqual(stopped["decision"], "stopped")
        self.assertEqual(stopped["reason"], "memory_budget")
        self.assertLess(stopped["exit_code"], 0)
        with (coordinator.pin_queue_identity() as (verify, scope),
              coordinator.queue_database(self.relative, change=True, check_identity=verify) as db):
            self.assertIsNone(coordinator.managed_launch(db, self.grant))
            release = reconcile_managed_grant(
                db, coordinator.grant_row(db, self.grant), {"notice_message_id": "fixture-grant-notice"},
                int(time.time()), scope, coordinator.native_boot_session,
            )
            self.assertEqual(release["decision"], "released_completed")
            self.assertEqual(release["request"]["state"], "released")

    def test_managed_broker_refuses_an_unrelated_object(self):
        self.prepare_managed_endpoint()
        self.socket.write_text("unrelated")
        refused = subprocess.run(self.broker_command(managed=True), cwd=ROOT, input=self.secret,
                                 capture_output=True, text=True, timeout=5)
        self.assertEqual(refused.returncode, 2)
        self.assertIn("not a private owned socket", refused.stderr)
        self.assertEqual(self.socket.read_text(), "unrelated")
        self.assert_unstarted()

    def test_exact_dispatch_offer_survives_notice_and_broker_loss(self):
        self.admit(duration=45, queued=True)
        source_id = f"msg_{self.request.replace('-', '')}"
        notice_id = f"msg_{uuid4().hex}"
        authority = {"role_id": f"rol_{uuid4()}", "tenant_id": f"ten_{uuid4()}", "binding": "a" * 64}
        with coordinator.queue_database(self.relative, change=True) as db:
            coordinator.bind_mailbox_request(db, self.request, source_id, authority)
        args = SimpleNamespace(allow_role=[self.role], max_used_percent=86)
        sent = []

        @contextmanager
        def mailbox(*_):
            yield "rb", authority, {}, lambda: None

        def send_notice(executable, sender, recipient, key, body, env, timeout):
            if not sent:
                self.grant = body["grant_id"]
            self.assertEqual(body["request_id"], self.request)
            self.assertEqual((sender, recipient, key), (authority, self.role, f"host-grant-v1-{self.grant}"))
            sent.append(body)
            if len(sent) == 1:
                raise TimeoutError("simulated lost response")
            return notice_id, True

        with (coordinator.coordinator_writer(self.relative, "test-dispatch.lock", "test dispatcher")
              as (require_writer, directory), coordinator.pin_queue_identity() as (verify, scope),
              patch.object(dispatcher, "pinned_mailbox", mailbox),
              patch.object(dispatcher, "send_coordinator_message", send_notice)):
            def schedule(offers):
                return dispatcher.schedule_once(args, self.relative, coordinator.native_memory,
                                                coordinator.native_boot_session, time.monotonic_ns, verify, scope,
                                                managed_execution=True, peer_offers=offers)

            original = PeerLaunchOffers(directory, require_writer)
            self.addCleanup(self.finish_offer_children, original)
            with self.assertRaisesRegex(ValueError, "Grant notice delivery is unconfirmed"):
                schedule(original)
            delivered = schedule(original)
            self.assertEqual(delivered["notice"]["notice_message"], notice_id)
            self.assertTrue(sent[0] == sent[1], "retried grant notice changed its private payload")
            first = original.children[self.grant]
            first.kill()
            first.wait(timeout=5)

            restarted = PeerLaunchOffers(directory, require_writer)
            self.addCleanup(self.finish_offer_children, restarted)
            schedule(restarted)
            self.assertEqual(len(sent), 2)
            self.socket = ROOT / sent[1]["launch"]["socket"]
            rb = self.workspace / "target" / "rb"
            notice = {"message_id": notice_id, "sender_id": authority["role_id"], "kind": "other",
                      "body": json.dumps(sent[1]), "acknowledged_at": "2026-12-14T09:00:00Z"}
            rb.write_text(f"#!{sys.executable}\nprint({json.dumps(notice)!r})\n")
            rb.chmod(0o700)
            env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}")
            command = [*ENTRYPOINT, "run-notice", "--as", "fixture-peer", "--request", source_id]

            def use_notice(sender):
                return subprocess.run([*command, "--coordinator-stdin", notice_id, "--", "/usr/bin/touch",
                                       str(self.log)], cwd=self.workspace, env=env, input=sender + "\n",
                                      capture_output=True, text=True, timeout=15)

            forged = use_notice(f"rol_{uuid4()}")
            self.assertEqual(forged.returncode, 2)
            self.assertFalse(self.log.exists())
            self.assert_unstarted()
            expired = {**notice, "body": json.dumps({**sent[1], "expected_end": int(time.time()) - 1})}
            rb.write_text(f"#!{sys.executable}\nprint({json.dumps(expired)!r})\n")
            late = use_notice(authority["role_id"])
            self.assertEqual(late.returncode, 2)
            self.assertIn("window has closed", late.stderr)
            self.assertFalse(self.log.exists())
            self.assert_unstarted()
            rb.write_text(f"#!{sys.executable}\nprint({json.dumps(notice)!r})\n")
            proceed = self.log.with_suffix(".resume")
            self.addCleanup(proceed.unlink, missing_ok=True)
            workload = ("from pathlib import Path; import sys, time\n"
                        "Path(sys.argv[1]).touch()\n"
                        "limit = time.monotonic() + 10\n"
                        "while not Path(sys.argv[2]).exists() and time.monotonic() < limit: time.sleep(0.02)\n")
            with subprocess.Popen([*command, "--coordinator-stdin", notice_id, "--", sys.executable,
                                   "-B", "-c", workload, str(self.log), str(proceed)], cwd=self.workspace,
                                  env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, text=True) as peer:
                peer.stdin.write(authority["role_id"] + "\n")
                peer.stdin.close()
                peer.stdin = None
                try:
                    deadline = time.monotonic() + 5
                    while not self.log.exists() and peer.poll() is None and time.monotonic() < deadline:
                        time.sleep(0.02)
                    self.assertTrue(self.log.exists())
                    # The notice exists in the peer mailbox and its broker has
                    # started. Restore the dispatcher's state after losing the
                    # send confirmation before committing the notice ID.
                    with coordinator.queue_database(self.relative, change=True) as db:
                        self.assertIsNotNone(coordinator.grant_row(db, self.grant)["started_at"])
                        db.execute("UPDATE mailbox_requests SET notice_message_id = NULL WHERE request_id = ?",
                                   (self.request,))
                    self.assertEqual(schedule(restarted)["notice"]["notice_message"], notice_id)
                    self.assertEqual(len(sent), 3)
                    self.assertTrue(all(body == sent[0] for body in sent), "started grant replay changed its offer")
                finally:
                    proceed.touch()
                out, err = peer.communicate(timeout=10)
                self.assertEqual(peer.returncode, 0, err)
                self.assertEqual(json.loads(out)["grant_id"], self.grant)
            restarted.children[self.grant].wait(timeout=5)
            self.assertEqual(schedule(restarted)["decision"], "released_completed")
            restarted.retire(self.grant)
            self.assertFalse(self.socket.parent.exists())

    @staticmethod
    def finish_offer_children(offers):
        for child in list(offers.children.values()):
            if child.poll() is None:
                child.kill()
            child.wait(timeout=5)
        offers.reap()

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
