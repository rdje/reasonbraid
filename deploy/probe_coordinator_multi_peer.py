#!/usr/bin/env python3
"""Verify recurring host grants with real mailbox peers and controlled memory."""

import argparse
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import mkdtemp
import time
from types import SimpleNamespace
from uuid import UUID, uuid4

import coordinate_host as host
import coordinate_host_mailbox as dispatcher
from guard_startup_diagnostic import Memory
from probe_multi_peer_mailbox import RB, ROOT, Peer, empty_inbox, local_directory, local_service, require, wait_for
from probe_multi_peer_mailbox_link import relay
import run_host_grant as launcher


GIB = 1024**3
CAP = 86
BOOT = "reasonbraid test host"
SWAP = {"total_bytes": 4 * GIB, "available_bytes": 2 * GIB, "used_bytes": 2 * GIB}


class FixtureClock:
    def __init__(self, path):
        self.path = path

    def read(self):
        return json.loads(self.path.read_text())

    def set(self, now, *, used=19 * GIB, level=1):
        replacement = self.path.with_suffix(".next")
        replacement.write_text(json.dumps({"now": now, "used": used, "level": level}), encoding="utf-8")
        replacement.replace(self.path)

    def time(self):
        return self.read()["now"]

    def ticks(self):
        return self.time() * 10**9

    def memory(self):
        state = self.read()
        return Memory(24 * GIB, 24 * GIB - state["used"], BOOT, pressure_level=state["level"])

    @staticmethod
    def boot():
        return BOOT


def fixture_entry(mode, clock, argv):
    sensors = {"read_memory": clock.memory, "read_boot": clock.boot, "ticks": clock.ticks}
    if mode == "dispatch":
        dispatcher.time = SimpleNamespace(time=clock.time, monotonic=time.monotonic, sleep=time.sleep)
        dispatcher.DISPATCH_POLL_SECONDS = 0.15
        return dispatcher.main(argv, **sensors)
    if mode == "launch":
        return launcher.main(argv, clock=clock.time, **sensors)
    return host.main(argv, clock=clock.time, read_swap=lambda: {"usage": SWAP, "paging": None}, **sensors)


@dataclass(frozen=True)
class Request:
    peer: Peer
    message_id: str
    body: str

    @property
    def id(self):
        return str(UUID(self.message_id[4:]))


class Trial:
    def __init__(self, work, onboarding, peers):
        self.work = work
        self.queue = work / "queue"
        self.queue.mkdir(mode=0o700)
        self.queue_name = self.queue.relative_to(ROOT).as_posix()
        self.clock = FixtureClock(work / "sample.json")
        self.now = int(time.time())
        self.clock.set(self.now, level=2)
        state = work / "coordinator-cli"
        self.env = {**os.environ, "REASONBRAID_CLI_STATE": state.relative_to(ROOT).as_posix(),
                    "NO_PROXY": "127.0.0.1,localhost"}
        self.env.pop("REASONBRAID_SERVER", None)
        self.alias = "capacity-coordinator"
        self.rb("connect", onboarding, "--enroll", self.alias, "--save-only")
        record = json.loads((state / "state.json").read_text())["principals"][self.alias]
        self.role_id = record["id"]
        binding = json.loads(self.rb("listener", "health", "--as", self.alias))["binding"]
        self.options = ["--mailbox", self.alias, "--mailbox-state-dir", state.relative_to(ROOT).as_posix(),
                        "--binding", binding, "--rb-path", RB.relative_to(ROOT).as_posix(),
                        "--max-used-percent", str(CAP)]
        for peer in peers:
            self.options.extend(("--allow-role", peer.role_id))

    def command(self, argv):
        result = subprocess.run(argv, cwd=ROOT, env=self.env, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=15)
        require(result.returncode == 0, result.stderr.strip() or result.stdout.strip())
        return result.stdout

    def rb(self, *args):
        return self.command([RB, "mailbox", *args])

    def fixture_command(self, mode, *args):
        return [sys.executable, "-B", str(Path(__file__).resolve()), "--controlled", mode,
                str(self.clock.path), "--state-dir", self.queue_name, *args]

    def pressure(self):
        return json.loads(self.command(self.fixture_command("host", "pressure", "--record", "--max-used-percent", str(CAP))))

    def snapshot(self):
        return json.loads(self.command(self.fixture_command("host", "status")))

    def send(self, peer, *, peak=GIB, duration=1200, shared=True):
        return self.post(peer, {"type": dispatcher.REQUEST_TYPE, "peak_bytes": peak,
                                "duration_seconds": duration, "shared": shared, "pausable": True})

    def post(self, peer, terms):
        body = json.dumps(terms)
        key = f"capacity-trial-{uuid4().hex}"
        command = ("send", self.role_id, body, "--as", peer.name, "--kind", "other",
                   "--idempotency-key", key, "--json")
        original = json.loads(peer.mailbox(*command))
        replay = json.loads(peer.mailbox(*command))
        require(replay["replayed"] and replay["message_id"] == original["message_id"],
                "The peer request lost its original send identity")
        return Request(peer, original["message_id"], body)

    def intake(self, request):
        def accepted():
            return any(row["request_id"] == request.id for row in self.snapshot()["queue"])

        wait_for(accepted, f"the real coordinator to accept {request.peer.name}'s exact request")

    def sent_receipt(self, message):
        peer = message.peer
        sent = json.loads(peer.mailbox("sent", "--as", peer.name, "--json"))
        row, = (row for row in sent["messages"] if row["message_id"] == message.message_id)
        return row

    def acknowledged(self, message):
        wait_for(lambda: self.sent_receipt(message).get("acknowledged_at"),
                 f"the coordinator to acknowledge {message.message_id}")
        return self.archive(message)

    def archive(self, message):
        archived = json.loads(self.rb("read-acknowledged", message.message_id, "--as", self.alias, "--json"))
        require(archived["message_id"] == message.message_id and archived["body"] == message.body,
                "The coordinator archive changed the original peer message")
        return archived

    def query_status(self, request):
        return self.post(request.peer, {"type": dispatcher.STATUS_QUERY_TYPE, "source_message": request.message_id})

    def receive_status(self, request, query, state):
        peer = request.peer

        def received():
            pending = json.loads(peer.mailbox("inbox", "--as", peer.name, "--json"))["messages"]
            return pending if pending else None

        notice, = wait_for(received, f"the original {peer.name} request status response")
        body = json.loads(notice["body"])
        require(notice["sender_id"] == self.role_id and body["type"] == dispatcher.STATUS_RESULT_TYPE
                and body["query_message"] == query.message_id and body["source_message"] == request.message_id
                and body["request_id"] == request.id and body["state"] == state,
                "The peer received a different request snapshot")
        return notice["message_id"], body

    def finish_status(self, query, notice):
        self.acknowledged(query)
        query.peer.mailbox("ack", notice, "--as", query.peer.name)
        empty_inbox(query.peer)

    def request_status(self, request, state):
        query = self.query_status(request)
        notice, body = self.receive_status(request, query, state)
        self.finish_status(query, notice)
        return body

    @contextmanager
    def watch(self, label):
        command = self.fixture_command("dispatch", "--watch", *self.options)
        log = self.work / f"{label}.log"
        with log.open("wb") as output, subprocess.Popen(
            command, cwd=ROOT, env=self.env, stdin=subprocess.DEVNULL, stdout=output, stderr=subprocess.STDOUT,
        ) as child:
            self.dispatch_log = log
            try:
                yield child
            finally:
                was_running = child.poll() is None
                if was_running:
                    child.terminate()
                try:
                    code = child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
                    raise
                if sys.exc_info()[0] is None:
                    require(was_running and code == 0,
                            f"The fixture dispatcher did not stop cleanly. See {log.relative_to(ROOT)}")

    def frames(self):
        for line in self.dispatch_log.read_text().splitlines(keepends=True):
            if line.startswith("{") and line.endswith("\n"):
                yield json.loads(line)

    def status(self, child, description, matches, *, transition=False):
        def observed():
            require(child.poll() is None, f"The fixture dispatcher exited before {description}")
            if transition:
                # The next recurring pass can replace a grant or release
                # transition in the live status before the observer polls.
                for frame in self.frames():
                    if frame["evaluated_at"] == self.clock.time() and matches(frame["scheduling"]):
                        return frame["scheduling"]
            state = dispatcher.dispatch_status(self.queue_name, self.clock.boot, self.clock.ticks)
            report = state["observation"]
            if (state["writer_active"] and state["fresh"] and report["pid"] == child.pid
                    and report["evaluated_at"] == self.clock.time() and matches(report["scheduling"])):
                return report["scheduling"]
            return None

        return wait_for(observed, description, timeout=15)

    def hold(self, child, reason, *, state=None, empty=True):
        report = self.status(child, reason, lambda row: row.get("reason") == reason)
        monitor = report["capacity"]["monitor"]
        require(monitor.get("state") == state and monitor["swap"]["usage"] == SWAP,
                "The dispatcher lost the controlled pressure or swap observation")
        if empty:
            require(not self.snapshot()["holders"], "The dispatcher granted while capacity was held")
        return report

    def observe_grant(self, child, request, *, overlap=None):
        report = self.status(child, f"the exact grant for {request.peer.name}",
                             lambda row: row["decision"] == "granted" and row.get("request_id") == request.id,
                             transition=True)
        monitor = report["capacity"]["monitor"]
        admission = report["capacity"]["admission"]
        require(monitor["fresh"] and monitor["swap"]["usage"] == SWAP
                and admission["pressure_level"] == 1 and admission["max_used_percent"] == CAP
                and 100 * admission["projected_used_bytes"] <= CAP * admission["total_bytes"],
                "The grant exceeded the measured physical cap or lost its swap evidence")
        band = report.get("managed_overlap")
        require((band is None) if overlap is None else band is not None and band["basis"] == overlap,
                "The grant used an unexpected reservation policy")
        return report

    def grant_notice(self, request, grant_id, notice_message):
        messages = json.loads(request.peer.mailbox("inbox", "--as", request.peer.name, "--json"))["messages"]
        notice, = messages
        body = json.loads(notice["body"])
        require(notice["message_id"] == notice_message and body["type"] == dispatcher.GRANT_TYPE
                and body["source_message"] == request.message_id and body["grant_id"] == grant_id
                and body["request_id"] == request.id, "The peer received a different or duplicate grant notice")
        return notice

    def acknowledge_grant(self, request, notice_message):
        request.peer.mailbox("ack", notice_message, "--as", request.peer.name)
        empty_inbox(request.peer)

    def grant(self, child, request, *, overlap=None):
        report = self.observe_grant(child, request, overlap=overlap)
        self.grant_notice(request, report["grant_id"], report["notice_message"])
        self.acknowledge_grant(request, report["notice_message"])
        return report

    def release(self, child, grant):
        run = json.loads(self.command(self.fixture_command("launch", grant["grant_id"], "--", "/usr/bin/true")))
        departure = run["departure"]
        require(departure["exit_code"] == 0, "The trusted test workload did not depart normally")
        released = self.status(child, "the release of the original grant",
                               lambda row: row["decision"] == "released_completed" and row.get("grant_id") == grant["grant_id"],
                               transition=True)
        require(released["recovery"] == departure, "The dispatcher did not consume the exact workload departure")

    def verify_requests(self, requests, grants):
        require(len({report["grant_id"] for report in grants}) == len(requests)
                and len({report["notice_message"] for report in grants}) == len(requests),
                "The trial reused a grant or notice across requests")
        for request in requests:
            self.archive(request)
        final = self.snapshot()
        require(not final["holders"] and not final["queue"], "The final queue still held a grant or request")


@contextmanager
def enrolled_trial(*names):
    os.umask(0o077)
    work = Path(mkdtemp(prefix="mc-", dir=local_directory(ROOT, "target")))
    print(f"Isolated recurring grant trial: {work.relative_to(ROOT)}", flush=True)
    with local_service(work) as service, relay(service.onboarding) as (onboarding, link), ExitStack() as listeners:
        peers = [Peer(work, name, service.onboarding) for name in names]
        registrations = []
        for peer in peers:
            listeners.callback(peer.stop)
            peer.mailbox("listener", "start", "--as", peer.name)
            registrations.append(wait_for(peer.ready, f"the {peer.name} fixture listener to become ready"))
        trial = Trial(work, onboarding, peers)
        trial.pressure()
        yield trial, service, link, peers, registrations


def exercise():
    with enrolled_trial("capacity-large", "capacity-first", "capacity-second") as (
        trial, _, link, peers, registrations,
    ):
        large, first, second = peers
        with trial.watch("dispatcher-before-restart") as worker:
            protected = trial.send(large, peak=3 * GIB, shared=False)
            trial.intake(protected)
            link.hold_send_replies(large.role_id)
            query = trial.query_status(protected)
            lost = wait_for(link.lost_receipt, "the relay to withhold the committed request status reply")
            notice, queued = trial.receive_status(protected, query, "ready")
            require(notice == lost["message_id"] and queued["grant_id"] is None and queued["protected_since"] is None
                    and trial.sent_receipt(query).get("acknowledged_at") is None,
                    "The unconfirmed status response changed or acknowledged the original query")
            cancelled = trial.send(first)
            trial.intake(cancelled)
            withdrawal = trial.post(first, {"type": dispatcher.WITHDRAW_TYPE, "source_message": cancelled.message_id})
            trial.acknowledged(withdrawal)
            withdrawn = trial.request_status(cancelled, "cancelled")
            require(withdrawn["cancelled_at"] is not None and withdrawn["grant_id"] is None,
                    "The original queued request was not durably withdrawn")
            short = trial.send(first, duration=120)
            trial.intake(short)
            waiting = trial.send(second, duration=1200)
            trial.intake(waiting)
            trial.hold(worker, "monitor_unsafe", state="native_pressure")
            fresh_at = trial.now + host.PRESSURE_MAX_GAP_SECONDS + 1
            trial.clock.set(fresh_at)
            stale = trial.hold(worker, "monitor_stale", state="native_pressure")
            require(not stale["capacity"]["monitor"]["fresh"], "An old pressure sample was treated as fresh")
            trial.pressure()
            short_grant = trial.grant(worker, short, overlap="measured_memory")
            trial.release(worker, short_grant)
            require(trial.sent_receipt(query).get("acknowledged_at") is None,
                    "The status query was acknowledged without a matching send receipt")

        prolonged_at = fresh_at + host.HEADROOM_BACKFILL_SECONDS + 1
        trial.clock.set(prolonged_at)
        link.restore_send_replies()
        with trial.watch("dispatcher-after-restart") as worker:
            trial.hold(worker, "monitor_stale", state="within_budget")
            require(trial.receive_status(protected, query, "ready") == (notice, queued),
                    "The retry changed the first status snapshot or sent another response")
            trial.finish_status(query, notice)
            first_again = trial.send(first, duration=2100)
            trial.intake(first_again)
            second_again = trial.send(second, duration=900)
            trial.intake(second_again)
            require(trial.snapshot()["protection"]["request_id"] == protected.id,
                    "The dispatcher restart changed the original protected request")
            trial.pressure()
            waiting_grant = trial.grant(worker, waiting, overlap="measured_memory")
            trial.clock.set(prolonged_at + 1, level=2)
            trial.pressure()
            trial.hold(worker, "monitor_unsafe", state="native_pressure", empty=False)
            require([grant["grant_id"] for grant in trial.snapshot()["holders"]] == [waiting_grant["grant_id"]],
                    "Warning pressure admitted new work or discarded the held grant")
            trial.clock.set(prolonged_at + 2)
            trial.pressure()
            trial.release(worker, waiting_grant)
            repeat_grants = []
            for request in (first_again, second_again):
                admitted = trial.grant(worker, request, overlap="measured_memory")
                require(admitted["managed_overlap"]["prolonged_wait"],
                        "A long recurring grant did not use the prolonged-wait policy")
                repeat_grants.append(admitted)
                trial.release(worker, admitted)

            held = trial.status(worker, "the still-infeasible protected request",
                                lambda row: row["decision"] == "insufficient_headroom" and row.get("request_id") == protected.id)
            require(held["wait"]["reason"] == "measured_memory", "The protected wait lost its exact reason")
            trial.clock.set(prolonged_at + 3, used=17 * GIB)
            trial.pressure()
            large_grant = trial.grant(worker, protected)
            trial.release(worker, large_grant)
            completed = trial.request_status(protected, "released")
            require(completed["grant_id"] == large_grant["grant_id"] and completed["released_at"] is not None
                    and completed["grant_notice"] == large_grant["notice_message"],
                    "The peer status did not show the original verified release")
            trial.verify_requests((protected, short, waiting, first_again, second_again),
                                  (large_grant, short_grant, waiting_grant, *repeat_grants))
        require([peer.ready() for peer in peers] == registrations, "The grant trial replaced a peer's mailbox listener")
    print("Five exact grants and workload releases survived warning pressure, stale samples, existing swap and dispatcher restart.")
    print("Independently enrolled peers inspected queued, withdrawn and released requests through their saved mailboxes.")


def notice_recovery():
    with enrolled_trial("notice-original", "notice-sibling", "notice-constrained") as (
        trial, service, link, peers, registrations,
    ):
        original, sibling, constrained = peers
        with trial.watch("dispatcher-before-restart") as worker:
            first = trial.send(original)
            trial.intake(first)
            second = trial.send(sibling)
            trial.intake(second)
            third = trial.send(constrained, peak=2 * GIB)
            trial.intake(third)
            link.hold_send_replies(original.role_id)
            trial.clock.set(trial.now + 1, used=18 * GIB)
            trial.pressure()

            lost = wait_for(link.lost_receipt, "the relay to withhold the original committed grant receipt")
            failure = trial.status(worker, "an unconfirmed grant notice",
                                   lambda row: row.get("unconfirmed_notice_grant") is not None, transition=True)
            first_id = failure["unconfirmed_notice_grant"]
            notice_id = lost["message_id"]
            first_notice = trial.grant_notice(first, first_id, notice_id)
            sibling_grant = trial.grant(worker, second)
            require(sibling_grant["capacity"]["admission"]["reserved_peak_bytes"] == GIB,
                    "The sibling grant did not charge the first peer's unconfirmed reservation")
            trial.release(worker, sibling_grant)
            archived = ("read-acknowledged", sibling_grant["notice_message"], "--as", sibling.name, "--json")
            sibling_receipt = json.loads(sibling.mailbox(*archived))
            blocked = trial.status(worker, "the third peer's measured headroom hold",
                                   lambda row: row["decision"] == "insufficient_headroom" and row.get("request_id") == third.id)
            admission = blocked["capacity"]["admission"]
            require(admission["reserved_peak_bytes"] == GIB
                    and 100 * admission["projected_used_bytes"] > CAP * admission["total_bytes"],
                    "The third peer did not wait for the remaining physical headroom")
            pending = trial.snapshot()
            require([row["grant_id"] for row in pending["holders"]] == [first_id]
                    and [row["request_id"] for row in pending["queue"]] == [third.id],
                    "The unconfirmed reservation changed or let the over-capacity peer through")

            service.stop()
            trial.status(worker, "the recurring dispatcher to observe its server outage",
                         lambda row: row.get("reason") == "inbox_unavailable")
            wait_for(lambda: all(peer.reconnecting(registration) for peer, registration in zip(peers, registrations)),
                     "the three original subscriptions to observe the service outage")

        service.start()
        wait_for(lambda: [peer.ready() for peer in peers] == registrations,
                 "the three original subscriptions to reconnect after restart")
        require(trial.grant_notice(first, first_id, notice_id) == first_notice,
                "The PostgreSQL restart changed the pending original grant notice")
        require(json.loads(sibling.mailbox(*archived)) == sibling_receipt,
                "The PostgreSQL restart changed the acknowledged sibling grant")
        link.restore_send_replies()
        with trial.watch("dispatcher-after-restart") as worker:
            confirmed = trial.status(worker, "confirmation of the original committed grant notice",
                                     lambda row: row["decision"] == "retry_notice" and row.get("grant_id") == first_id
                                     and row.get("notice_message") == notice_id, transition=True)
            require(trial.grant_notice(first, first_id, notice_id) == first_notice,
                    "The dispatcher sent a duplicate or changed grant notice after restart")
            trial.acknowledge_grant(first, notice_id)
            trial.release(worker, confirmed)
            third_grant = trial.grant(worker, third)
            trial.release(worker, third_grant)
            trial.verify_requests((first, second, third), (confirmed, sibling_grant, third_grant))
        require([peer.ready() for peer in peers] == registrations, "The grant recovery replaced a peer's listener")
    print("A lost grant receipt preserved its reservation while a sibling ran and released its grant.")
    print("The same grant and notice recovered after retained PostgreSQL and dispatcher restart, then the third peer ran.")


def main():
    if sys.argv[1:2] == ["--controlled"]:
        mode, sample, *argv = sys.argv[2:]
        require(mode in ("dispatch", "launch", "host"), "Unknown fixture operation")
        return fixture_entry(mode, FixtureClock(Path(sample)), argv)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--notice-restart", action="store_true", help="also recover an unconfirmed grant across restart")
    args = parser.parse_args()
    exercise()
    if args.notice_restart:
        notice_recovery()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
