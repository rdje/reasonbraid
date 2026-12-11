#!/usr/bin/env python3
"""Verify that mailbox intake trusts the saved binding and the recorded sender."""

import json
import os
from contextlib import closing
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import mkdtemp
from threading import Event, Thread
from urllib.parse import parse_qs, urlsplit
from uuid import uuid4

from coordinate_host import DATABASE, HELD, TABLE, queue_database, status
from coordinate_host_mailbox import REQUEST_TYPE
from probe_codex_mailbox_wake import ROOT, local_directory, require, timestamp


def probe(work):
    state, queue, legacy = work / "mailbox", work / "queue", work / "legacy"
    for path in (state, queue, legacy):
        path.mkdir(mode=0o700)
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    recipient, alternate, allowed, outsider, tenant = (
        f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "rol", "rol", "ten"))
    alias = "coordinator fixture"
    alternate_alias = "second coordinator fixture"
    terms = {"type": REQUEST_TYPE, "duration_seconds": 180, "peak_bytes": 536870912, "pausable": True}

    def message(sender, body):
        return {"message_id": f"msg_{uuid4().hex}", "sender_id": sender, "kind": "other",
                "body": json.dumps(body), "created_at": timestamp()}

    ordinary = message(allowed, {"type": "unrelated"})
    forged = message(outsider, {**terms, "role": allowed})
    spoofed = message(allowed, {**terms, "role": outsider})
    good = message(allowed, terms)
    pages = []
    rebind = Event()
    state_file = state / "state.json"

    def saved_state(origin, principal, *, coordinator_tenant=tenant):
        return json.dumps({"version": 3, "principals": {
            alias: {"kind": "role", "id": principal, "tenant": coordinator_tenant, "server": origin},
            alternate_alias: {"kind": "role", "id": alternate, "tenant": tenant, "server": origin},
        }, "threads": {}})

    class Mailbox(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            url = urlsplit(self.path)
            if url.path != "/v1/messages" or self.headers.get("x-reasonbraid-principal") not in (recipient, alternate):
                self.send_error(403)
                return
            after = parse_qs(url.query).get("after", [None])[0]
            pages.append(after)
            if after is None:
                page = {"messages": [ordinary], "next": "second"}
            elif after == "second":
                page = {"messages": [forged, spoofed, good], "next": None}
                if rebind.is_set():
                    replacement = state / "replacement.json"
                    replacement.write_text(saved_state(origin, outsider), encoding="utf-8")
                    replacement.replace(state_file)
                    rebind.clear()
            else:
                self.send_error(400)
                return
            encoded = json.dumps(page).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(encoded)))
            self.end_headers()
            self.wfile.write(encoded)

    with ThreadingHTTPServer(("127.0.0.1", 0), Mailbox) as server:
        origin = f"http://127.0.0.1:{server.server_port}"
        original = saved_state(origin, recipient)
        state_file.write_text(original, encoding="utf-8")
        env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}",
                   NO_PROXY="127.0.0.1,localhost", REASONBRAID_CLI_STATE=str(state))
        env.pop("REASONBRAID_SERVER", None)
        def observed_binding(saved_alias):
            health = subprocess.run([rb, "mailbox", "listener", "health", "--as", saved_alias], cwd=ROOT, env=env,
                                    check=True, capture_output=True, text=True, timeout=10)
            return json.loads(health.stdout)["binding"]

        binding = observed_binding(alias)
        alternate_binding = observed_binding(alternate_alias)
        relative_queue = queue.relative_to(ROOT).as_posix()
        command = [sys.executable, "-B", "-c",
                   "import sys; from coordinate_host_mailbox import main; "
                   "raise SystemExit(main(sys.argv[2:], state_directory=sys.argv[1]))"]
        env.update(PYTHONPATH=str(ROOT / "deploy"), REASONBRAID_SERVER="http://127.0.0.1:9")
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()

        def intake(wanted, *, expected=0, pinned=binding, saved_alias=alias, destination=relative_queue):
            result = subprocess.run([*command, destination, wanted["message_id"], "--mailbox", saved_alias,
                                     "--mailbox-state-dir", state.relative_to(ROOT).as_posix(),
                                     "--binding", pinned, "--allow-role", allowed], cwd=ROOT, env=env,
                                    capture_output=True, text=True, timeout=20)
            require(result.returncode == expected, result.stderr or result.stdout)
            return json.loads(result.stdout) if expected == 0 else result.stderr

        try:
            wrong_binding = "0" * 64
            require(binding != wrong_binding
                    and "pinned binding" in intake(good, expected=2, pinned=wrong_binding) and not pages,
                    "An unverified binding reached the network")
            require("outside" in intake(forged, expected=2), "A claimed identity replaced the recorded sender")
            require("scheduling fields" in intake(spoofed, expected=2), "A body was allowed to supply a role")
            require("scheduling fields" in intake(ordinary, expected=2) and not (queue / DATABASE).exists(),
                    "An ordinary or refused message reached the queue")
            rebind.set()
            require("changed during inbox inspection" in intake(good, expected=2) and not (queue / DATABASE).exists(),
                    "A mailbox rebound during the inbox read still wrote the queue")
            state_file.write_text(original, encoding="utf-8")
            pages.clear()
            accepted = intake(good)
            require(pages == [None, "second"] and accepted["source_message"] == good["message_id"]
                    and accepted["request"]["role"] == allowed and accepted["request"]["grant_id"] is None
                    and accepted["request"]["pausable"] and not accepted["replayed"],
                    "The accepted request lost its exact source, sender, or terms")
            replay = intake(good)
            require(replay["replayed"] and replay["request"] == accepted["request"],
                    "Retry changed the immutable host request")
            require("different verified mailbox source" in intake(
                good, expected=2, pinned=alternate_binding, saved_alias=alternate_alias),
                "A second coordinator overwrote an accepted message's provenance")
            state_file.write_text(saved_state(origin, recipient, coordinator_tenant=f"ten_{uuid4()}"), encoding="utf-8")
            require("different verified mailbox source" in intake(good, expected=2),
                    "A changed tenant under the same binding overwrote the accepted mailbox source")
            state_file.write_text(original, encoding="utf-8")
            expected_source = [(good["message_id"], binding, recipient, tenant)]
            source_query = "SELECT message_id, mailbox_binding, coordinator_role, tenant_id FROM mailbox_requests"
            with queue_database(relative_queue, change=False) as db:
                retained = status(db, None, accepted["request"]["submitted_at"])
                source = db.execute(source_query).fetchall()
            require(retained == {"holder": None, "queue": [accepted["request"]]},
                    "Intake granted work or changed the number of queued requests")
            require([tuple(row) for row in source] == expected_source,
                    "Durable replay or conflicting intake changed the accepted mailbox source")

            request_id = accepted["request"]["request_id"]
            grant_id = str(uuid4())
            now = accepted["request"]["submitted_at"]
            with closing(sqlite3.connect(legacy / DATABASE)) as db, db:
                db.execute(TABLE)
                db.execute(f"CREATE UNIQUE INDEX one_held_grant ON requests((1)) WHERE {HELD}")
                db.execute("PRAGMA user_version = 1")
                db.execute("""
                    INSERT INTO requests (request_id, role, duration_seconds, peak_bytes, earliest_at, pausable,
                                          submitted_at, grant_id, granted_at, expected_end, admission)
                    VALUES (?, ?, ?, ?, 0, 1, ?, ?, ?, ?, '{}')
                """, (request_id, allowed, terms["duration_seconds"], terms["peak_bytes"], now,
                      grant_id, now, now + terms["duration_seconds"]))
            relative_legacy = legacy.relative_to(ROOT).as_posix()
            with queue_database(relative_legacy, change=False) as db:
                before_upgrade = status(db, None, now)
                require(db.execute("PRAGMA user_version").fetchone()[0] == 1,
                        "Read-only status migrated the older coordinator queue")
            backfill = intake(good, destination=relative_legacy)
            with queue_database(relative_legacy, change=False) as db:
                version = db.execute("PRAGMA user_version").fetchone()[0]
                upgraded = status(db, None, now)
                source = db.execute(source_query).fetchall()
            require(backfill["replayed"] and version == 2 and upgraded == before_upgrade
                    and upgraded["holder"]["grant_id"] == grant_id
                    and [tuple(row) for row in source] == expected_source,
                    "Migration or sourced replay changed the existing holder")
        finally:
            server.shutdown()
            thread.join(timeout=5)
    print("The rebuilt CLI retained exact mailbox provenance across conflicting intake, replay, and queue migration.")


if __name__ == "__main__":
    os.umask(0o077)
    probe(Path(mkdtemp(prefix="host-coordinator-mailbox.", dir=local_directory(ROOT, "target"))))
