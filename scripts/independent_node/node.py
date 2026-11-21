#!/usr/bin/env python3
"""A ReasonBraid agent node written from the published protocol alone (`PHASE-8.6.5.3`).

G8 asks that an implementation written without this repository's code can take
part. This is that exercise: a node in Python, standard library plus the
`openssl` command, built from the book (`docs/book/src/protocol.md`,
`docs/book/src/node-channel.md`) and the published schemas
(`crates/reasonbraid-server/schema/node-channel/`), and nothing else. It
imports nothing from the repository, and a check refuses it if it names a Rust
source path (`scripts/check_independent_node.py`). Every message it sends or
reads names, in a `# source:` comment, the page section or schema it follows.

⚠️ Stated plainly: it was written by the same hand that knows the code, so
"from the page alone" is a discipline, not an experiment with a stranger. Where
the page did not say enough, the gap is recorded (`PHASE-8.6.5.4`), not filled
from the code.

What it does: enrolls once with a one-time token; hand-shakes with the
certificate proof, signed by `openssl`; answers each work item it is handed with
a fixed text (it calls no model); gives up a work item it may not run; acks;
heartbeats; rotates its certificate when the page's rule says (or at once, with
`--rotate-now`) and hand-shakes again with the new one; and exits after a given
number of reports (answers or give-ups), once `--stay` seconds have passed.

Usage:
    python3 -B scripts/independent_node/node.py --server URL --node-id ID \\
        --token-id TOK --token-nonce NONCE --host-claim HOST --state-dir DIR \\
        [--answer TEXT] [--reports N] [--timeout SECONDS] [--rotate-now] [--stay SECONDS]
        [--crash-at after-dispatch|after-report]

Exit status: 0 after N reports were accepted; 2 on a timeout; 3 when the server
refused a report or a request.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
import uuid
from datetime import datetime
from pathlib import Path

# source: protocol.md, "The two protocols" — the node channel is at version 8.
CHANNEL_VERSION = 8
# source: node-channel.md, "Authentication", step 5 — a node heartbeats every ~15 s.
HEARTBEAT_SECONDS = 15
# source: node-channel.md, "Cached decisions" — a cached allow stands for at most
# 60 s from `decided_at`.
FRESHNESS_SECONDS = 60
# source: node-channel.md, "Authentication", step 3 — the node rotates when less
# than half the leaf's lifetime remains (300 s of a 10-minute leaf).
ROTATE_REMAINING_SECONDS = 300


def rotation_due(cert_expires_at: str, server_time: datetime) -> bool:
    """source: node-channel.md, "Authentication", step 3 — rotate when less than
    half the leaf's lifetime remains, judged on the server's clock (the expiry
    is the server's, and `server_time` comes with each answer)."""
    return (server_instant(cert_expires_at) - server_time).total_seconds() < ROTATE_REMAINING_SECONDS


def decision_refusal(command: dict, epochs: dict, server_time: datetime) -> str | None:
    """Why a delivered command's cached admission decision does not allow a
    dispatch, or None when it does.

    source: node-channel.md, "Cached decisions" — evaluated at the dispatch
    boundary, before any provider contact: *Freshness* (at most 60 s from
    `decided_at`, compared on the server's clock, which `server_time` gives in the
    same response), *Revocation epoch* (the command's `revocation_epoch` must equal
    its OWN tenant's current one, from the latest `revocation_epochs`; a tenant no
    response has named has no reference), and *Fail closed* (no cached decision
    is a refusal). poll-response.schema.json, `ReplayCommand`, names the fields."""
    if command.get("authz_ref") is None or command.get("decided_at") is None:
        return "no cached admission decision: the command carries none"
    tenant = command["tenant_id"]
    if tenant not in epochs:
        return f"no revocation epoch reference for tenant `{tenant}`"
    if command.get("revocation_epoch") != epochs[tenant]:
        return (f"the cached admission decision is revoked: recorded epoch "
                f"{command.get('revocation_epoch')}, current epoch {epochs[tenant]}")
    age = (server_time - server_instant(command["decided_at"])).total_seconds()
    if age > FRESHNESS_SECONDS:
        return f"the cached admission decision is stale: decided {age:.0f} s ago"
    return None


class Refused(Exception):
    """The server refused a request or a report."""


def log(message: str) -> None:
    print(f"independent-node: {message}", file=sys.stderr, flush=True)


def post(server: str, path: str, body: dict) -> dict:
    """POST a JSON body and return the JSON answer.

    source: protocol.md, "Errors" — every refusal is a JSON body with a stable
    `code` and a human `message`; a program branches on `code`."""
    request = urllib.request.Request(
        server.rstrip("/") + path,
        data=json.dumps(body).encode("utf-8"),
        headers={"content-type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as error:
        text = error.read().decode("utf-8", errors="replace")
        try:
            refusal = json.loads(text)
            code, message = refusal.get("code"), refusal.get("message")
        except ValueError:
            code, message = None, text
        raise Refused(f"{path} answered {error.code} {code}: {message}") from None


def server_instant(text: str) -> datetime:
    """An RFC 3339 instant the server sent (the schemas' `date-time`). Fractional
    seconds past microseconds are dropped, which older Pythons cannot parse."""
    text = text.replace("Z", "+00:00")
    text = re.sub(r"(\.\d{6})\d+", r"\1", text)
    return datetime.fromisoformat(text)


class Node:
    def __init__(self, args: argparse.Namespace):
        self.args = args
        self.server = args.server
        self.node_id = args.node_id
        self.dir = Path(args.state_dir)
        self.dir.mkdir(parents=True, exist_ok=True)
        self.state_file = self.dir / "state.json"
        self.state = json.loads(self.state_file.read_text()) if self.state_file.exists() else {}
        self.state.setdefault("cursor", 0)
        self.state.setdefault("reported", [])
        # source: node-channel.md, "Reconnect and cursor resume" — the node is
        # authoritative for what it durably holds: each operation, its event, and
        # its attempt, written before the boundary it describes is crossed.
        self.state.setdefault("operations", {})
        self.token = ""
        self.epoch = 0
        self.serves = None
        self.last_heartbeat = 0.0
        self.reports = 0
        self.epochs: dict = {}
        self.started = time.monotonic()

    def save(self) -> None:
        tmp = self.state_file.with_suffix(".next")
        tmp.write_text(json.dumps(self.state, indent=1))
        os.replace(tmp, self.state_file)

    # --- enrollment -----------------------------------------------------------

    def enroll(self) -> None:
        """source: protocol.md, "Running a node", step 1, and node-channel.md,
        "Authentication", step 1 (the current versioned body); schemas
        `enroll-request.schema.json` and `enroll-response.schema.json`."""
        if self.state.get("cert_der"):
            return
        # source: enroll-request.schema.json — required: channel_version,
        # token_id, node_id, host_claim, nonce (the token's nonce).
        answer = post(self.server, "/v1/nodes/enroll", {
            "channel_version": CHANNEL_VERSION,
            "token_id": self.args.token_id,
            "node_id": self.node_id,
            "host_claim": self.args.host_claim,
            "nonce": self.args.token_nonce,
        })
        # source: enroll-response.schema.json — `cert_der` and `key_der` are
        # hex-encoded DER; protocol.md: the key is PKCS#8, ECDSA P-256.
        self.keep_identity(answer)
        log(f"enrolled {self.node_id}; certificate expires {answer['cert_expires_at']}")

    def keep_identity(self, answer: dict) -> None:
        """Write a certificate and its key to disk before they are used.
        source: node-channel.md, "Authentication", step 3 — "A rotated identity
        is written to disk before it is used", so a restart finds the current one."""
        next_key = self.dir / "key.der.next"
        next_key.write_bytes(bytes.fromhex(answer["key_der"]))
        os.chmod(next_key, 0o600)
        os.replace(next_key, self.dir / "key.der")
        self.state["cert_der"] = answer["cert_der"]
        self.state["cert_expires_at"] = answer["cert_expires_at"]
        self.save()

    def rotate(self) -> None:
        """source: protocol.md, "The certificate proof, to the byte" (Rotation:
        four fields, `cert_der` exactly as the request carries it);
        node-channel.md, "Authentication", step 3; schemas
        `rotate-request.schema.json` and `rotate-response.schema.json`."""
        nonce = str(uuid.uuid4())
        current = self.state["cert_der"]
        signed = self.coverage([
            ("channel_version", CHANNEL_VERSION),
            ("node_id", self.node_id),
            ("cert_der", current),
            ("nonce", nonce),
        ])
        answer = post(self.server, "/v1/nodes/rotate", {
            "channel_version": CHANNEL_VERSION,
            "node_id": self.node_id,
            "cert_der": current,
            "proof_signature": self.sign(signed),
            "nonce": nonce,
        })
        self.keep_identity(answer)
        log(f"rotated: new certificate {answer['cert_fingerprint'][:16]}…, "
            f"expires {answer['cert_expires_at']}")

    # --- the certificate proof ----------------------------------------------

    @staticmethod
    def coverage(fields: list[tuple[str, object]]) -> bytes:
        """The signed bytes. source: protocol.md, "The certificate proof, to the
        byte" — the fields as one JSON object, in the order given, no whitespace;
        `"` and `\\` escaped, control characters escaped, other characters
        (non-ASCII included) as UTF-8, `/` not escaped; plain integers."""
        return json.dumps(dict(fields), separators=(",", ":"), ensure_ascii=False).encode("utf-8")

    def sign(self, data: bytes) -> str:
        """source: protocol.md, "The certificate proof, to the byte" — ECDSA over
        P-256 with SHA-256, DER `ECDSA-Sig-Value`, lowercase hex."""
        done = subprocess.run(
            ["openssl", "dgst", "-sha256", "-sign", str(self.dir / "key.der"), "-keyform", "DER"],
            input=data, capture_output=True, check=False,
        )
        if done.returncode != 0:
            raise SystemExit(f"independent-node: openssl could not sign: {done.stderr.decode()}")
        return done.stdout.hex()

    # --- the channel ----------------------------------------------------------

    def handshake(self) -> dict:
        """source: protocol.md, "Running a node", step 2, and "The certificate
        proof, to the byte"; schemas `handshake-request.schema.json`,
        `handshake-response.schema.json`."""
        nonce = str(uuid.uuid4())  # source: protocol.md — "A UUID is enough."
        # source: node-channel.md, "Reconnect and cursor resume" — the node reports
        # what it durably holds: its operations not yet terminal, and the attempts
        # whose outcome it does not know (dispatched, with no completion recorded).
        # handshake-request.schema.json, `AmbiguousAttempt`: attempt_id, then
        # operation_id, the order protocol.md gives the signed bytes.
        operations = self.state["operations"]
        pending = sorted(op for op, entry in operations.items() if entry["state"] == "pending")
        ambiguous = [{"attempt_id": operations[op]["attempt_id"], "operation_id": op}
                     for op in pending if operations[op]["attempt"] == "dispatched"]
        signed = self.coverage([
            ("channel_version", CHANNEL_VERSION),
            ("node_id", self.node_id),
            ("last_acked_cursor", self.state["cursor"]),
            ("pending_operations", pending),
            ("ambiguous_attempts", ambiguous),
            ("nonce", nonce),
        ])
        # source: handshake-request.schema.json — required: channel_version,
        # node_id, last_acked_cursor, pending_operations, ambiguous_attempts,
        # cert_der, proof_signature, nonce.
        answer = post(self.server, "/v1/nodes/handshake", {
            "channel_version": CHANNEL_VERSION,
            "node_id": self.node_id,
            "last_acked_cursor": self.state["cursor"],
            "pending_operations": pending,
            "ambiguous_attempts": ambiguous,
            "cert_der": self.state["cert_der"],
            "proof_signature": self.sign(signed),
            "nonce": nonce,
        })
        # source: handshake-response.schema.json — the lease: `fencing_token`
        # and `lease_epoch`, carried by every later events, ack, poll, heartbeat.
        self.token, self.epoch = answer["fencing_token"], answer["lease_epoch"]
        # source: node-channel.md, "Rust worker8 and saved receipts" —
        # saved receipts need both the local and the advertised peer window.
        self.serves = answer.get("serves")
        if self.serves is not None:
            if (not isinstance(self.serves, dict)
                    or type(self.serves.get("min")) is not int
                    or type(self.serves.get("max")) is not int
                    or not 0 <= self.serves["min"] <= CHANNEL_VERSION
                    <= self.serves["max"] <= 4294967295):
                raise Refused("handshake returned an invalid supported-version range")
        # source: node-channel.md, "Cached decisions" — the node adopts the map
        # wholesale: a tenant the response does not name is dropped.
        self.epochs = dict(answer["revocation_epochs"])
        self.last_heartbeat = time.monotonic()
        log(f"hand-shook: lease epoch {self.epoch}, {len(answer['replay'])} command(s) replayed, "
            f"{len(pending)} pending operation(s), {len(ambiguous)} ambiguous attempt(s), "
            f"serves {answer.get('serves')}")
        self.recover(answer)
        return answer

    def recover(self, answer: dict) -> None:
        """Settle what a crash left unfinished. source: node-channel.md,
        "Reconnect and cursor resume" — `known_events` are this node's receipts
        for its pending operations, "so a result whose acknowledgement was lost is
        not re-sent"; `directives` answer each ambiguous attempt: `adjudicated`
        when the server holds this node's receipt for the operation's event,
        `needs_adjudication` otherwise, when the attempt stays `outcome_unknown`,
        "never silently retried". handshake-response.schema.json, `KnownEvent`
        and `Directive`."""
        operations = self.state["operations"]
        for known in answer["known_events"]:
            entry = operations.get(known["operation_id"])
            if entry and entry["state"] == "pending" and entry.get("event_id") == known["event_id"]:
                self.settled(known["operation_id"], "the server holds its receipt: not re-sent")
        for directive in answer["directives"]:
            op = next((op for op, e in operations.items()
                       if e.get("attempt_id") == directive["attempt_id"]), None)
            if op is None or operations[op]["state"] != "pending":
                continue
            if directive["action"] == "adjudicated":
                self.settled(op, f"its attempt is adjudicated: {directive['evidence']}")
                continue
            # source: node-channel.md, "The work a node is handed, and what it
            # reports" — with `allow_possible_duplicate` false, a node that does not
            # know whether an attempt reached the provider gives the work up with
            # `retry_requires_authorization`, naming the attempt
            # (work-report.schema.json, `work_dead_lettered.attempt_id`).
            entry = operations[op]
            if entry.get("payload"):
                # A terminal report already exists. Replay its first event below,
                # never replace it with another give-up on each reconnect.
                continue
            self.report({"kind": "work_dead_lettered", "command_id": entry["command_id"],
                         "reason": "retry_requires_authorization",
                         "attempt_id": entry["attempt_id"]}, operation=op)
        for op, entry in operations.items():
            if entry["state"] == "pending" and entry.get("payload"):
                # A report sent or about to be when the node stopped, and no receipt
                # came back: send the same event again. source: node-channel.md,
                # "Transport" — events are deduplicated per node by its own event id.
                self.send(op, entry)
                self.settled(op, "re-sent its report under the same event id")

    def settled(self, op: str, how: str) -> None:
        entry = self.state["operations"][op]
        entry["state"] = "done"
        if entry["command_id"] not in self.state["reported"]:
            self.state["reported"].append(entry["command_id"])
        self.reports += 1
        self.save()
        log(f"recovered {op} ({entry['command_id']}): {how}")

    def leased(self, extra: dict) -> dict:
        """The fields every fenced message carries. source: node-channel.md,
        "Authentication", step 4; the `fencing_token` and `lease_epoch` of
        `events-request`, `ack-request`, `poll-request`, `heartbeat-request`."""
        return {"channel_version": CHANNEL_VERSION, "node_id": self.node_id,
                "fencing_token": self.token, "lease_epoch": self.epoch, **extra}

    def heartbeat_if_due(self) -> None:
        if time.monotonic() - self.last_heartbeat < HEARTBEAT_SECONDS:
            return
        # source: node-channel.md, "Authentication", step 5;
        # heartbeat-request.schema.json.
        post(self.server, "/v1/nodes/heartbeat", self.leased({}))
        self.last_heartbeat = time.monotonic()
        log(f"heartbeat renewed the lease, {time.monotonic() - self.started:.0f} s in")

    def poll(self) -> dict:
        # source: protocol.md, "Running a node", step 3; poll-request.schema.json
        # and poll-response.schema.json (`commands`, `server_time`).
        answer = post(self.server, "/v1/nodes/poll", self.leased({"after_cursor": self.state["cursor"]}))
        # source: node-channel.md, "Cached decisions" — adopted wholesale, as above.
        self.epochs = dict(answer["revocation_epochs"])
        return answer

    def ack(self, cursor: int) -> None:
        # source: ack-request.schema.json — `ack_cursor`; node-channel.md,
        # "Delivery state": the acknowledgement records that the node holds it.
        post(self.server, "/v1/nodes/ack", self.leased({"ack_cursor": cursor}))
        self.state["cursor"] = max(self.state["cursor"], cursor)
        self.save()

    def report(self, payload: dict, operation: str | None = None) -> dict:
        """Save a give-up before HTTP, including one for an original ambiguous
        operation. source: node-channel.md, "Reconnect and cursor resume" —
        recovery re-emits the original durable event without repeating work."""
        op = operation or f"op_{uuid.uuid4()}"
        entry = self.state["operations"].setdefault(op, {
            "command_id": payload["command_id"], "state": "pending", "attempt": "none"})
        entry.update(event_id=f"evt_{uuid.uuid4()}", payload=payload,
                     channel_version=CHANNEL_VERSION)
        self.save()
        receipt = self.send(op, entry)
        how = ("its attempt's outcome is unknown: given up, retry_requires_authorization"
               if operation is not None else "its original give-up report was accepted")
        self.settled(op, how)
        return receipt

    def send(self, op: str, entry: dict) -> dict:
        """Send a work report in an event. source: node-channel.md, "The work a
        node is handed, and what it reports"; events-request.schema.json (the
        node's own `event_id` and `operation_id`), work-report.schema.json, and
        events-receipt.schema.json (`accepted`, `refused`)."""
        # source: node-journal.md, "Event identity and delivery context" — an
        # unknown saved context stays unknown; drain with its original writer
        # before upgrading. No payload/timestamp/current version can backfill it.
        version = entry.get("channel_version")
        if type(version) is not int:
            raise Refused("pending report has unknown channel context; retain it and drain "
                          "with its original compatible writer before upgrading")
        local = version in (CHANNEL_VERSION - 1, CHANNEL_VERSION)
        peer = (version == CHANNEL_VERSION if self.serves is None
                else self.serves["min"] <= version <= self.serves["max"])
        if not local or not peer:
            raise Refused(f"pending report channel {version} is outside the supported window")
        payload = entry["payload"]
        receipt = post(self.server, "/v1/nodes/events", self.leased({
            "channel_version": version,
            "event_id": entry["event_id"],
            "operation_id": op,
            "payload": payload,
        }))
        if (type(receipt.get("channel_version")) is not int
                or receipt["channel_version"] != version
                or type(receipt.get("accepted")) is not bool):
            raise Refused("report receipt does not match the original channel context")
        if receipt.get("refused"):
            raise Refused(f"the {payload['kind']} report for {payload['command_id']} was refused: "
                          f"{receipt['refused']}")
        return receipt

    def crash_if(self, point: str) -> None:
        """For the recovery suite: stop dead at a named point, as a kill would."""
        if self.args.crash_at == point:
            log(f"crashing at {point}")
            os._exit(70)

    # --- the work ---------------------------------------------------------------

    def handle(self, command: dict, server_time: datetime) -> None:
        """One replayed or polled command. source: poll-response.schema.json,
        `ReplayCommand`; node-channel.md, "The work a node is handed, and what it
        reports"; work-item.schema.json."""
        command_id, payload = command["command_id"], command["payload"]
        if command_id in self.state["reported"]:
            self.ack(command["cursor"])
            return
        # source: node-channel.md — a command's payload is a work item when the
        # server hands thread work; anything else is not this node's to answer.
        if not isinstance(payload, dict) or payload.get("kind") not in ("contribute", "revise"):
            log(f"{command_id} is not a work item; acknowledged and left alone")
            self.ack(command["cursor"])
            return
        # source: node-channel.md, "Cached decisions" (see `decision_refusal`).
        reason = decision_refusal(command, self.epochs, server_time)
        reservation = payload.get("reservation")
        # source: work-item.schema.json, `reservation` — a node contacts no
        # provider without one that is still held; null means the server refused
        # to reserve, and `reservation_reason` says why.
        if reason is None and reservation is None:
            reason = f"no reservation: {payload.get('reservation_reason') or 'none was given'}"
        elif reason is None and server_instant(reservation["expires_at"]) <= server_time:
            reason = "the reservation is no longer held"
        if reason is not None:
            # source: work-report.schema.json, `work_dead_lettered`.
            self.report({"kind": "work_dead_lettered", "command_id": command_id, "reason": reason})
            log(f"gave up {command_id}: {reason}")
        else:
            # The attempt is journaled as dispatched BEFORE the answer exists, so
            # a crash between the two leaves an attempt this node cannot vouch
            # for: it reports it as ambiguous at the next handshake.
            op = f"op_{uuid.uuid4()}"
            entry = {"command_id": command_id, "state": "pending",
                     "attempt_id": f"patt_{uuid.uuid4()}", "attempt": "dispatched"}
            self.state["operations"][op] = entry
            self.save()
            self.crash_if("after-dispatch")
            answer = self.args.answer or f"An answer from the independent node: {payload['objective']}"
            # source: work-report.schema.json, `work_result` — this node calls
            # no provider and measures nothing, so it sends no `usage`, which the
            # server charges at the reserved amount (node-channel.md).
            entry.update(attempt="completed", event_id=f"evt_{uuid.uuid4()}",
                         channel_version=CHANNEL_VERSION,
                         payload={"kind": "work_result", "command_id": command_id,
                                  "content": answer, "attempt_id": entry["attempt_id"]})
            self.save()
            self.send(op, entry)
            self.crash_if("after-report")
            entry["state"] = "done"
            self.reports += 1
            log(f"answered {command_id} ({payload['kind']})")
        if command_id not in self.state["reported"]:
            self.state["reported"].append(command_id)
        self.save()
        self.ack(command["cursor"])

    def run(self) -> int:
        self.enroll()
        hello = self.handshake()
        deadline = time.monotonic() + self.args.timeout
        commands, server_time = hello["replay"], server_instant(hello["server_time"])
        rotate_now = self.args.rotate_now
        while True:
            if rotate_now or rotation_due(self.state["cert_expires_at"], server_time):
                rotate_now = False
                self.rotate()
                # The new certificate is the identity from here: a fresh handshake
                # proves it (node-channel.md, "Authentication", step 4).
                hello = self.handshake()
                commands, server_time = hello["replay"], server_instant(hello["server_time"])
            for command in sorted(commands, key=lambda c: c["cursor"]):
                self.handle(command, server_time)
            stayed = time.monotonic() - self.started >= self.args.stay
            if self.reports >= self.args.reports and stayed:
                log(f"done: {self.reports} report(s) accepted, "
                    f"{time.monotonic() - self.started:.0f} s in")
                return 0
            if time.monotonic() > deadline:
                log(f"timed out with {self.reports} of {self.args.reports} report(s)")
                return 2
            time.sleep(0.5)
            self.heartbeat_if_due()
            polled = self.poll()
            commands, server_time = polled["commands"], server_instant(polled["server_time"])


def self_test() -> int:
    """The cached-decision rule, on the cases "Cached decisions" names."""
    now = server_instant("2026-10-02T10:01:00Z")
    fresh = {"tenant_id": "ten_a", "authz_ref": "authz_1", "decided_at": "2026-10-02T10:00:30Z",
             "revocation_epoch": 3}
    cases = [
        ("a fresh, epoch-current decision dispatches", fresh, {"ten_a": 3}, None),
        ("no decision is fail-closed", {**fresh, "authz_ref": None}, {"ten_a": 3}, "no cached admission"),
        ("a tenant no response named has no reference", fresh, {"ten_b": 3}, "no revocation epoch reference"),
        ("an epoch moved by a revocation", fresh, {"ten_a": 4}, "recorded epoch 3, current epoch 4"),
        ("another tenant's epoch is not this one's", fresh, {"ten_a": 3, "ten_b": 9}, None),
        ("older than 60 s by the server's clock", {**fresh, "decided_at": "2026-10-02T09:59:59Z"},
         {"ten_a": 3}, "stale: decided 61 s ago"),
        ("exactly 60 s still stands", {**fresh, "decided_at": "2026-10-02T10:00:00Z"}, {"ten_a": 3}, None),
    ]
    failed = 0
    for label, expires, due in [("301 s left is not due", "2026-10-02T10:06:01Z", False),
                                ("299 s left is due", "2026-10-02T10:05:59Z", True)]:
        if rotation_due(expires, now) != due:
            failed += 1
            print(f"self-test FAILED: rotation: {label}", file=sys.stderr)
    for label, command, epochs, expected in cases:
        got = decision_refusal(command, epochs, now)
        if (got is None) != (expected is None) or (expected and expected not in got):
            failed += 1
            print(f"self-test FAILED: {label}: expected {expected!r}, got {got!r}", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases) + 2} cases pass")
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--server", required=True)
    parser.add_argument("--node-id", required=True)
    parser.add_argument("--token-id", required=True)
    parser.add_argument("--token-nonce", required=True)
    parser.add_argument("--host-claim", required=True)
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--answer")
    parser.add_argument("--reports", type=int, default=1)
    parser.add_argument("--timeout", type=float, default=60.0)
    parser.add_argument("--rotate-now", action="store_true")
    parser.add_argument("--crash-at", choices=["after-dispatch", "after-report"])
    parser.add_argument("--stay", type=float, default=0.0)
    args = parser.parse_args(argv)
    try:
        return Node(args).run()
    except Refused as refusal:
        log(str(refusal))
        return 3


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
