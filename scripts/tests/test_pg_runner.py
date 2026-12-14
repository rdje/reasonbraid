#!/usr/bin/env python3
"""Focused lifecycle controls; fixtures and subprocess state remain under target/."""

import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import run_pg_tests as runner

sys.path.insert(0, str(runner.ROOT / "deploy"))
import coordinate_host as coordinator

CONTRACT_SERVER_SUITES = (
    "administrative_effects", "node_enrollment", "node_channel", "node_replacement",
    "retirement", "authority", "authority_transaction", "command_api",
    "command_ordering", "mcp_write",
)


class PgRunnerTests(unittest.TestCase):
    def setUp(self):
        parent = runner.local_directory(runner.ROOT, "target/pg-runner-controls")
        self.temporary = tempfile.TemporaryDirectory(dir=parent)
        self.root = Path(self.temporary.name)

    def tearDown(self):
        self.temporary.cleanup()

    def cluster(self):
        with patch.object(runner, "available_port", return_value=55555):
            return runner.Cluster(self.root, self.root / "installed/tools", dict(os.environ))

    def managed_launch(self, name, *, identify_runner=True):
        path = self.root / name
        path.mkdir(mode=0o700)
        queue = str(path.relative_to(runner.ROOT))
        request = SimpleNamespace(request_id=str(uuid4()), role=f"rol_{uuid4()}",
                                  duration_seconds=180, peak_bytes=10, earliest=0,
                                  pausable=False, shared=True)
        now = int(time.time())
        claim = str(uuid4())
        with coordinator.pin_queue_identity() as (verify, scope):
            with coordinator.queue_database(queue, change=True, create=True, check_identity=verify) as db:
                self.assertFalse(coordinator.supports_launch_cleanup(db))
                coordinator.submit(db, request, now)
                if not identify_runner:
                    db.execute(coordinator.LAUNCH_CLEANUP)
                    db.execute(f"PRAGMA user_version = {coordinator.LAUNCH_CLEANUP_SCHEMA_VERSION}")
            with coordinator.queue_database(queue, change=True, check_identity=verify,
                                            enable_launch_cleanup=identify_runner) as db:
                grant = coordinator.record_grant(db, coordinator.request_row(db, request.request_id), now,
                                                 {"trusted_launcher_required": True})
                db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at, observed_pid) "
                           "VALUES (?, ?, ?, ?)", (grant["grant_id"], claim, now, os.getpgrp()))
                db.execute("INSERT INTO launch_recovery (grant_id, claim_id, boot_session, store_scope, launcher_pid) "
                           "VALUES (?, ?, ?, ?, ?)", (grant["grant_id"], claim, "fixture", scope(), os.getpid()))
                coordinator.change_grant(db, "start", grant["grant_id"], now, claim_id=claim)
        marker = {"expected_end": grant["expected_end"], "monotonic_deadline": time.monotonic() + 180,
                  "pausable": False, "cleanup": {"state_dir": queue, "grant_id": grant["grant_id"],
                                                 "claim_id": claim}}
        return queue, grant, claim, {"REASONBRAID_MANAGED_HOST_WINDOW": json.dumps(marker)}

    def test_detached_recovery_requires_all_registered_child_cleanup(self):
        queue, grant, claim, ambient = self.managed_launch("recovery")
        grant_id = grant["grant_id"]
        window = runner.managed_window(ambient)
        fixtures = runner.local_directory(runner.ROOT, "target/pg-tests")
        with (tempfile.TemporaryDirectory(prefix="run-", dir=fixtures) as original,
              tempfile.TemporaryDirectory(prefix="run-", dir=fixtures) as other,
              runner.track_managed_cleanup(window) as first,
              runner.track_managed_cleanup(window) as second,
              coordinator.pin_queue_identity() as (verify, scope),
              patch.object(coordinator, "process_absent", return_value=True)):
            first.bind_workspace(Path(original))
            first.bind_workspace(Path(original))
            with self.assertRaisesRegex(ValueError, "exact cleanup workspace changed"):
                first.bind_workspace(Path(other))
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                self.assertEqual(coordinator.pending_launch_cleanup(db, claim), 2)
                report = coordinator.status(db, grant["request_id"], int(time.time()))
                self.assertEqual(report["managed_launch"]["pending_cleanup"], 2)
                obligations = report["managed_launch"]["cleanup_obligations"]
                for obligation in obligations:
                    self.assertEqual(obligation["runner"]["pid"], os.getpid())
                    self.assertGreater(int(obligation["runner"]["start_token"]), 0)
                    self.assertEqual(obligation["runner"]["boot_session"], "fixture")
                registered = [item["workspace"] for item in obligations if item["workspace"] is not None]
                self.assertEqual(len(registered), 1)
                self.assertEqual(registered[0]["path"], str(Path(original).relative_to(runner.ROOT)))
                self.assertEqual(registered[0]["inode"], str(Path(original).stat().st_ino))
                with self.assertRaisesRegex(ValueError, "exact managed launch group and store"):
                    coordinator.update_launch_cleanup(db, grant_id, str(uuid4()), str(uuid4()), scope)
                self.assertIsNone(coordinator.record_completed_launch(
                    db, grant_id, claim, os.getpgrp(), 0, scope, time.time))
                self.assertEqual(coordinator.recover_launch(
                    db, grant_id, scope, lambda: "fixture", time.time)["reason"], "cleanup_unconfirmed")
                with self.assertRaisesRegex(ValueError, "still holds the exact grant"):
                    coordinator.change_grant(db, "release", grant_id, int(time.time()))
            with patch.object(coordinator, "current_runner_identity", return_value='{"pid":1}'):
                with self.assertRaisesRegex(runner.ShutdownUnverified, "exact cleanup obligation"):
                    first.confirm()
            first.confirm()
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                self.assertEqual(coordinator.recover_launch(
                    db, grant_id, scope, lambda: "fixture", time.time)["reason"], "cleanup_unconfirmed")
            second.confirm()
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                outcome = coordinator.recover_launch(db, grant_id, scope, lambda: "fixture", time.time)
                self.assertEqual(outcome["decision"], "recovered")
                self.assertIsNone(outcome["recovery"]["exit_code"])
                released = coordinator.change_grant(db, "release", grant_id, int(time.time()))
                self.assertEqual(released["request"]["state"], "released")

    def test_upgrading_cleanup_preserves_a_legacy_obligation_without_inventing_identity(self):
        queue, grant, _, ambient = self.managed_launch("legacy", identify_runner=False)
        window = runner.managed_window(ambient)
        with runner.track_managed_cleanup(window) as cleanup:
            with coordinator.queue_database(queue, change=True, enable_launch_cleanup=True) as db:
                report = coordinator.status(db, grant["request_id"], int(time.time()))["managed_launch"]
                self.assertEqual(report["pending_cleanup"], 1)
                obligation, = report["cleanup_obligations"]
                self.assertIsNone(obligation["runner"])
                self.assertIsNone(obligation["workspace"])
            cleanup.confirm()

    def test_idle_queue_upgrade_command_refuses_wrong_or_held_queue_and_replays(self):
        path = self.root / "operator-queue"
        path.mkdir(mode=0o700)
        queue = str(path.relative_to(runner.ROOT))
        with coordinator.coordinator_scope(queue, coordinator.DATABASE) as (root, directory):
            fingerprint = coordinator.coordinator_directory_fingerprint(root, directory)

        def upgrade(target):
            return subprocess.run([sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", queue,
                                   "enable-launch-cleanup", "--if-queue", target],
                                  cwd=runner.ROOT, capture_output=True, text=True, timeout=30)

        missing = upgrade(fingerprint)
        self.assertEqual(missing.returncode, 2)
        self.assertIn("queue is not initialized", missing.stderr)
        self.assertFalse((path / coordinator.DATABASE).exists())

        now = int(time.time())
        request_ids = [str(uuid4()) for _ in range(3)]
        with coordinator.queue_database(queue, change=True, create=True) as db:
            for request_id in request_ids:
                terms = SimpleNamespace(request_id=request_id, role=f"rol_{uuid4()}",
                                        duration_seconds=180, peak_bytes=10, earliest=0,
                                        pausable=False, shared=True)
                coordinator.submit(db, terms, now)
            past, held = [coordinator.record_grant(db, coordinator.request_row(db, item), now, {})
                          for item in request_ids[:2]]
            coordinator.change_grant(db, "release", past["grant_id"], now)
            before = coordinator.status(db, None, now)

        denied = upgrade("0" * 64)
        self.assertEqual(denied.returncode, 2)
        self.assertIn("does not match the authorized queue fingerprint", denied.stderr)
        waiting = upgrade(fingerprint)
        self.assertEqual(waiting.returncode, 2)
        self.assertIn("Release held grants", waiting.stderr)
        with coordinator.queue_database(queue, change=True) as db:
            self.assertFalse(coordinator.supports_launch_cleanup(db))
            self.assertEqual(coordinator.status(db, None, now), before)
            coordinator.change_grant(db, "release", held["grant_id"], now)
            history = [coordinator.status(db, item, now) for item in request_ids]

        enabled = upgrade(fingerprint)
        self.assertEqual(enabled.returncode, 0, enabled.stderr)
        receipt = json.loads(enabled.stdout)
        self.assertEqual(receipt, {"state": "enabled", "schema_version": 14,
                                   "queue_fingerprint": fingerprint, "replayed": False})
        repeated = upgrade(fingerprint)
        self.assertEqual(repeated.returncode, 0, repeated.stderr)
        self.assertEqual(json.loads(repeated.stdout), {**receipt, "replayed": True})
        with coordinator.queue_database(queue, change=False) as db:
            self.assertTrue(coordinator.supports_cleanup_identity(db))
            self.assertEqual([coordinator.status(db, item, now) for item in request_ids], history)

    def test_recovery_holds_missing_wrong_or_running_receipts(self):
        queue, grant, claim, ambient = self.managed_launch("stopped-proof")
        window = runner.managed_window(ambient)
        fixtures = runner.local_directory(runner.ROOT, "target/pg-tests")
        with (tempfile.TemporaryDirectory(prefix="run-", dir=fixtures) as directory,
              runner.track_managed_cleanup(window) as cleanup,
              coordinator.pin_queue_identity() as (verify, scope),
              patch.object(coordinator, "process_absent", return_value=True)):
            path = Path(directory)
            cleanup.bind_workspace(path)
            receipt = path / "runner.json"
            stopped = {"state": "stopped", "workspace": path.relative_to(runner.ROOT).as_posix(),
                       "managed_shutdown": cleanup.receipt_binding}

            def recover():
                with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                    result = coordinator.recover_launch(db, grant["grant_id"], scope, lambda: "fixture", time.time)
                    if result["decision"] == "held":
                        self.assertEqual(coordinator.pending_launch_cleanup(db, claim), 1)
                    return result

            self.assertEqual(recover()["reason"], "cleanup_unconfirmed")
            for value in (
                {**stopped, "state": "shutdown-unverified"},
                {**stopped, "managed_shutdown": {**cleanup.receipt_binding, "cleanup_id": str(uuid4())}},
                {**stopped, "workspace": "target/pg-tests/run-other"},
            ):
                receipt.write_text(json.dumps(value))
                receipt.chmod(0o600)
                self.assertEqual(recover()["reason"], "cleanup_unconfirmed")

            receipt.write_text(json.dumps(stopped))
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                workspace = coordinator.describe_cleanup_obligations(db, claim)[0]["workspace"]
                db.execute("UPDATE launch_cleanup SET workspace = ? WHERE claim_id = ?",
                           (json.dumps({**workspace, "inode": "0"}), claim))
            self.assertEqual(recover()["reason"], "cleanup_unconfirmed")
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                db.execute("UPDATE launch_cleanup SET workspace = ? WHERE claim_id = ?", (json.dumps(workspace), claim))
            with patch.object(coordinator, "process_absent", side_effect=[True, True, False]):
                self.assertEqual(recover()["reason"], "cleanup_unconfirmed")
            result = recover()
            self.assertEqual(result["decision"], "recovered")
            self.assertTrue(recover()["replayed"])

    def test_linux_runner_identity_reads_start_ticks_after_the_process_name(self):
        pid = os.getpid()
        fields = " ".join(["S", *(["0"] * 18), "4242", "1"])
        record = f"{pid} (owned ) runner) {fields}"
        with (patch.object(coordinator.sys, "platform", "linux"),
              patch.object(coordinator.Path, "read_text", autospec=True, return_value=record) as read):
            identity = json.loads(coordinator.current_runner_identity("fixture"))
        self.assertEqual(identity, {"pid": pid, "start_token": "4242", "clock": "linux_boot_ticks",
                                    "boot_session": "fixture"})
        read.assert_called_once_with(Path("/proc/self/stat"), encoding="utf-8", errors="surrogateescape")

    def test_runner_confirms_managed_cleanup_only_after_owned_children_stop(self):
        fixtures = runner.local_directory(runner.ROOT, "target/pg-tests")
        for outcome in ("success", "process-failure", "file-failure"):
            with self.subTest(outcome=outcome):
                queue, _, claim, ambient = self.managed_launch(outcome)

                def check_registered(*_args, **_kwargs):
                    with coordinator.queue_database(queue, change=False) as db:
                        self.assertEqual(coordinator.pending_launch_cleanup(db, claim), 1)

                def finish(_success, *, managed_cleanup):
                    check_registered()
                    if outcome == "process-failure":
                        raise runner.ShutdownUnverified("fixture has unconfirmed shutdown")
                    managed_cleanup.confirm()
                    if outcome == "file-failure":
                        raise OSError("fixture files could not be removed")

                with (tempfile.TemporaryDirectory(prefix="run-", dir=fixtures) as workspace,
                      patch.dict(os.environ, ambient),
                      patch.object(sys, "argv", ["run_pg_tests.py", "node_channel"]),
                      patch.object(runner, "project_environment", return_value={}),
                      patch.object(runner, "toolchain_directory"),
                      patch.object(runner, "pg_tools", side_effect=check_registered),
                      patch.object(runner, "Cluster") as cluster):
                    cluster.return_value.path = Path(workspace)
                    cluster.return_value.run_test_command.return_value = 0
                    cluster.return_value.finish.side_effect = finish
                    self.assertEqual(runner.main(), 0 if outcome == "success" else 1)
                with coordinator.queue_database(queue, change=False) as db:
                    self.assertEqual(coordinator.pending_launch_cleanup(db, claim),
                                     1 if outcome == "process-failure" else 0)

    def test_caller_database_and_libpq_overrides_are_removed(self):
        ambient = {"DATABASE_URL": "postgres://production/important", "PGHOST": "foreign", "PGOPTIONS": "-c search_path=foreign", "PGSERVICE": "production", "PATH": "bin", "TMPDIR": "target/scratch"}
        env = runner.pg_environment(ambient, Path("tools"))
        self.assertNotIn("DATABASE_URL", env)
        self.assertNotIn("PGHOST", env)
        self.assertNotIn("PGOPTIONS", env)
        self.assertNotIn("PGSERVICE", env)
        self.assertEqual(env["TMPDIR"], "target/scratch")
        self.assertEqual(ambient["PGHOST"], "foreign")

    def test_success_removes_only_the_owned_workspace(self):
        cluster = self.cluster()
        sibling = cluster.path.parent / "unrelated"
        sibling.mkdir()
        (sibling / "keep").write_text("control")
        cluster.finish(True)
        self.assertFalse(cluster.path.exists())
        self.assertEqual((sibling / "keep").read_text(), "control")

    def test_fixture_password_prevents_a_home_passfile_fallback(self):
        cluster = self.cluster()
        passfile = Path(cluster.env["PGPASSFILE"])
        self.assertEqual(passfile.parent, cluster.path)
        self.assertEqual(passfile.read_text(), "*:*:*:*:reasonbraid-owned-fixture\n")
        self.assertEqual(passfile.stat().st_mode & 0o777, 0o600)
        self.assertEqual(passfile.stat().st_dev, self.root.stat().st_dev)
        self.assertEqual(cluster.env["PGHOST"], "127.0.0.1")
        self.assertEqual(cluster.env["PGPORT"], str(cluster.port))
        self.assertEqual(cluster.env["PGUSER"], "postgres")
        cluster.finish(True)

    def test_failure_retains_stopped_evidence(self):
        cluster = self.cluster()
        cluster.finish(False)
        self.assertEqual(json.loads((cluster.path / "runner.json").read_text())["state"], "stopped")

    def test_unverified_shutdown_never_deletes_data(self):
        cluster = self.cluster()
        cluster.process = object()
        sentinel = cluster.path / "sentinel"
        sentinel.write_text("must survive")
        with patch.object(runner, "stop_group", side_effect=runner.RunnerError("still running")):
            with self.assertRaises(runner.RunnerError):
                cluster.finish(True)
        self.assertEqual(sentinel.read_text(), "must survive")
        self.assertEqual(json.loads((cluster.path / "runner.json").read_text())["state"], "shutdown-unverified")

    def test_unreaped_test_process_prevents_deletion(self):
        cluster = self.cluster()
        cluster.unsafe_cleanup = True
        with self.assertRaises(runner.RunnerError):
            cluster.finish(True)
        self.assertTrue(cluster.path.exists())

    def test_occupied_port_refuses_before_creating_cluster(self):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            with self.assertRaises(OSError):
                runner.Cluster(self.root, Path("tools"), dict(os.environ), listener.getsockname()[1])
        self.assertFalse((self.root / "target").exists())

    def test_timed_out_child_is_reaped(self):
        pidfile = self.root / "child.pid"
        code = "import os,time; from pathlib import Path; Path(os.environ['PIDFILE']).write_text(str(os.getpid())); time.sleep(60)"
        with self.assertRaises(subprocess.TimeoutExpired):
            runner.run_command([sys.executable, "-B", "-c", code], {**os.environ, "PIDFILE": str(pidfile)}, timeout=1)
        pid = int(pidfile.read_text())
        self.assertFalse(runner.group_exists(pid))
        with self.assertRaises(ChildProcessError):
            os.waitpid(pid, os.WNOHANG)

    def test_managed_window_refuses_pausable_or_short_before_startup(self):
        for pausable, remaining in [(True, 120), (False, runner.MANAGED_CLEANUP_SECONDS - 1)]:
            marker = json.dumps({
                "expected_end": int(time.time()) + remaining,
                "monotonic_deadline": time.monotonic() + remaining,
                "pausable": pausable,
            })
            with (
                self.subTest(pausable=pausable, remaining=remaining),
                patch.dict(os.environ, {"REASONBRAID_MANAGED_HOST_WINDOW": marker}),
                patch.object(sys, "argv", ["run_pg_tests.py", "node_channel"]),
                patch.object(runner, "project_environment") as build_env,
                patch.object(runner, "Cluster") as cluster,
            ):
                self.assertEqual(runner.main(), 1)
                build_env.assert_not_called()
                cluster.assert_not_called()

    def test_managed_wait_reserves_cleanup_before_the_earlier_clock(self):
        with patch.object(runner.time, "time", return_value=1000), patch.object(runner.time, "monotonic", return_value=100):
            monotonic_first = runner.ManagedWindow(1100, 155)
            wall_first = runner.ManagedWindow(1050, 199)
            self.assertEqual(monotonic_first.timeout(), 55 - runner.MANAGED_CLEANUP_SECONDS)
            self.assertEqual(wall_first.timeout(), 50 - runner.MANAGED_CLEANUP_SECONDS)
            self.assertEqual(wall_first.timeout(2), 2)

    def test_signal_during_spawn_cannot_lose_the_child(self):
        spawned = []
        original_popen = subprocess.Popen
        original_handler = signal.signal(signal.SIGTERM, runner.interrupted)

        def interrupt_after_spawn(*args, **kwargs):
            child = original_popen(*args, **kwargs)
            spawned.append(child)
            os.kill(os.getpid(), signal.SIGTERM)
            return child

        try:
            with patch.object(runner.subprocess, "Popen", side_effect=interrupt_after_spawn):
                with self.assertRaises(KeyboardInterrupt):
                    runner.run_command(
                        [sys.executable, "-B", "-c", "import time; time.sleep(60)"],
                        dict(os.environ),
                    )
            self.assertEqual(len(spawned), 1)
            self.assertFalse(runner.group_exists(spawned[0].pid), "spawn interrupted before handle publication left a child alive")
        finally:
            signal.signal(signal.SIGTERM, original_handler)
            for child in spawned:
                runner.stop_group(child)

    def test_transient_group_denial_requires_later_absence_and_reaping(self):
        child = subprocess.Popen([sys.executable, "-B", "-c", "import time; time.sleep(60)"],
                                 start_new_session=True)
        original = runner.group_exists
        observations = []

        def observe(pid):
            if not observations:
                observations.append("denied")
                raise PermissionError("injected owned-exit race")
            result = original(pid)
            observations.append(result)
            return result

        try:
            with patch.object(runner, "group_exists", side_effect=observe):
                runner.stop_group(child)
            self.assertEqual(observations[0], "denied")
            self.assertIs(observations[-1], False)
            self.assertIsNotNone(child.returncode)
            with self.assertRaises(ChildProcessError):
                os.waitpid(child.pid, os.WNOHANG)
        finally:
            runner.stop_group(child)

    def test_persistent_probe_and_signal_denial_never_confirms_shutdown(self):
        child = unittest.mock.Mock(pid=12345)
        child.poll.return_value = None
        with (
            patch.object(runner, "group_exists", side_effect=PermissionError("denied")),
            patch.object(runner.os, "killpg", side_effect=PermissionError("denied")) as send,
            patch.object(runner.time, "monotonic", side_effect=[0, 6, 12, 18]),
        ):
            with self.assertRaisesRegex(runner.RunnerError, "has not stopped"):
                runner.stop_group(child)
        self.assertEqual(send.call_count, 2)
        child.wait.assert_not_called()

    def test_test_failure_and_cleanup_failure_are_nonzero(self):
        with (
            patch.object(sys, "argv", ["run_pg_tests.py", "authority"]),
            patch.object(runner, "project_environment", return_value={}),
            patch.object(runner, "toolchain_directory"),
            patch.object(runner, "pg_tools"),
            patch.object(runner, "Cluster") as cls,
        ):
            cls.return_value.run_test_command.return_value = 9
            cls.return_value.finish.side_effect = runner.RunnerError("shutdown pending")
            self.assertEqual(runner.main(), 1)

    def test_failed_second_command_is_not_success(self):
        with (
            patch.object(sys, "argv", ["run_pg_tests.py", "authority", "regions"]),
            patch.object(runner, "project_environment", return_value={}),
            patch.object(runner, "toolchain_directory"),
            patch.object(runner, "pg_tools"),
            patch.object(runner, "Cluster") as cls,
        ):
            cls.return_value.run_test_command.side_effect = [0, OSError("missing executable")]
            self.assertEqual(runner.main(), 1)
            cls.return_value.finish.assert_called_once_with(False)

    def test_suite_selection_serializes_fixtures(self):
        self.assertEqual(runner.cargo_command("authority"), ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--test", "authority", "--", "--nocapture", "--test-threads=1"])
        self.assertNotIn("--test", runner.cargo_command("mcp"))

    def test_private_message_transaction_control_is_in_the_default_owned_bank(self):
        self.assertEqual(runner.SUITES["message_transactions"], ("reasonbraid-server", None))
        self.assertEqual(runner.cargo_command("message_transactions"),
                         ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--"])
        self.assertTrue(runner.requires_workspace_build(["message_transactions"], False),
                        "no new unreviewed workspace-preparation exemption")
        self.assertEqual(runner.SUITES["mailbox_reservations"], ("reasonbraid-server", None))
        self.assertEqual(runner.cargo_command("mailbox_reservations"),
                         ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "reservation", "--"])
        self.assertTrue(runner.requires_workspace_build(["mailbox_reservations"], False))
        self.assertEqual(runner.SUITES["mailbox_admissions"], ("reasonbraid-server", None))
        self.assertEqual(runner.cargo_command("mailbox_admissions"),
                         ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "admission", "--"])
        self.assertTrue(runner.requires_workspace_build(["mailbox_admissions"], False))
        self.assertEqual(runner.SUITES["mailbox_private_release"], ("reasonbraid-server", None))
        self.assertEqual(runner.cargo_command("mailbox_private_release"),
                         ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "private_release", "--"])
        self.assertTrue(runner.requires_workspace_build(["mailbox_private_release"], False))

    def test_startup_rejects_foreign_server_before_createdb(self):
        cluster = self.cluster()
        process = unittest.mock.Mock()
        process.pid = 12345
        process.poll.return_value = None
        with (
            patch.object(runner, "run_command", side_effect=[
                subprocess.CompletedProcess([], 0),
                subprocess.CompletedProcess([], 0, "foreign|wrong-token\n"),
            ]) as command,
            patch.object(runner.subprocess, "Popen", return_value=process),
        ):
            with self.assertRaisesRegex(runner.RunnerError, "without this runner's identity"):
                cluster.start()
            self.assertEqual(command.call_count, 2)  # initdb + read-only probe; no createdb
        cluster.process = None
        cluster.finish(False)


class PgPreparationPlanTests(unittest.TestCase):
    def test_every_registered_target_agrees_with_the_reviewed_contract(self):
        self.assertEqual(runner.SUITES_WITHOUT_WORKSPACE_BUILD, frozenset(CONTRACT_SERVER_SUITES))
        for suite in runner.SUITES:
            with self.subTest(suite=suite):
                self.assertEqual(
                    runner.requires_workspace_build([suite], False),
                    suite not in CONTRACT_SERVER_SUITES,
                )

    def test_default_collection_keeps_full_preparation(self):
        self.assertTrue(runner.requires_workspace_build([], False))
        self.assertTrue(runner.requires_workspace_build([], True))

    def test_demonstration_keeps_full_preparation(self):
        for suites in ([suite] for suite in CONTRACT_SERVER_SUITES):
            self.assertTrue(runner.requires_workspace_build(suites, True))
        self.assertTrue(runner.requires_workspace_build(list(CONTRACT_SERVER_SUITES), True))

    def test_mixed_and_unknown_selections_keep_full_preparation(self):
        for suites in (
            ["authority", "profiles"], ["authority", "cli_end_to_end"],
            ["authority", "future_suite"], ["future_suite"],
        ):
            with self.subTest(suites=suites):
                self.assertTrue(runner.requires_workspace_build(suites, False))

    def test_combined_and_duplicate_reviewed_selections_need_no_extra_build(self):
        self.assertFalse(runner.requires_workspace_build(list(CONTRACT_SERVER_SUITES), False))
        self.assertFalse(runner.requires_workspace_build(["authority", "authority", "retirement"], False))

    def test_remapped_or_removed_target_keeps_full_preparation(self):
        for target in (("reasonbraid-cli", "authority"), ("reasonbraid-server", "profiles")):
            with self.subTest(target=target), patch.dict(runner.SUITES, {"authority": target}):
                self.assertTrue(runner.requires_workspace_build(["authority"], False))
        with patch.dict(runner.SUITES, {}, clear=True):
            self.assertTrue(runner.requires_workspace_build(["authority"], False))


class PgPreparationTests(unittest.TestCase):
    def invoke(self, arguments, *, build_exit=0, prepare=True):
        events = []

        def build(command, environment):
            events.append("build")
            self.assertEqual(command, ["cargo", "build", "--workspace", "--bins", "--locked"])
            self.assertEqual(environment, {"prepared": "environment"})
            return subprocess.CompletedProcess(command, build_exit)

        argv = ["run_pg_tests.py"]
        if prepare:
            argv.append("--prepare-workspace-binaries")
        with (
            patch.object(sys, "argv", [*argv, *arguments]),
            patch.object(runner, "project_environment", return_value={"prepared": "environment"}),
            patch.object(runner, "toolchain_directory"),
            patch.object(runner, "pg_tools") as tools,
            patch.object(runner, "run_command", side_effect=build) as preparation,
            patch.object(runner, "Cluster") as cluster,
        ):
            tools.side_effect = lambda _ambient: events.append("pg-tools") or Path("unused/tools")
            cluster.return_value.env = {"DATABASE_URL": "postgres://owned-fixture"}
            cluster.return_value.start.side_effect = lambda: events.append("cluster-start")
            cluster.return_value.run_test_command.return_value = 0
            code = runner.main()
        return code, preparation, tools, cluster, events

    def test_preparation_precedes_cluster_and_preserves_selected_suites_and_demo(self):
        code, preparation, _tools, cluster, events = self.invoke(
            ["authority", "authority", "regions", "--demo", "--port", "55432"]
        )
        self.assertEqual(code, 0)
        self.assertEqual(events, ["build", "pg-tools", "cluster-start"])
        preparation.assert_called_once()
        self.assertEqual(cluster.call_args.args[-1], 55432)
        commands = [call.args[0] for call in cluster.return_value.run_test_command.call_args_list]
        self.assertEqual(commands, [
            runner.cargo_command("authority"), runner.cargo_command("regions"),
            ["bash", "scripts/demo_two_host.sh", "--database-url", "postgres://owned-fixture"],
        ])
        cluster.return_value.finish.assert_called_once_with(True)

    def test_default_selection_and_demo_policy_are_preserved(self):
        for demo in ("0", "1"):
            with self.subTest(demo=demo), patch.dict(os.environ, {"RB_DEMO": demo}):
                code, preparation, _tools, cluster, _events = self.invoke([])
                self.assertEqual(code, 0)
                preparation.assert_called_once()
                expected = [runner.cargo_command(suite) for suite in runner.SUITES]
                if demo == "1":
                    expected.append([
                        "bash", "scripts/demo_two_host.sh", "--database-url", "postgres://owned-fixture",
                    ])
                self.assertEqual(
                    [call.args[0] for call in cluster.return_value.run_test_command.call_args_list], expected,
                )
                cluster.return_value.finish.assert_called_once_with(True)

    def test_failed_preparation_preserves_exit_status_and_creates_no_cluster(self):
        for build_exit, expected in ((7, 7), (-signal.SIGTERM, 143)):
            with self.subTest(build_exit=build_exit):
                code, preparation, tools, cluster, events = self.invoke(["profiles"], build_exit=build_exit)
                self.assertEqual(code, expected)
                preparation.assert_called_once()
                tools.assert_not_called()
                cluster.assert_not_called()
                self.assertEqual(events, ["build"])

    def test_direct_runner_keeps_its_original_unprepared_command_list(self):
        code, preparation, _tools, cluster, events = self.invoke(["authority"], prepare=False)
        self.assertEqual(code, 0)
        preparation.assert_not_called()
        self.assertEqual(events, ["pg-tools", "cluster-start"])
        cluster.return_value.run_test_command.assert_called_once_with(runner.cargo_command("authority"))

    def test_reviewed_selection_preserves_commands_without_extra_preparation(self):
        code, preparation, _tools, cluster, events = self.invoke(["authority", "authority", "retirement"])
        self.assertEqual(code, 0)
        preparation.assert_not_called()
        self.assertEqual(events, ["pg-tools", "cluster-start"])
        self.assertEqual(
            [call.args[0] for call in cluster.return_value.run_test_command.call_args_list],
            [runner.cargo_command("authority"), runner.cargo_command("retirement")],
        )
        cluster.return_value.finish.assert_called_once_with(True)

    def test_interrupted_preparation_reaps_its_child_before_returning(self):
        parent = runner.local_directory(runner.ROOT, "target/pg-preparation-controls")
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            pidfile = Path(temporary) / "build.pid"
            code = (
                "import os, signal, time; from pathlib import Path; "
                f"Path({str(pidfile)!r}).write_text(str(os.getpid())); "
                "os.kill(os.getppid(), signal.SIGTERM); time.sleep(60)"
            )
            original = runner.run_command
            handlers = {sig: signal.getsignal(sig) for sig in runner.TERMINAL_SIGNALS}

            def owned_build(command, environment):
                self.assertEqual(command, ["cargo", "build", "--workspace", "--bins", "--locked"])
                return original([sys.executable, "-B", "-c", code], environment)

            with (
                patch.object(sys, "argv", ["run_pg_tests.py", "--prepare-workspace-binaries", "profiles"]),
                patch.object(runner, "project_environment", return_value=dict(os.environ)),
                patch.object(runner, "toolchain_directory"),
                patch.object(runner, "run_command", side_effect=owned_build),
                patch.object(runner, "Cluster") as cluster,
            ):
                self.assertEqual(runner.main(), 130)
                cluster.assert_not_called()
            self.assertEqual({sig: signal.getsignal(sig) for sig in runner.TERMINAL_SIGNALS}, handlers)
            pid = int(pidfile.read_text())
            self.assertFalse(runner.group_exists(pid))
            with self.assertRaises(ChildProcessError):
                os.waitpid(pid, os.WNOHANG)


class PgWrapperArgumentTests(unittest.TestCase):
    """Exercise the published shell entrypoint without invoking a real compiler."""

    def setUp(self):
        parent = runner.local_directory(runner.ROOT, "target/pg-wrapper-controls")
        self.temporary = tempfile.TemporaryDirectory(dir=parent)
        self.root = Path(self.temporary.name)
        # Keep inventory assertions independent of other supervised PG runs.
        # The wrapper/environment/runner bytes are exact; only their root moves.
        self.wrapper_root = self.root / "wrapper root with 'quotes'"
        for name in ("scripts/run_pg_tests.sh", "scripts/run_pg_tests.py", "scripts/project_env.py", "rust-toolchain.toml"):
            destination = self.wrapper_root / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes((runner.ROOT / name).read_bytes())
        pin = tomllib.loads((runner.ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        toolchain = self.root / f"{pin}-wrapper-control"
        binaries = toolchain / "bin"
        binaries.mkdir(parents=True)
        self.requests = self.root / "compiler-requests.jsonl"
        spy = self.root / "compiler_spy.py"
        spy.write_text(
            "import json, os, sys\n"
            "from pathlib import Path\n"
            "with Path(os.environ['RB_WRAPPER_TEST_REQUESTS']).open('a') as output:\n"
            "    output.write(json.dumps([Path(sys.argv[1]).name, *sys.argv[2:]]) + '\\n')\n"
            "raise SystemExit(43)\n"
        )
        for name in ("cargo", "rustc", "rustdoc", "rustfmt", "cargo-clippy"):
            executable = binaries / name
            executable.write_text(
                '#!/bin/sh\nexec "$RB_WRAPPER_TEST_PYTHON" "$RB_WRAPPER_TEST_SPY" "$0" "$@"\n'
            )
            executable.chmod(0o700)
        self.env = {
            **os.environ,
            "RB_READONLY_TOOLCHAIN": str(toolchain),
            "RB_WRAPPER_TEST_PYTHON": sys.executable,
            "RB_WRAPPER_TEST_SPY": str(spy),
            "RB_WRAPPER_TEST_REQUESTS": str(self.requests),
            "PG_BIN": str(self.root / "no-postgres-tools"),
        }

    def tearDown(self):
        self.temporary.cleanup()

    def assert_metadata(self, arguments, expected_code, expected_output):
        clusters = self.wrapper_root / "target/pg-tests"
        before = {p.name: p.stat().st_ino for p in clusters.glob("run-*")}
        result = subprocess.run(
            ["bash", "scripts/run_pg_tests.sh", *arguments],
            cwd=self.wrapper_root, env=self.env, capture_output=True, text=True, timeout=20,
        )
        after = {p.name: p.stat().st_ino for p in clusters.glob("run-*")}
        self.assertEqual(after, before, "metadata request changed the cluster inventory")
        requests = self.requests.read_text().splitlines() if self.requests.exists() else []
        self.assertEqual(requests, [], "metadata/refusal requested compiler preparation")
        self.assertEqual(result.returncode, expected_code, result.stdout + result.stderr)
        self.assertIn(expected_output, result.stdout + result.stderr)

    def test_help_needs_no_preparation(self):
        self.assert_metadata(["--help"], 0, "usage:")

    def test_list_needs_no_preparation(self):
        self.assert_metadata(["--list"], 0, "administrative_effects")

    def test_list_after_a_suite_needs_no_preparation(self):
        self.assert_metadata(["authority", "--list"], 0, "administrative_effects")

    def test_unknown_suite_refuses_before_preparation(self):
        self.assert_metadata(["not_a_real_suite"], 2, "unknown suite(s): not_a_real_suite")

    def test_unknown_option_refuses_before_preparation(self):
        self.assert_metadata(["--not-a-real-option"], 2, "unrecognized arguments")

    def test_out_of_range_port_refuses_before_preparation(self):
        self.assert_metadata(["authority", "--port", "65536"], 2, "port must be between")

    def test_non_integer_port_refuses_before_preparation(self):
        self.assert_metadata(["--port", "not_an_integer"], 2, "invalid int value")

    def test_missing_port_refuses_before_preparation(self):
        self.assert_metadata(["--port"], 2, "expected one argument")

    def assert_workspace_build(self, arguments):
        clusters = self.wrapper_root / "target/pg-tests"
        before = {p.name: p.stat().st_ino for p in clusters.glob("run-*")}
        self.requests.unlink(missing_ok=True)
        result = subprocess.run(
            ["bash", "scripts/run_pg_tests.sh", *arguments],
            cwd=self.wrapper_root, env=self.env, capture_output=True, text=True, timeout=20,
        )
        self.assertEqual(result.returncode, 43, result.stdout + result.stderr)
        self.assertEqual(
            [json.loads(line) for line in self.requests.read_text().splitlines()],
            [["cargo", "build", "--workspace", "--bins", "--locked"]],
        )
        self.assertEqual({p.name: p.stat().st_ino for p in clusters.glob("run-*")}, before)

    def test_valid_request_keeps_the_required_workspace_build(self):
        self.assert_workspace_build(["profiles"])

    def test_all_unqualified_targets_and_default_demo_mixed_requests_keep_the_build(self):
        selections = [[suite] for suite in runner.SUITES if suite not in CONTRACT_SERVER_SUITES]
        selections += [[], ["authority", "--demo"], ["authority", "profiles"]]
        for arguments in selections:
            with self.subTest(arguments=arguments):
                self.assert_workspace_build(arguments)

    def test_reviewed_server_selections_reach_pg_preflight_without_a_workspace_build(self):
        selections = [(suite, [suite]) for suite in CONTRACT_SERVER_SUITES]
        selections += [
            ("combined", list(CONTRACT_SERVER_SUITES)),
            ("duplicates", ["authority", "authority", "retirement"]),
        ]
        clusters = self.wrapper_root / "target/pg-tests"
        before = {p.name: p.stat().st_ino for p in clusters.glob("run-*")}
        for label, arguments in selections:
            with self.subTest(selection=label):
                self.requests.unlink(missing_ok=True)
                result = subprocess.run(
                    ["bash", "scripts/run_pg_tests.sh", *arguments],
                    cwd=self.wrapper_root, env=self.env, capture_output=True, text=True, timeout=20,
                )
                self.assertEqual({p.name: p.stat().st_ino for p in clusters.glob("run-*")}, before)
                requests = self.requests.read_text().splitlines() if self.requests.exists() else []
                self.assertEqual(requests, [], "reviewed selection requested extra workspace preparation")
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn("pg-tests: refused:", result.stderr)
                self.assertIn("no-postgres-tools", result.stderr)


if __name__ == "__main__":
    unittest.main()
