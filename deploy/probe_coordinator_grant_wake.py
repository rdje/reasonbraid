"""Fixture mailbox exchange for a real coordinator notice and native receiver."""

import json
import subprocess
import sys
import time
from urllib.parse import urlsplit
from uuid import uuid4

from coordinate_host import DATABASE
from coordinate_host_mailbox import CHECK_IN_TYPE, GRANT_TYPE, REQUEST_TYPE
from probe_codex_mailbox_wake import ROOT, process, require, timestamp
from probe_pi_listener_exit import wait_for


class CoordinatorExchange:
    def __init__(self, receiver, coordinator, tenant):
        self.receiver = receiver
        self.coordinator = coordinator
        self.tenant = tenant
        self.request = None
        self.notice = None
        self.notice_payload = None
        self.notice_attempts = 0
        self.check_in_notice = None
        self.check_in_payload = None
        self.check_in_attempts = 0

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
        if json.loads(terms["body"]).get("type") == CHECK_IN_TYPE:
            self.check_in_attempts += 1
            if self.check_in_notice is None:
                receipt["message_id"] = arrive(kind="other", body=terms["body"])
                self.check_in_notice, self.check_in_payload = receipt, terms
                handler.send_error(503)
            elif terms == self.check_in_payload:
                handler.write_json({**self.check_in_notice, "replayed": True})
            else:
                handler.send_error(409)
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

    def issue(self, work, rb, origin, env, peer_cli, recipient_alias, *,
              end_state=None, watch_wake=False, check_in=False, ownership_registry=None):
        require(ownership_registry is None or not (end_state or watch_wake or check_in),
                "Cross-worktree observation expects a current grant and a shared registry")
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

        def run(*command, expected=0, command_env=coordinator_env):
            child = subprocess.run(command, cwd=ROOT, env=command_env, capture_output=True,
                                   text=True, timeout=15)
            require(child.returncode == expected, child.stderr or child.stdout)
            return json.loads(child.stdout) if expected == 0 else child.stderr

        duration = 20 if end_state == "overdue" else 90
        receipt = json.loads(peer_cli("send", self.coordinator, json.dumps({
            "type": REQUEST_TYPE, "duration_seconds": duration, "peak_bytes": 64 * 1024**2,
        }), "--json"))
        binding = run(rb, "mailbox", "listener", "health", "--as", alias)["binding"]
        coordinator = [sys.executable, "-B", "deploy/coordinate_host_mailbox.py", "--state-dir", queue_name]
        invoke = [*coordinator, "--mailbox", alias, "--mailbox-state-dir", private.relative_to(ROOT).as_posix(),
                  "--binding", binding, "--allow-role", self.receiver, "--rb-path", rb.relative_to(ROOT).as_posix()]
        accepted = run(*invoke, "--intake-once")
        require(accepted["accepted"] == [{"message_id": receipt["message_id"], "acknowledged": True, "replayed": False}],
                "The coordinator did not durably accept and acknowledge the exact peer request")
        host = [sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", queue_name]
        run(*host, "pressure", "--record")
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
        if ownership_registry is not None:
            command = [*invoke, "--watch", "--ownership-state-dir", ownership_registry]
            with process(command, coordinator_env, work / "dispatcher-registry-wake.log") as child:
                def published_grant():
                    status = run(*coordinator, "--status")
                    report = status.get("observation")
                    if not status["writer_active"] or not status["fresh"] or report is None or report["pid"] != child.pid:
                        return None
                    return next((row for row in report["grant_wake_observations"].get("grants", ())
                                 if row["grant_id"] == grant["grant_id"] and row["wake"]["state"] == "observed"), None)

                observed = wait_for(published_grant, "the owning worktree to publish the exact grant wake", timeout=22)
                child.terminate()
                require(child.wait(timeout=8) == 0, "The isolated registry dispatcher did not stop cleanly")
            require(observed["request_id"] == grant["request_id"] and observed["grant_state"] == "granted"
                    and observed["delivery"] == {"state": "confirmed", "notice_message": self.notice["message_id"]}
                    and self.notice_attempts == 2, "The registry observation lost or resent the confirmed grant")
            return observed, None
        if end_state == "released":
            released = run(*host, "release", grant["grant_id"])
            require(released["request"]["state"] == "released" and not released["replayed"],
                    "The paused recipient's grant was not freshly released")
        elif end_state == "overdue":
            time.sleep(max(0, grant["expected_end"] - time.time()) + 0.1)
        recipient_state = (ROOT / env["REASONBRAID_CLI_STATE"]).relative_to(ROOT).as_posix()
        recipient_binding = json.loads(peer_cli("listener", "health"))["binding"]
        recipient = ["--recipient-mailbox", recipient_alias, "--recipient-state-dir", recipient_state,
                     "--recipient-binding", recipient_binding]
        before = (queue / DATABASE).read_bytes()
        observed = run(*invoke, "--inspect-grant-wake", grant["grant_id"], *recipient)
        refused = run(*invoke, "--inspect-grant-wake", grant["grant_id"], "--recipient-mailbox", alias,
                      "--recipient-state-dir", private.relative_to(ROOT).as_posix(),
                      "--recipient-binding", binding, expected=2)
        other_origin = work / "recipient-other-origin"
        other_origin.mkdir(mode=0o700)
        other_state = other_origin / "state.json"
        other_state.write_text(json.dumps({"version": 3, "principals": {
            recipient_alias: {"kind": "role", "id": self.receiver, "tenant": self.tenant, "server": "http://127.0.0.1:9"},
        }, "threads": {}}), encoding="utf-8")
        other_state.chmod(0o600)
        other_env = dict(coordinator_env, REASONBRAID_CLI_STATE=str(other_origin))
        other_binding = run(rb, "mailbox", "listener", "health", "--as", recipient_alias,
                            command_env=other_env)["binding"]
        refused_origin = run(*invoke, "--inspect-grant-wake", grant["grant_id"], "--recipient-mailbox", recipient_alias,
                             "--recipient-state-dir", other_origin.relative_to(ROOT).as_posix(),
                             "--recipient-binding", other_binding, expected=2)
        require(observed["grant_id"] == grant["grant_id"] and observed["request_id"] == grant["request_id"]
                and observed["grant_state"] == (end_state or "granted") and observed["delivery"] == {
                    "state": "confirmed", "notice_message": self.notice["message_id"],
                } and all("does not match the exact grant holder" in error for error in (refused, refused_origin))
                and (queue / DATABASE).read_bytes() == before and self.notice_attempts == 2,
                "The grant wake diagnostic changed the queue or lost exact recipient and delivery scope")
        if watch_wake:
            expected = {"state": "observed", **{field: value for field, value in observed.items() if field != "observed_at"}}
            require("wake inspection requires" in run(*invoke, "--watch", "--recipient-mailbox", "", expected=2),
                    "The dispatcher accepted an empty recipient mailbox without the other scope fields")

            def cycle_after(pid, tick, expected_wake):
                status = run(*coordinator, "--status")
                report = status["observation"]
                if (not status["writer_active"] or not status["fresh"] or report["pid"] != pid
                        or report["observed_tick"] <= tick):
                    return None
                require(report.get("grant_wake") == expected_wake,
                        "The dispatcher did not preserve the exact scope of its wake observation")
                return report

            def verify_cycles(options, expected_wake, cycles, log):
                with process([*invoke, "--watch", *options], coordinator_env, work / log) as child:
                    previous_tick = -1
                    for _ in range(cycles):
                        report = wait_for(lambda: cycle_after(child.pid, previous_tick, expected_wake),
                                          "a fresh dispatcher wake observation", timeout=15)
                        previous_tick = report["observed_tick"]
                    child.terminate()
                    require(child.wait(timeout=8) == 0, "The isolated dispatcher did not stop cleanly")

            verify_cycles(recipient, expected, 2, "dispatcher-wake.log")
            wrong_binding = ("1" if recipient_binding[0] == "0" else "0") + recipient_binding[1:]
            verify_cycles([*recipient[:-1], wrong_binding], {"state": "unavailable"}, 1, "dispatcher-unavailable.log")
            require(self.notice_attempts == 2 and (queue / DATABASE).read_bytes() == before,
                    "Recurring observation altered or resent the grant while the recipient was paused")

        def verify_check_in():
            grant_id = grant["grant_id"]
            deadline = timestamp(4)
            armed = run(*invoke, "--arm-grant-check-in", grant_id, "--check-in-at", deadline, *recipient)
            require(armed["grant_id"] == grant_id and armed["state"] == "armed" and self.check_in_attempts == 0,
                    "The due check-in could not be scoped to its exact native pair.")
            with process([*invoke, "--watch", *recipient], coordinator_env, work / "dispatcher-check-in.log") as child:
                def delivered():
                    status = run(*coordinator, "--status")
                    report = status["observation"]
                    if not status["writer_active"] or not status["fresh"] or report["pid"] != child.pid:
                        return None
                    check = report["grant_check_in"]
                    return check if check["state"] == "delivered" and check["grant_id"] == grant_id else None

                result = wait_for(delivered, "the current check-in to recover its first receipt", timeout=22)
                child.terminate()
                require(child.wait(timeout=8) == 0, "The due check-in dispatcher did not stop cleanly.")
            saved = run(*invoke, "--inspect-grant-check-in", grant_id, *recipient)
            notice_id = result["delivery_message_id"]
            require(saved == result and self.check_in_attempts == 2 and notice_id == self.check_in_notice["message_id"]
                    and self.notice_attempts == 2, "The check-in lost its idempotent delivery or resent the grant.")
            body = json.loads(self.check_in_payload["body"])
            require(body == {"type": CHECK_IN_TYPE, "grant_id": grant_id,
                             "grant_notice": self.notice["message_id"], "due_at": armed["due_at"],
                             "expires_at": grant["expected_end"]},
                    "The native check-in notice did not retain the exact grant and original receipt.")

            def verify_release():
                released = run(*host, "release", grant_id)
                require(released["request"]["state"] == "released", "The fixture failed to retire the grant.")
                closed = run(*invoke, "--inspect-grant-check-in", grant_id, *recipient)
                require(closed["state"] == "released" and closed["delivery_message_id"] == notice_id,
                        "Release lost the confirmed native check-in message.")
                verify_ended_launch(work, env, {**observed, "grant_state": "released"})

            return notice_id, verify_release

        return observed, verify_check_in if check_in else None


def verify_ended_launch(work, env, grant):
    queue = work / "coordinator-queue"
    marker = work / "late-workload-started"
    before = (queue / DATABASE).read_bytes()
    launcher = [sys.executable, "-B", "deploy/run_host_grant.py", "--state-dir",
                queue.relative_to(ROOT).as_posix(), grant["grant_id"], "--", "/usr/bin/touch",
                marker.relative_to(ROOT).as_posix()]
    result = subprocess.run(launcher, cwd=ROOT, env=env, capture_output=True, text=True, timeout=15)
    require(result.returncode == 0, f"The exact late launch check failed: {result.stderr}")
    held = json.loads(result.stdout)
    require(held["decision"] == "held" and held["reason"] == grant["grant_state"]
            and held["grant_id"] == grant["grant_id"] and held["request"]["request_id"] == grant["request_id"]
            and held["request"]["started_at"] is None and not marker.exists() and (queue / DATABASE).read_bytes() == before,
            f"The late launch did not preserve the exact {grant['grant_state']} grant: {held['decision']}")
