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

Usage (from the repository root, through the project's environment):
    python3 -B scripts/project_env.py python3 -B scripts/rehearse_rollback.py \\
        --new target/debug/rb-server --old target/rollback-wt/target/debug/rb-server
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
    if failed:
        return 1
    print("self-test: 5 cases pass")
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--new", required=True, type=Path)
    parser.add_argument("--old", required=True, type=Path)
    args = parser.parse_args(argv)
    for binary in (args.new, args.old):
        if not binary.is_file():
            print(f"rehearse_rollback: no binary at {binary}", file=sys.stderr)
            return 2
    # Imported here so the self-test needs neither PostgreSQL nor the toolchain.
    import run_pg_tests
    from project_env import ROOT, project_environment, toolchain_directory

    ambient = dict(os.environ)
    env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
    cluster = run_pg_tests.Cluster(ROOT, run_pg_tests.pg_tools(ambient), env, 0)
    code, report = 2, {}
    try:
        cluster.start()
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
