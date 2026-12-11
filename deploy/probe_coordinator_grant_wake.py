"""Fixture mailbox exchange for a real coordinator notice and native receiver."""

import json
import subprocess
import sys
from urllib.parse import urlsplit
from uuid import uuid4

from coordinate_host_mailbox import GRANT_TYPE, REQUEST_TYPE
from probe_codex_mailbox_wake import ROOT, require, timestamp


class CoordinatorExchange:
    def __init__(self, receiver, coordinator, tenant):
        self.receiver = receiver
        self.coordinator = coordinator
        self.tenant = tenant
        self.request = None
        self.notice = None
        self.notice_payload = None
        self.notice_attempts = 0

    def handle(self, handler, arrive):
        principal = handler.headers.get("x-reasonbraid-principal")
        path = urlsplit(handler.path).path
        if handler.command == "GET" and principal == self.coordinator and path == "/v1/messages":
            handler.write_json({"messages": [self.request] if self.request is not None else [], "next": None})
            return True
        if handler.command != "POST" or principal not in (self.receiver, self.coordinator):
            return False
        if (principal == self.coordinator and self.request is not None
                and path == f"/v1/messages/{self.request['message_id']}/ack"):
            message_id = self.request["message_id"]
            self.request = None
            handler.write_json({"message_id": message_id, "state": "acknowledged",
                                "acknowledged_at": timestamp(), "replayed": False})
            return True
        if path != "/v1/messages":
            return False
        terms = json.loads(handler.rfile.read(int(handler.headers["Content-Length"])))
        recipient = self.coordinator if principal == self.receiver else self.receiver
        if terms["recipient_role"] != recipient or terms["kind"] != "other":
            handler.send_error(403)
            return True
        receipt = {"sender_id": principal, "recipient_role": recipient, "kind": "other",
                   "reply_to": None, "replayed": False}
        if principal == self.receiver:
            if self.request is not None:
                handler.send_error(409)
                return True
            receipt["message_id"] = f"msg_{uuid4().hex}"
            self.request = {**receipt, "body": terms["body"], "created_at": timestamp()}
            handler.write_json(receipt, status=201)
            return True
        self.notice_attempts += 1
        if self.notice is None:
            receipt["message_id"] = arrive(kind="other", body=terms["body"])
            self.notice, self.notice_payload = receipt, terms
            handler.send_error(503)
        elif terms == self.notice_payload:
            handler.write_json({**self.notice, "replayed": True})
        else:
            handler.send_error(409)
        return True

    def issue(self, work, rb, origin, env, peer_cli):
        private, queue = work / "coordinator", work / "coordinator-queue"
        private.mkdir(mode=0o700)
        queue.mkdir(mode=0o700)
        alias = "grant-wake-coordinator"
        state = private / "state.json"
        state.write_text(json.dumps({"version": 3, "principals": {
            alias: {"kind": "role", "id": self.coordinator, "tenant": self.tenant, "server": origin},
        }, "threads": {}}), encoding="utf-8")
        state.chmod(0o600)
        coordinator_env = dict(env, REASONBRAID_CLI_STATE=str(private))
        coordinator_env.pop("REASONBRAID_SERVER", None)
        queue_name = queue.relative_to(ROOT).as_posix()

        def run(*command, expected=0):
            child = subprocess.run(command, cwd=ROOT, env=coordinator_env, capture_output=True,
                                   text=True, timeout=15)
            require(child.returncode == expected, child.stderr or child.stdout)
            return json.loads(child.stdout) if expected == 0 else child.stderr

        receipt = json.loads(peer_cli("send", self.coordinator, json.dumps({
            "type": REQUEST_TYPE, "duration_seconds": 90, "peak_bytes": 64 * 1024**2,
        }), "--json"))
        binding = run(rb, "mailbox", "listener", "health", "--as", alias)["binding"]
        invoke = [sys.executable, "-B", "deploy/coordinate_host_mailbox.py", "--state-dir", queue_name,
                  "--mailbox", alias, "--mailbox-state-dir", private.relative_to(ROOT).as_posix(),
                  "--binding", binding, "--allow-role", self.receiver, "--rb-path", rb.relative_to(ROOT).as_posix()]
        accepted = run(*invoke, "--intake-once")
        require(accepted["accepted"] == [{"message_id": receipt["message_id"], "acknowledged": True, "replayed": False}],
                "The coordinator did not durably accept and acknowledge the exact peer request")
        run(sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", queue_name, "pressure", "--record")
        require("unconfirmed" in run(*invoke, "--schedule-once", expected=2) and self.notice_attempts == 1,
                "The first coordinator invocation did not retain the lost notice receipt")
        retried = run(*invoke, "--schedule-once")
        grant = retried["request"]
        body = json.loads(self.notice_payload["body"])
        require(retried["decision"] == "retry_notice" and retried["notice"]["replayed"]
                and retried["notice"]["notice_message"] == self.notice["message_id"]
                and body == {"type": GRANT_TYPE, "source_message": receipt["message_id"],
                             **{field: grant[field] for field in ("request_id", "grant_id", "granted_at", "expected_end")}}
                and self.notice_attempts == 2, "The restarted coordinator did not settle the same exact notice")
        require(run(*invoke, "--schedule-once")["decision"] == "held" and self.notice_attempts == 2,
                "The settled grant was sent again")
        return self.notice["message_id"]
