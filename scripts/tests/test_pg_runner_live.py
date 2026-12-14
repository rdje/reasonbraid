#!/usr/bin/env python3
"""Real PostgreSQL controls. Requires installed PG tools and loopback sockets."""

import json
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import run_pg_tests as runner

sys.path.insert(0, str(runner.ROOT / "deploy"))
import coordinate_host as coordinator
from guard_startup_diagnostic import Memory
import run_host_grant as launcher


def fixture_memory():
    return Memory(1000, 300, "fixture", pressure_level=1)


def fixture_boot():
    return "fixture"


class LivePgRunnerTests(unittest.TestCase):
    def setUp(self):
        parent = runner.local_directory(runner.ROOT, "target/pg-runner-live-controls")
        self.root = Path(tempfile.mkdtemp(prefix="root with 'quotes'-", dir=parent))
        self.clusters = []
        self.safe_to_delete = True
        self.pg_bin = runner.pg_tools(dict(os.environ))
        self.env = dict(os.environ)

    def tearDown(self):
        # A failing shutdown retains all evidence; never rely on a temp-directory
        # destructor, which would remove live PostgreSQL files during unwinding.
        for cluster in self.clusters:
            if cluster.path.exists():
                cluster.finish(False)
        if self.safe_to_delete:
            shutil.rmtree(self.root)
        else:
            print(f"live-control: shutdown not verified; retained {self.root.relative_to(runner.ROOT)}", file=sys.stderr)

    def cluster(self):
        instance = runner.Cluster(self.root, self.pg_bin, self.env)
        self.clusters.append(instance)
        return instance

    def test_unique_clusters_ignore_caller_url_and_remove_only_owned_data(self):
        self.env.update({"DATABASE_URL": "postgres://unowned.invalid/never_use", "PGHOST": "unowned.invalid", "PGOPTIONS": "-c search_path=wrong"})
        first = self.cluster()
        first.start()
        second = self.cluster()
        second.start()
        self.assertNotEqual(first.port, second.port)
        self.assertNotEqual(first.database, second.database)
        self.assertEqual(first.path.stat().st_dev, runner.ROOT.stat().st_dev)
        for cluster in (first, second):
            result = subprocess.run(cluster.sql_args(cluster.database) + ["-c", "CREATE TABLE witness (value text); INSERT INTO witness VALUES ('owned'); SELECT value FROM witness"], env=cluster.env, capture_output=True, text=True, check=True)
            self.assertIn("owned", result.stdout)
        first.finish(True)
        self.assertFalse(runner.group_exists(first.process.pid))
        self.assertTrue(second.path.exists())
        result = subprocess.run(second.sql_args(second.database) + ["-c", "SELECT value FROM witness"], env=second.env, capture_output=True, text=True, check=True)
        self.assertEqual(result.stdout.strip(), "owned")
        second.finish(True)

    def test_failed_command_preserves_stopped_log(self):
        cluster = self.cluster()
        cluster.start()
        code = cluster.run_test_command([
            sys.executable, "-B", "-c", "print('failure witness'); raise SystemExit(7)",
        ])
        self.assertEqual(code, 7)
        self.assertEqual((cluster.path / "command-1.log").read_text().strip(), "failure witness")
        command_receipt = json.loads((cluster.path / "runner.json").read_text())
        self.assertEqual(command_receipt["state"], "running")
        self.assertFalse(runner.group_exists(command_receipt["command_pid"]))
        cluster.finish(False)
        self.assertFalse(runner.group_exists(cluster.process.pid))
        self.assertEqual(json.loads((cluster.path / "runner.json").read_text())["state"], "stopped")
        self.assertIn("database system is shut down", (cluster.path / "postgres.log").read_text())

    def test_managed_cutoff_stops_the_owned_test_group_and_postgres(self):
        cluster = self.cluster()
        cluster.start()
        # Set an inner deadline inside the actual outer grant so the test
        # exercises cleanup without reaching the trusted launcher's cutoff.
        outer = cluster.window
        end = int(time.time()) + runner.MANAGED_CLEANUP_SECONDS + 25
        deadline = time.monotonic() + runner.MANAGED_CLEANUP_SECONDS + 1
        cluster.env["REASONBRAID_MANAGED_HOST_WINDOW"] = json.dumps({
            "expected_end": min(outer.expected_end, end) if outer is not None else end,
            "monotonic_deadline": min(outer.monotonic_deadline, deadline) if outer is not None else deadline,
            "pausable": False,
        })
        with self.assertRaises(subprocess.TimeoutExpired):
            cluster.run_test_command([sys.executable, "-B", "-c", "import time; time.sleep(20)"])
        receipt = json.loads((cluster.path / "runner.json").read_text())
        self.assertFalse(runner.group_exists(receipt["command_pid"]))
        cluster.finish(False)
        self.assertFalse(runner.group_exists(cluster.process.pid))
        self.assertEqual(json.loads((cluster.path / "runner.json").read_text())["state"], "stopped")
        self.assertIn("database system is shut down", (cluster.path / "postgres.log").read_text())

    def managed_queue(self):
        path = Path(tempfile.mkdtemp(prefix="coordinator-", dir=self.root.parent))
        queue = str(path.relative_to(runner.ROOT))
        request = SimpleNamespace(request_id=str(uuid4()), role=f"rol_{uuid4()}",
                                  duration_seconds=180, peak_bytes=10, earliest=0,
                                  pausable=False, shared=True)

        now = int(time.time())
        with coordinator.queue_database(queue, change=True, create=True, enable_launch_cleanup=True) as db:
            coordinator.submit(db, request, now)
            grant = coordinator.grant(db, 86, now, fixture_memory, time.time, managed_execution=True)["request"]
            memory = coordinator.sample_host_memory(fixture_memory, now, time.time)
            report = coordinator.describe_pressure(db, 86, now, memory)
            coordinator.record_pressure(db, report, now, fixture_boot, time.monotonic_ns, time.time)
        return path, queue, grant

    def test_managed_launcher_waits_for_real_postgresql_cleanup_confirmation(self):
        path, queue, grant = self.managed_queue()
        # Use the normal runner and cluster lifecycle with one small test body.
        # The body can run only after the owned cluster has become ready.
        child = """
import json, os, sys
sys.path.insert(0, 'scripts')
import run_pg_tests as runner
sys.path.insert(0, 'deploy')
import coordinate_host as coordinator
check = '''
import json, os, sys
from pathlib import Path
sys.path.insert(0, 'deploy')
import coordinate_host as coordinator
window = json.loads(os.environ['REASONBRAID_MANAGED_HOST_WINDOW'])
custody = window['cleanup']
with coordinator.queue_database(custody['state_dir'], change=False) as db:
    grant = coordinator.grant_row(db, custody['grant_id'])
    status = coordinator.status(db, grant['request_id'], grant['started_at'])['managed_launch']
    assert status['pending_cleanup'] == 1
    obligation, = status['cleanup_obligations']
    assert obligation['runner']['pid'] == os.getppid()
    assert obligation['runner']['boot_session'] == 'fixture'
    workspace = Path(os.environ['RB_TEST_CLUSTER'])
    assert obligation['workspace']['path'] == workspace.as_posix()
    assert obligation['workspace']['inode'] == str(workspace.stat().st_ino)
'''
remove = runner.shutil.rmtree
def remove_after_confirmation(path):
    custody = json.loads(os.environ['REASONBRAID_MANAGED_HOST_WINDOW'])['cleanup']
    receipt = json.loads((path / 'runner.json').read_text())
    assert receipt['state'] == 'stopped'
    assert receipt['managed_shutdown']['claim_id'] == custody['claim_id']
    with coordinator.queue_database(custody['state_dir'], change=False) as db:
        assert coordinator.pending_launch_cleanup(db, custody['claim_id']) == 0
    remove(path)
runner.shutil.rmtree = remove_after_confirmation
runner.cargo_command = lambda _: [sys.executable, '-B', '-c', check]
sys.argv[:] = ['run_pg_tests.py', 'node_channel']
raise SystemExit(runner.main())
"""
        outcome = launcher.run(queue, grant["grant_id"], [sys.executable, "-B", "-c", child],
                               fixture_memory, fixture_boot, time.monotonic_ns, time.time)
        self.assertEqual(outcome["decision"], "completed", outcome)
        self.assertEqual(outcome["departure"]["exit_code"], 0)
        with coordinator.queue_database(queue, change=True) as db:
            saved = coordinator.status(db, grant["request_id"], int(time.time()))
            self.assertNotIn("managed_launch", saved)
            self.assertEqual(saved["launch_recovery"], outcome["departure"])
            release = coordinator.change_grant(db, "release", grant["grant_id"], int(time.time()))
            self.assertEqual(release["request"]["state"], "released")
        shutil.rmtree(path)

    def test_detached_launcher_recovers_the_stopped_native_runner_receipt(self):
        path, queue, grant = self.managed_queue()
        child = """
import sys
sys.path.insert(0, 'scripts/tests')
from test_pg_runner_live import coordinator, runner
update = coordinator.update_launch_cleanup
def pause_confirmation(*args, finished=False):
    if finished:
        raise OSError('fixture queue confirmation is unavailable')
    return update(*args, finished=finished)
coordinator.update_launch_cleanup = pause_confirmation
runner.cargo_command = lambda _: ['/usr/bin/true']
sys.argv[:] = ['run_pg_tests.py', 'node_channel']
raise SystemExit(runner.main())
"""
        launch = """
import json, sys, time
sys.path.insert(0, 'scripts/tests')
from test_pg_runner_live import fixture_boot, fixture_memory, launcher
queue, grant, child = sys.argv[1:]
result = launcher.run(queue, grant, [sys.executable, '-B', '-c', child],
                      fixture_memory, fixture_boot, time.monotonic_ns, time.time)
print(json.dumps(result))
"""
        launched = subprocess.run([sys.executable, "-B", "-c", launch, queue, grant["grant_id"], child],
                                  cwd=runner.ROOT, env=self.env, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, text=True, timeout=225, check=True)
        outcome = json.loads(launched.stdout)
        self.assertEqual(outcome["decision"], "held", launched.stderr)
        self.assertEqual(outcome["reason"], "cleanup_unconfirmed")
        self.assertEqual(outcome["exit_code"], 1)
        with coordinator.pin_queue_identity() as (verify, scope):
            with coordinator.queue_database(queue, change=True, check_identity=verify) as db:
                saved = coordinator.status(db, grant["request_id"], int(time.time()))["managed_launch"]
                obligation, = saved["cleanup_obligations"]
                self.assertEqual(saved["pending_cleanup"], 1)
                fixture = runner.ROOT / obligation["workspace"]["path"]
                receipt = json.loads((fixture / "runner.json").read_text())
                self.assertEqual(receipt["state"], "stopped")
                self.assertTrue(coordinator.process_absent(os.kill, receipt["postgres_pid"]))
                recovered = coordinator.recover_launch(db, grant["grant_id"], scope, fixture_boot, time.time)
                self.assertEqual(recovered["decision"], "recovered", recovered)
                self.assertIsNone(recovered["recovery"]["exit_code"])
                released = coordinator.change_grant(db, "release", grant["grant_id"], int(time.time()))
                self.assertEqual(released["request"]["state"], "released")
        shutil.rmtree(fixture)
        shutil.rmtree(path)

    def test_server_change_before_creation_does_not_mutate_the_other_cluster(self):
        first = self.cluster()
        first.start()
        second = self.cluster()
        second.start()
        original_port = first.port
        try:
            first.port = second.port
            with self.assertRaisesRegex(runner.RunnerError, "server identity changed"):
                first.create_database()
            result = subprocess.run(
                second.sql_args("postgres") + [
                    "-c", f"SELECT count(*) FROM pg_database WHERE datname = '{first.database}'",
                ], env=second.env, capture_output=True, text=True, check=True,
            )
            self.assertEqual(result.stdout.strip(), "0")
        finally:
            first.port = original_port
        first.finish(True)
        second.finish(True)

    def test_signal_reaps_server_and_command(self):
        script = """
import json, os, signal, sys
from pathlib import Path
sys.path.insert(0, 'scripts')
import run_pg_tests as r
c = r.Cluster(Path(os.environ['CONTROL_ROOT']), r.pg_tools(dict(os.environ)), dict(os.environ))
for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
    signal.signal(sig, r.interrupted)
try:
    c.start()
    print('READY ' + json.dumps({'path': str(c.path), 'pid': c.process.pid}), flush=True)
    r.run_command([sys.executable, '-B', '-c', 'import time; time.sleep(60)'], c.env)
except KeyboardInterrupt:
    pass
finally:
    with r.uninterrupted_cleanup():
        c.finish(False)
"""
        process = subprocess.Popen([sys.executable, "-B", "-c", script], cwd=runner.ROOT, env={**self.env, "CONTROL_ROOT": str(self.root)}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
        self.safe_to_delete = False
        ready = None
        try:
            # Read bytes directly so TextIO read-ahead cannot hide a READY line
            # from select when multiple lines arrive together.
            output = b""
            for _ in range(40):
                if not select.select([process.stdout], [], [], 1)[0]:
                    continue
                chunk = os.read(process.stdout.fileno(), 4096)
                if not chunk:
                    break
                output += chunk
                for line in output.decode().splitlines():
                    if line.startswith("READY "):
                        ready = json.loads(line[6:])
                if ready:
                    break
            self.assertIsNotNone(ready, output.decode())
            process.send_signal(signal.SIGTERM)
            remaining, _ = process.communicate(timeout=30)
            self.assertEqual(process.returncode, 0, remaining)
            self.assertFalse(runner.group_exists(ready["pid"]))
            receipt = json.loads((Path(ready["path"]) / "runner.json").read_text())
            self.assertEqual(receipt["state"], "stopped")
            self.safe_to_delete = True
        finally:
            runner.stop_group(process)
            # If the driver crashed without completing shutdown, retain its
            # root; only this exact live process handle may be signalled here.
            if ready and runner.group_exists(ready["pid"]):
                self.safe_to_delete = False
                self.fail("driver left PostgreSQL running; evidence retained")


if __name__ == "__main__":
    os.umask(0o077)
    unittest.main()
