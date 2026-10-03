#!/usr/bin/env python3
"""Rehearse a rollback on a disposable cluster (`PHASE-8.6.6.1`).

`docs/runbooks/rollback-suspension-disaster-recovery.md` says a bad release is
rolled back by *"the previous binary ... + the migration status it expects; the
data survives (the versioned migrations are additive)"*. This does exactly that,
on a disposable PostgreSQL cluster, and reports what happened instead of
assuming it:

1. the NEW `rb-server` starts on an empty database, which it migrates;
2. data is written through the API: an organizer enrolls, a thread is created;
3. the new server stops;
4. the OLD `rb-server` starts on the same database;
5. if it comes up, the thread is read back through it.

The verdict is printed as JSON: the migrations the database holds, whether the
old binary came up (and if not, the last lines of its log), and whether the data
written by the new one reads back through the old one.

`--node` rehearses a NODE binary instead (`PHASE-8.6.6.4`): the node keeps a
local journal it migrates at start, so the question is the same. The new `rb-node`
opens a fresh journal, with a throwaway `openssl` identity beside it and a
server address nothing answers, so it migrates the journal and then stops at the
connection; the old `rb-node` then opens the same journal. Whether it stopped at
the journal or got past it to the connection is the verdict. No cluster is used.

`--via-restore` rehearses the other path the runbook gives, a restore
(`PHASE-8.6.6.3`): the OLD binary starts on an empty database and writes a
thread; `scripts/backup.sh` dumps it; the NEW binary upgrades it and writes a
second thread; `scripts/restore.sh` restores the dump into an empty database;
and the OLD binary starts on that one. The path holds when the first thread
reads back whole and the second, written after the dump, is gone, as the
runbook says it will be.

Usage (from the repository root, through the project's environment):
    python3 -B scripts/project_env.py python3 -B scripts/rehearse_rollback.py \\
        --new target/debug/rb-server --old target/rollback-wt/target/debug/rb-server
    python3 -B scripts/project_env.py python3 -B scripts/rehearse_rollback.py \
        --via-restore --new BIN --old BIN
    python3 -B scripts/rehearse_rollback.py --node --new BIN --old BIN
    python3 -B scripts/rehearse_rollback.py --self-test

Exit status: 0 when the old binary came up and read the new one's data; 1 when
it did not, which is the runbook's path failing; 2 on a harness error. The
cluster and the servers' logs are removed on 0 and kept on anything else, as the
evidence.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import time
import urllib.error
import urllib.request
import uuid
from pathlib import Path

LISTENING = re.compile(r"^rb-server listening on http://127\.0\.0\.1:(\d+) ", re.MULTILINE)


def listening_port(log: str) -> int | None:
    """The port a server says it is listening on, from its log."""
    m = LISTENING.search(log)
    return int(m.group(1)) if m else None


def request(method: str, url: str, body: dict | None = None, principal: str | None = None) -> tuple[int, dict]:
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, method=method,
                                 headers={"content-type": "application/json"})
    if principal:
        req.add_header("x-reasonbraid-principal", principal)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            return response.status, json.loads(response.read() or b"{}")
    except urllib.error.HTTPError as error:
        text = error.read()
        try:
            return error.code, json.loads(text)
        except ValueError:
            return error.code, {"body": text.decode(errors="replace")}


class Server:
    """One `rb-server` process on the cluster's database, logging to a file."""

    def __init__(self, binary: Path, env: dict, port: int, log: Path):
        self.log_path = log
        self.port = port
        self.stream = log.open("w")
        self.process = subprocess.Popen(
            [str(binary), "--host", "127.0.0.1", "--port", str(port)],
            env=env, stdout=self.stream, stderr=subprocess.STDOUT, start_new_session=True,
        )

    def wait_ready(self, seconds: float = 120.0) -> bool:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if listening_port(self.log_path.read_text(errors="replace")) == self.port:
                return True
            if self.process.poll() is not None:
                return False
            time.sleep(0.2)
        return False

    def base(self) -> str:
        return f"http://127.0.0.1:{self.port}"

    def stop(self) -> None:
        if self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(timeout=20)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait(timeout=10)
        self.stream.close()

    def tail(self, lines: int = 8) -> list[str]:
        return self.log_path.read_text(errors="replace").splitlines()[-lines:]


def write_through(base: str) -> dict:
    """An organizer enrolls and creates a thread; returns what to read back."""
    status, human = request("POST", f"{base}/v1/enrollments", {"kind": "human", "name": "rehearsal"})
    if status != 200:
        raise RuntimeError(f"enrollment answered {status}: {human}")
    tenant, principal = human["tenant_id"], human["principal_id"]
    status, created = request("POST", f"{base}/v1/threads", {
        "protocol_version": "reasonbraid/0.4",
        "operation": "thread.create",
        "request_id": f"req_{uuid.uuid4()}",
        "idempotency_key": "rehearsal-create",
        "body": {"tenant_id": tenant, "subject": "a rollback rehearsal",
                 "objective": "survive the previous binary"},
        "client_context": {},
    }, principal)
    if status != 200:
        raise RuntimeError(f"thread.create answered {status}: {created}")
    return {"tenant": tenant, "principal": principal, "thread": created["thread_id"]}


def read_back(base: str, written: dict) -> tuple[int, int]:
    status, events = request(
        "GET", f"{base}/v1/threads/{written['thread']}/events?tenant_id={written['tenant']}",
        principal=written["principal"])
    return status, len(events.get("events", [])) if status == 200 else 0


def verdict(old_up: bool, read: tuple[int, int] | None, written_events: int) -> str:
    if not old_up:
        return "the previous binary did not start on the upgraded database"
    if read is None or read[0] != 200:
        return "the previous binary started but could not read the data"
    if read[1] != written_events:
        return f"the previous binary read {read[1]} event(s) of {written_events}"
    return "the previous binary started and read the data back"


def restore_verdict(old_up: bool, before: tuple[int, int] | None, before_events: int,
                    after_status: int | None) -> str:
    if not old_up:
        return "the previous binary did not start on the restored database"
    if before is None or before != (200, before_events):
        return "the restored database did not read back what was written before the dump"
    if after_status == 200:
        return "the restored database still holds what was written after the dump"
    return "the restore held: the earlier data read back, the later data is gone as documented"


def restore_path(args, cluster, run_pg_tests, root: Path) -> tuple[int, dict]:
    """The `--via-restore` rehearsal (see the module notes)."""
    old = Server(args.old, cluster.env, run_pg_tests.available_port(0), cluster.path / "old-before.log")
    if not old.wait_ready():
        old.stop()
        return 2, {"verdict": "the old binary did not start on an empty database", "old_log": old.tail()}
    before = write_through(old.base())
    before_events = read_back(old.base(), before)[1]
    old.stop()
    backups = cluster.path / "backups"
    backups.mkdir()
    subprocess.run(["bash", "scripts/backup.sh"], cwd=root, check=True,
                   env={**cluster.env, "BACKUP_DIR": str(backups)}, capture_output=True)
    dump = next(backups.glob("*.dump"))
    new = Server(args.new, cluster.env, run_pg_tests.available_port(0), cluster.path / "new-server.log")
    if not new.wait_ready():
        new.stop()
        return 2, {"verdict": "the new binary did not start", "new_log": new.tail()}
    after = write_through(new.base())
    new.stop()
    target = cluster.database + "_restored"
    subprocess.run(cluster.sql_args(cluster.database) + ["-c", f"CREATE DATABASE {target}"],
                   env=cluster.env, check=True, capture_output=True)
    restore_url = cluster.env["DATABASE_URL"].replace(f"/{cluster.database}?", f"/{target}?")
    restored = subprocess.run(["bash", "scripts/restore.sh"], cwd=root,
                              env={**cluster.env, "BACKUP_FILE": str(dump), "RESTORE_DATABASE_URL": restore_url},
                              capture_output=True, text=True)
    if restored.returncode != 0:
        return 1, {"verdict": "the restore failed", "restore_log": restored.stdout[-800:] + restored.stderr[-800:]}
    old = Server(args.old, {**cluster.env, "DATABASE_URL": restore_url}, run_pg_tests.available_port(0),
                 cluster.path / "old-restored.log")
    old_up = old.wait_ready()
    read_before = read_back(old.base(), before) if old_up else None
    after_status = read_back(old.base(), after)[0] if old_up else None
    tail = old.tail()
    old.stop()
    report = {
        "verdict": restore_verdict(old_up, read_before, before_events, after_status),
        "dump": str(dump.relative_to(root)),
        "events_before_dump": before_events,
        "old_came_up_on_restore": old_up,
        "read_before": read_before,
        "read_after_status": after_status,
        "old_log_tail": tail,
        "evidence": str(cluster.path.relative_to(root)),
    }
    held = old_up and read_before == (200, before_events) and after_status != 200
    return (0 if held else 1), report


def node_stage(output: str) -> str:
    """Where a node run stopped, on positive evidence only: its arguments, its
    identity, its journal, or past the journal at the unanswered server. Anything
    else is `unknown`, never taken for success: a first draft read "no migration
    error" as "past the journal" and passed two runs that had died parsing their
    arguments."""
    lowered = output.lower()
    if "usage:" in lowered:
        return "arguments"
    if "could not load the workload certificate" in lowered:
        return "identity"
    # The journal's own refusals, by their words: sqlx's, and the window's. A
    # bare "migration" is not one: the window's notice for a journal that is
    # expansions ahead says "migration(s) ahead" on a node that goes on.
    if any(sign in lowered for sign in ("versionmissing", "journal migration error", "cannot run on it")):
        return "journal"
    if "channel(http(" in lowered and "/v1/nodes/handshake" in lowered:
        return "past the journal"
    if any(sign in lowered for sign in ("connection refused", "error sending request", "reconcile")):
        return "past the journal"
    return "unknown"


def prepare_node_identity(work: Path) -> None:
    """A private coherent synthetic fixture, independent of the caller's umask."""
    work.mkdir(mode=0o700, parents=True)
    for command in (
        ["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes",
         "-keyout", "key.pem", "-out", "cert.pem", "-subj", "/CN=rehearsal", "-days", "1"],
        ["openssl", "pkcs8", "-topk8", "-nocrypt", "-in", "key.pem", "-outform", "DER", "-out", "key.der"],
        ["openssl", "x509", "-in", "cert.pem", "-outform", "DER", "-out", "cert.der"],
    ):
        subprocess.run(command, cwd=work, check=True, capture_output=True)
    # The directory is private from creation, including while OpenSSL creates
    # its intermediate files. Explicit final modes also satisfy the node reader.
    for name in ("key.pem", "cert.pem", "key.der", "cert.der"):
        (work / name).chmod(0o600)


def node_verdict(new_stage: str, old_stage: str) -> str:
    if new_stage == "identity":
        return "the new node refused its local identity before opening the journal"
    if new_stage != "past the journal":
        return "the new node did not reach the server; no journal rollback verdict"
    if old_stage == "past the journal":
        return "the previous node opened the journal the new one migrated"
    if old_stage == "journal":
        return "the previous node stopped at the journal the new one migrated"
    return f"the previous node stopped at {old_stage}; no journal rollback verdict"


def node_path(args, root: Path) -> tuple[int, dict]:
    """The `--node` rehearsal (see the module notes)."""
    import socket
    work = root / "target" / "rollback-rehearsal" / f"node-{uuid.uuid4()}"
    prepare_node_identity(work)
    runs = {}
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        # Keep the endpoint bound but not listening through both runs: no
        # unrelated local service can acquire it and receive even synthetic keys.
        port = probe.getsockname()[1]
        for which in ("new", "old"):
            done = subprocess.run(
                [str(getattr(args, which)), "--journal", str(work / "journal.db"),
                 "--server", f"http://127.0.0.1:{port}",
                 "--node-id", "rol_00000000-0000-7000-8000-000000000001",
                 "--fake-script", '[{"step":"complete"}]',
                 # An older node required its enrollment secret, unread since the
                 # certificate became the identity; a newer one ignores it, warned.
                 "--node-secret", "unused"],
                capture_output=True, text=True, timeout=60)
            output = (done.stdout + done.stderr).strip()
            runs[which] = {"exit": done.returncode, "stage": node_stage(output),
                           "tail": output.splitlines()[-3:]}
    held = runs["new"]["stage"] == "past the journal" and runs["old"]["stage"] == "past the journal"
    report = {
        "verdict": node_verdict(runs["new"]["stage"], runs["old"]["stage"]),
        "new": runs["new"], "old": runs["old"], "evidence": str(work.relative_to(root)),
    }
    if held:
        import shutil
        shutil.rmtree(work)
    return (0 if held else 1), report


def self_test() -> int:
    failed = 0

    def expect(label, got, want):
        nonlocal failed
        if got != want:
            failed += 1
            print(f"self-test FAILED: {label}: got {got!r}, want {want!r}", file=sys.stderr)

    expect("the listening line", listening_port("x\nrb-server listening on http://127.0.0.1:4310 (dev)\n"), 4310)
    expect("no listening line", listening_port("Error: migration 121 was previously applied\n"), None)
    expect("a refused boot", verdict(False, None, 1), "the previous binary did not start on the upgraded database")
    expect("a short read", verdict(True, (200, 0), 1), "the previous binary read 0 event(s) of 1")
    expect("a clean rollback", verdict(True, (200, 1), 1), "the previous binary started and read the data back")
    expect("a restore that held", restore_verdict(True, (200, 1), 1, 404),
           "the restore held: the earlier data read back, the later data is gone as documented")
    expect("a restore that kept the later data", restore_verdict(True, (200, 1), 1, 200),
           "the restored database still holds what was written after the dump")
    expect("a restore the old binary refused", restore_verdict(False, None, 1, None),
           "the previous binary did not start on the restored database")
    expect("a node stopped by its journal", node_stage("Error: Migration(VersionMissing(5))"), "journal")
    expect("a node stopped by the server", node_stage("rb-node: reconcile failed: connection refused"),
           "past the journal")
    expect("a node stopped by its arguments", node_stage("Usage: rb-node --journal <JOURNAL>"), "arguments")
    expect("silence is not success", node_stage("rb-node: started"), "unknown")
    expect("a node stopped before its journal", node_stage(
        "Error: rb-node: could not load the workload certificate: unsafe permissions"), "identity")
    expect("a timed out handshake is past journal", node_stage(
        'Error: Channel(Http(reqwest::Error { url: "http://127.0.0.1:9/v1/nodes/handshake", kind: TimedOut }))'),
        "past the journal")
    expect("an unrelated transport error is unknown", node_stage(
        'Error: Channel(Http(reqwest::Error { url: "http://127.0.0.1:9/v1/nodes/enroll", kind: TimedOut }))'),
        "unknown")
    expect("a journal expansions ahead, then the server",
           node_stage("rb-node: the journal is 1 migration(s) ahead of this binary, all expansions\n"
                      "Error: Channel(… Connection refused …)"), "past the journal")
    expect("a journal contracted", node_stage("Error: the journal holds 1 migration(s) newer than this "
                                              "binary, … so this binary cannot run on it"), "journal")
    if failed:
        return 1
    print("self-test: 17 cases pass")
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--new", required=True, type=Path)
    parser.add_argument("--old", required=True, type=Path)
    parser.add_argument("--via-restore", action="store_true")
    parser.add_argument("--node", action="store_true")
    args = parser.parse_args(argv)
    for binary in (args.new, args.old):
        if not binary.is_file():
            print(f"rehearse_rollback: no binary at {binary}", file=sys.stderr)
            return 2
    if args.node:
        from project_env import ROOT as root
        code, report = node_path(args, root)
        print(json.dumps(report, indent=1))
        return code
    # Imported here so the self-test needs neither PostgreSQL nor the toolchain.
    import run_pg_tests
    from project_env import ROOT, project_environment, toolchain_directory

    ambient = dict(os.environ)
    env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
    cluster = run_pg_tests.Cluster(ROOT, run_pg_tests.pg_tools(ambient), env, 0)
    code, report = 2, {}
    try:
        cluster.start()
        if args.via_restore:
            code, report = restore_path(args, cluster, run_pg_tests, ROOT)
            return code
        new = Server(args.new, cluster.env, run_pg_tests.available_port(0), cluster.path / "new-server.log")
        if not new.wait_ready():
            new.stop()
            report = {"verdict": "the new binary did not start", "new_log": new.tail()}
            return 2
        written = write_through(new.base())
        written_events = read_back(new.base(), written)[1]
        new.stop()
        migrations = subprocess.run(
            cluster.sql_args(cluster.database)
            + ["-c", "SELECT count(*) || ' ' || max(version) FROM _sqlx_migrations"],
            env=cluster.env, capture_output=True, text=True, check=True).stdout.split()
        old = Server(args.old, cluster.env, run_pg_tests.available_port(0), cluster.path / "old-server.log")
        old_up = old.wait_ready()
        read = read_back(old.base(), written) if old_up else None
        old_tail = old.tail()
        old.stop()
        report = {
            "verdict": verdict(old_up, read, written_events),
            "migrations_applied": int(migrations[0]),
            "newest_migration": int(migrations[1]),
            "events_written": written_events,
            "old_came_up": old_up,
            "old_read": read,
            "old_log_tail": old_tail,
            "evidence": str(cluster.path.relative_to(ROOT)),
        }
        code = 0 if old_up and read == (200, written_events) else 1
        return code
    finally:
        print(json.dumps(report, indent=1))
        cluster.finish(code == 0)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
