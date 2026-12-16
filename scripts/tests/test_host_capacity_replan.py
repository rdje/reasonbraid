"""Exercise replanning and bounded admission during a protected capacity hold."""

from contextlib import contextmanager, redirect_stderr, redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from uuid import UUID, uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "deploy"))
import coordinate_host as coordinator
import coordinate_host_mailbox as mailbox
from guard_startup_diagnostic import Memory
from mailbox_host_ownership import hold_mailbox_claim, open_ownership_store, publish_owned_wake, read_published_wake


GIB = 1024**3


class HostCapacityReplanTest(unittest.TestCase):
    def setUp(self):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        directory = tempfile.TemporaryDirectory(dir=target, prefix="host-withdraw-")
        self.addCleanup(directory.cleanup)
        self.state = str(Path(directory.name).relative_to(ROOT))
        self.owner = f"rol_{uuid4()}"
        self.peer = f"rol_{uuid4()}"
        self.other = f"rol_{uuid4()}"
        self.authority = {"binding": "a" * 64, "role_id": f"rol_{uuid4()}", "tenant_id": "fixture"}
        self.allowed = SimpleNamespace(allow_role=[self.owner, self.peer, self.other])
        self.acked = []

    def test_native_swap_reports_independent_usage_and_paging_counters(self):
        raw_usage = struct.pack("=QQQII", 3 * GIB, GIB, 2 * GIB, 16_384, 1)
        raw_paging = (b"Mach Virtual Memory Statistics: (page size of 16384 bytes)\n"
                      b"Pages free: 9007.\nPageouts: 3.\nSwapins: 10.\nSwapouts: 15.\n")
        usage = {"total_bytes": 3 * GIB, "available_bytes": GIB, "used_bytes": 2 * GIB}
        paging = {"page_size_bytes": 16_384, "pageouts_bytes": 3 * 16_384,
                  "swapins_bytes": 10 * 16_384, "swapouts_bytes": 15 * 16_384}
        sysctl = ["/usr/sbin/sysctl", "-b", "vm.swapusage"]
        vm_stat = ["/usr/bin/vm_stat"]
        with patch.object(coordinator.sys, "platform", "darwin"):
            for usage_result, paging_result, expected in (
                (raw_usage, raw_paging, {"usage": usage, "paging": paging}),
                (raw_usage[:-1], raw_paging, {"usage": None, "paging": paging}),
                (raw_usage, raw_paging + b"Swapouts: 16.\n", {"usage": usage, "paging": None}),
                (raw_usage, subprocess.TimeoutExpired(vm_stat, 1), {"usage": usage, "paging": None}),
            ):
                results = [result if isinstance(result, Exception) else subprocess.CompletedProcess(command, 0, result)
                           for command, result in ((sysctl, usage_result), (vm_stat, paging_result))]
                with self.subTest(expected=expected), patch.object(coordinator.subprocess, "run", side_effect=results) as run:
                    self.assertEqual(coordinator.native_swap(), expected)
                    self.assertEqual([call.args[0] for call in run.call_args_list], [sysctl, vm_stat])
        self.assertEqual(coordinator.parse_swap_usage(struct.pack("=QQQII", 0, 0, 0, 16_384, 1))["used_bytes"], 0)
        with self.assertRaises(ValueError):
            coordinator.parse_swap_usage(struct.pack("=QQQII", 5, 2, 4, 16_384, 1))

    def test_pressure_reports_swap_without_changing_physical_admission(self):
        def pressure(mode, seconds, swap, *, boot="first", pressure_level=1):
            now = 1000 + seconds
            observed = Memory(24 * GIB, 8 * GIB, "fixture", pressure_level=pressure_level)
            output = StringIO()
            with redirect_stdout(output):
                self.assertEqual(coordinator.main(["--state-dir", self.state, "pressure", *mode],
                                                  read_memory=lambda: observed, read_swap=lambda: swap,
                                                  clock=lambda: now, read_boot=lambda: boot,
                                                  ticks=lambda: seconds * 10**9), 0)
            return json.loads(output.getvalue())

        page = 16_384
        usage = {"total_bytes": 50 * GIB, "available_bytes": 0, "used_bytes": 50 * GIB}
        earlier = {"usage": usage, "paging": {"page_size_bytes": page, "pageouts_bytes": 2 * page,
                                             "swapins_bytes": 4 * page, "swapouts_bytes": 8 * page}}
        later = {**earlier, "paging": {**earlier["paging"], "swapins_bytes": 5 * page, "swapouts_bytes": 11 * page}}
        fresh = pressure([], 1, earlier)
        self.assertEqual((fresh["state"], fresh["swap"]), ("within_budget", earlier))
        self.assertEqual(fresh["remaining_budget_bytes"], 86 * 24 * GIB // 100 - 16 * GIB)
        self.assertIsNone(pressure(["--record"], 2, earlier)["swap"]["since_previous"])

        change = pressure(["--record"], 7, later, pressure_level=2)
        self.assertEqual(change["state"], "native_pressure")
        self.assertEqual(change["swap"]["since_previous"],
                         {"elapsed_ns": 5 * 10**9, "pageouts_bytes": 0, "swapins_bytes": page,
                          "swapouts_bytes": 3 * page})
        retained = pressure(["--last"], 8, None)
        self.assertTrue(retained["fresh"])
        self.assertEqual(retained["observation"]["swap"], change["swap"])

        flat = pressure(["--record"], 12, later, pressure_level=2)
        self.assertEqual(flat["unsafe_seconds"], 5)
        self.assertEqual(flat["swap"]["since_previous"]["swapouts_bytes"], 0)
        for seconds, sample, boot in ((17, earlier, "first"), (22, later, "second"),
                                      (38, later, "second"), (43, {"usage": usage, "paging": None}, "second"),
                                      (48, later, "second")):
            with self.subTest(seconds=seconds):
                self.assertIsNone(pressure(["--record"], seconds, sample, boot=boot)["swap"]["since_previous"])

    def test_scheduling_reports_physical_headroom_when_swap_is_in_use(self):
        source = self.request(self.peer, GIB)
        self.assertEqual(len(self.intake(source)["accepted"]), 1)
        now = int(time.time())
        boot = lambda: "fixture-boot"
        ticks = lambda: 10**9
        clock = lambda: now
        swap_usage = {"total_bytes": 4 * GIB, "used_bytes": 2 * GIB, "available_bytes": 2 * GIB}
        reading = Memory(24 * GIB, 5 * GIB, "fixture", pressure_level=1)

        with coordinator.queue_database(self.state, change=True) as db:
            sample = coordinator.sample_host_memory(lambda: reading, now, clock)
            report = coordinator.describe_pressure(db, 84, now, sample, swap={"usage": swap_usage, "paging": None})
            coordinator.record_pressure(db, report, now, boot, ticks, clock)

        @contextmanager
        def pinned(*_):
            yield "fixture", self.authority, {}, lambda: None

        def schedule(available, *, pressure_level=1, elapsed=0):
            observed = Memory(24 * GIB, available, "fixture", pressure_level=pressure_level)
            args = SimpleNamespace(allow_role=self.allowed.allow_role, max_used_percent=86)
            with (patch.object(mailbox, "pinned_mailbox", pinned),
                  patch.object(mailbox.time, "time", return_value=now + elapsed),
                  patch.object(mailbox, "send_grant", return_value=(f"msg_{uuid4().hex}", False)),
                  coordinator.pin_queue_identity() as (verify, scope)):
                decision = mailbox.schedule_once(args, self.state, lambda: observed, boot,
                                                 lambda: ticks() + elapsed * 10**9, verify, scope)
            return mailbox.describe_dispatch(decision)

        denied = schedule(4 * GIB)
        self.assertEqual(denied["decision"], "insufficient_headroom")
        self.assertEqual(self.request_state(source)[1], "ready")
        monitor = denied["capacity"]["monitor"]
        self.assertEqual((monitor["fresh"], monitor["state"], monitor["max_used_percent"]),
                         (True, "within_budget", 84))
        self.assertEqual(monitor["swap"]["usage"], swap_usage)
        admission = denied["capacity"]["admission"]
        self.assertEqual((admission["used_bytes"], admission["projected_used_bytes"]), (20 * GIB, 21 * GIB))
        self.assertNotIn("metric", admission)

        stale = schedule(5 * GIB, elapsed=coordinator.PRESSURE_MAX_GAP_SECONDS + 1)
        self.assertEqual(stale["reason"], "monitor_stale")
        self.assertFalse(stale["capacity"]["monitor"]["fresh"])
        self.assertNotIn("admission", stale["capacity"])
        unsafe = schedule(5 * GIB, pressure_level=2)
        self.assertEqual(unsafe["decision"], "memory_pressure")
        self.assertEqual(unsafe["capacity"]["admission"]["pressure_level"], 2)

        granted = schedule(5 * GIB)
        self.assertEqual(granted["decision"], "granted")
        self.assertEqual(granted["request_id"], denied["request_id"])
        self.assertEqual(granted["capacity"]["monitor"]["swap"]["usage"], swap_usage)
        self.assertEqual(self.request_state(source)[1], "granted")

    def test_dispatch_progress_with_an_unconfirmed_peer_notice(self):
        target = ROOT / "target"
        for label, shared, other_peak, expected in (
            ("compatible", True, 2 * GIB, "granted"),
            ("exclusive", False, 2 * GIB, "ready"),
            ("over_cap", True, 4 * GIB, "ready"),
            ("both_unconfirmed", True, 2 * GIB, "granted"),
            ("expired_legacy", True, 2 * GIB, "granted"),
        ):
            with (self.subTest(label=label),
                  tempfile.TemporaryDirectory(dir=target, prefix="host-notice-") as queue):
                self.state = str(Path(queue).relative_to(ROOT))
                first = self.request(self.owner, 2 * GIB, shared=shared)
                same_peer = self.request(self.owner, GIB)
                other = self.request(self.peer, other_peak)
                self.assertEqual(len(self.intake(first, same_peer, other)["accepted"]), 3)
                now = int(time.time())
                boot = lambda: "fixture-boot"
                ticks = lambda: 10**9
                clock = lambda: now
                reading = Memory(24 * GIB, 8 * GIB, "fixture", pressure_level=1)
                with coordinator.queue_database(self.state, change=True) as db:
                    if label == "expired_legacy":
                        legacy = coordinator.grant(db, 86, now, lambda: reading, clock)
                        self.assertEqual(legacy["decision"], "granted")
                        now = legacy["request"]["expected_end"]
                    sample = coordinator.sample_host_memory(lambda: reading, now, clock)
                    report = coordinator.describe_pressure(db, 86, now, sample)
                    coordinator.record_pressure(db, report, now, boot, ticks, clock)

                @contextmanager
                def pinned(*_):
                    yield "fixture", self.authority, {}, lambda: None

                submissions = []
                available = False

                def send(_executable, _authority, role, key, body, _env, _timeout):
                    submissions.append((role, key, body))
                    if not available and (role == self.owner or label == "both_unconfirmed"):
                        raise ValueError("fixture notice unavailable")
                    return f"msg_{uuid4().hex}", False

                def run(attempts):
                    frames = []
                    args = SimpleNamespace(allow_role=self.allowed.allow_role, max_used_percent=86,
                                           if_queue=None, automatic_peer_launch=False, mailbox="fixture",
                                           recipient_mailbox=None, ownership_state_dir=None)
                    with (patch.object(mailbox, "pinned_mailbox", pinned),
                          patch.object(mailbox, "intake_once", return_value={"next": None, "page_complete": True}),
                          patch.object(mailbox, "send_coordinator_message", side_effect=send),
                          patch.object(mailbox.time, "time", return_value=now),
                          patch.object(mailbox.time, "sleep"),
                          patch.object(mailbox, "publish_dispatch_status",
                                       side_effect=lambda _directory, _writer, frame: frames.append(frame)),
                          redirect_stdout(StringIO())):
                        mailbox.dispatch(args, self.state, lambda: reading, boot, ticks,
                                         lambda: len(frames) >= attempts)
                    return frames

                frames = run(4 if label == "both_unconfirmed" else 2)
                _, first_grant = self.request_snapshot(first)
                self.assertEqual(first_grant["state"], "granted")
                self.assertEqual(self.request_state(same_peer)[1], "ready")
                self.assertEqual(self.request_state(other)[1], expected)
                self.assertTrue(any(frame["scheduling"].get("unconfirmed_notice_grant") == first_grant["grant_id"]
                                    or frame["scheduling"].get("grant_id") == first_grant["grant_id"]
                                    for frame in frames))
                if label == "expired_legacy":
                    self.assertLessEqual(first_grant["expected_end"], now)
                    self.assertIsNone(first_grant["released_at"])
                    self.assertEqual([item[0] for item in submissions], [self.peer])
                    continue
                if label == "compatible":
                    other_notice = [item for item in submissions if item[0] == self.peer]
                    self.assertEqual(len(other_notice), 1)
                    self.assertEqual(other_notice[0][2]["source_message"], other["message_id"])
                if label == "both_unconfirmed":
                    self.assertEqual([item[0] for item in submissions],
                                     [self.owner, self.peer, self.peer, self.owner, self.peer])
                    second_retries = [item for item in submissions if item[0] == self.peer]
                    self.assertTrue(all(retry == second_retries[0] for retry in second_retries))
                available = True
                run(2 if label == "both_unconfirmed" else 1)
                retries = [item for item in submissions if item[0] == self.owner]
                self.assertGreaterEqual(len(retries), 3)
                self.assertTrue(all(retry == retries[0] for retry in retries))
                self.assertEqual(retries[0][1], f"host-grant-v1-{first_grant['grant_id']}")
                with coordinator.queue_database(self.state, change=False) as db:
                    granted_roles = {row["role"] for row in coordinator.held_grants(db)
                                     if mailbox.request_source(db, row)["notice_message_id"] is not None}
                self.assertEqual(granted_roles, {self.owner, self.peer} if expected == "granted" else {self.owner})

    @staticmethod
    def message(sender, body):
        return {"message_id": f"msg_{uuid4().hex}", "kind": "other", "sender_id": sender,
                "body": json.dumps(body)}

    def request(self, sender, peak, *, duration=240, shared=True):
        return self.message(sender, {"type": mailbox.REQUEST_TYPE, "duration_seconds": duration,
                                     "peak_bytes": peak, "shared": shared})

    def withdraw(self, sender, original):
        return self.message(sender, {"type": mailbox.WITHDRAW_TYPE, "source_message": original["message_id"]})

    def replan(self, sender, original, peak, *, previous=None, earliest=None):
        terms = {"type": mailbox.REPLAN_TYPE, "source_message": original["message_id"],
                 "duration_seconds": 180, "peak_bytes": peak, "shared": True}
        if previous is not None:
            terms["previous_revision"] = previous["message_id"]
        if earliest is not None:
            terms["earliest"] = earliest
        return self.message(sender, terms)

    def intake(self, *messages, on_ack=None, authority=None, read_session=None):
        @contextmanager
        def pinned(*_):
            yield "fixture", authority or self.authority, {}, lambda: None

        def acknowledge(_, __, message_id, ___, remaining):
            self.assertGreater(remaining, 0)
            if on_ack:
                on_ack(message_id)
            self.acked.append(message_id)
            return True

        page = {"messages": list(messages), "next": None}
        with (patch.object(mailbox, "pinned_mailbox", pinned),
              patch.object(mailbox, "read_inbox_page", return_value=page),
              patch.object(mailbox, "acknowledge_message", acknowledge),
              coordinator.pin_queue_identity() as (verify, _)):
            return mailbox.intake_once(self.allowed, self.state, None, verify, read_session=read_session)

    def request_state(self, original):
        turn, request = self.request_snapshot(original)
        return turn, request["state"]

    def request_snapshot(self, original):
        with coordinator.queue_database(self.state, change=False) as db:
            return coordinator.saved_turn(db), mailbox.saved_intake(
                db, original["message_id"], self.authority, self.allowed.allow_role,
            )["request"]

    def grant(self, *, available, managed_overlap=False, pressure=1, now=None):
        now = int(time.time()) if now is None else now
        with coordinator.queue_database(self.state, change=True) as db:
            return coordinator.grant(db, 86, now,
                                     lambda: Memory(24 * GIB, available, "fixture", pressure_level=pressure),
                                     lambda: now, managed_overlap=managed_overlap, managed_execution=True)

    def test_exact_owner_withdrawal_clears_the_protected_turn_before_ack(self):
        original, smaller = self.request(self.owner, 6 * GIB), self.request(self.peer, 2 * GIB)
        self.assertEqual(len(self.intake(original, smaller)["accepted"]), 2)
        held = self.grant(available=6 * GIB)
        self.assertEqual(held["decision"], "insufficient_headroom")
        self.assertEqual(held["wait"]["reason"], "measured_memory")
        protected, state = self.request_state(original)
        self.assertEqual(protected["request_id"], held["request"]["request_id"])
        self.assertEqual(state, "ready")

        withdrawal = self.withdraw(self.owner, original)

        def committed(message_id):
            self.assertEqual(message_id, withdrawal["message_id"])
            self.assertEqual(self.request_state(original), (None, "cancelled"))

        accepted = self.intake(withdrawal, on_ack=committed)["accepted"]
        self.assertEqual(accepted, [{"message_id": withdrawal["message_id"], "replayed": False,
                                     "acknowledged": True}])
        self.assertTrue(self.intake(withdrawal, on_ack=committed)["accepted"][0]["replayed"])
        granted = self.grant(available=6 * GIB)
        self.assertEqual(granted["decision"], "granted")
        self.assertEqual(granted["request"]["role"], self.peer)
        self.assertEqual(granted["request"]["peak_bytes"], 2 * GIB)

    def test_refuses_foreign_sender_stale_binding_and_an_existing_grant(self):
        original = self.request(self.owner, 2 * GIB)
        self.assertTrue(self.intake(original)["accepted"])
        cases = [
            (self.withdraw(self.peer, original), self.authority),
            (self.withdraw(self.owner, original), {**self.authority, "binding": "other-binding"}),
        ]
        for request, authority in cases:
            with self.subTest(request=request["message_id"]):
                result = self.intake(request, authority=authority)
                self.assertEqual(len(result["rejected"]), 1)
                self.assertNotIn(request["message_id"], self.acked)
                self.assertEqual(self.request_state(original), (None, "ready"))

        self.assertEqual(self.grant(available=6 * GIB)["decision"], "granted")
        withdrawal = self.withdraw(self.owner, original)
        result = self.intake(withdrawal)
        self.assertIn("ungranted", result["rejected"][0]["reason"])
        self.assertNotIn(withdrawal["message_id"], self.acked)
        self.assertEqual(self.request_state(original), (None, "granted"))

    def test_request_status_delivers_the_first_snapshot_before_acknowledging(self):
        original = self.request(self.owner, 6 * GIB)
        self.assertTrue(self.intake(original)["accepted"])
        self.assertEqual(self.grant(available=6 * GIB)["decision"], "insufficient_headroom")
        turn, _ = self.request_state(original)
        terms = {"type": mailbox.STATUS_QUERY_TYPE, "source_message": original["message_id"]}
        query = self.message(self.owner, terms)
        delivery = f"msg_{uuid4().hex}"
        sibling = self.request(self.other, GIB)
        sent = []

        def send(executable, authority, role, key, body, env, timeout):
            self.assertEqual(role, self.owner)
            self.assertGreater(timeout, 0)
            self.assertLessEqual(timeout, mailbox.ACK_TIMEOUT_SECONDS)
            with coordinator.queue_database(self.state, change=False) as db:
                durable = db.execute(
                    "SELECT snapshot FROM mailbox_request_status_queries WHERE query_message = ?",
                    (body["query_message"],),
                ).fetchone()
                self.assertEqual(json.loads(durable["snapshot"]), body)
            sent.append((key, body))
            if len(sent) == 1:
                raise subprocess.TimeoutExpired(executable, timeout)
            return (delivery if len(sent) == 2 else f"msg_{uuid4().hex}", len(sent) == 2)

        with patch.object(mailbox, "send_coordinator_message", send):
            first, independent = self.intake(query, sibling)["accepted"]
            self.assertEqual(first, {"message_id": query["message_id"], "acknowledged": False,
                                     "replayed": False, "status_message": None})
            self.assertTrue(independent["acknowledged"])
            self.assertNotIn(query["message_id"], self.acked)
            self.assertEqual(sent[0][1]["protected_since"], turn["protected_since"])
            self.assertEqual(sent[0][1]["state"], "ready")

            self.assertTrue(self.intake(self.withdraw(self.owner, original))["accepted"][0]["acknowledged"])
            retry, = self.intake(query)["accepted"]
            self.assertEqual(retry, {"message_id": query["message_id"], "status_message": delivery,
                                     "acknowledged": True, "replayed": True})
            self.assertEqual(sent[0], sent[1])

            fresh = self.message(self.owner, terms)
            self.assertTrue(self.intake(fresh)["accepted"][0]["acknowledged"])
            self.assertEqual(sent[2][1]["state"], "cancelled")
            self.assertIsNone(sent[2][1]["protected_since"])
            self.assertEqual(sent[2][1]["source_message"], original["message_id"])
            self.assertEqual(sent[2][1]["query_message"], fresh["message_id"])
            self.assertNotEqual(sent[0][0], sent[2][0])

    def test_request_status_refuses_a_foreign_request_or_mailbox_binding(self):
        original = self.request(self.owner, GIB)
        self.assertTrue(self.intake(original)["accepted"])
        terms = {"type": mailbox.STATUS_QUERY_TYPE, "source_message": original["message_id"]}
        cases = [
            (self.message(self.peer, terms), self.authority),
            (self.message(self.owner, terms), {**self.authority, "binding": "other-binding"}),
            (self.message(self.owner, {**terms, "source_message": f"msg_{uuid4().hex}"}), self.authority),
        ]
        with patch.object(mailbox, "send_coordinator_message") as send:
            for query, authority in cases:
                with self.subTest(query=query["message_id"]):
                    result = self.intake(query, authority=authority)
                    self.assertFalse(result["accepted"])
                    self.assertIn("original requester", result["rejected"][0]["reason"])
                    self.assertNotIn(query["message_id"], self.acked)
            send.assert_not_called()
        self.assertEqual(self.request_state(original), (None, "ready"))

    def test_exact_terminal_withdrawal_is_acknowledged_after_release(self):
        original = self.request(self.owner, 2 * GIB)
        self.assertTrue(self.intake(original)["accepted"])
        first = self.grant(available=6 * GIB)["request"]
        withdrawal = self.withdraw(self.owner, original)
        self.assertTrue(self.intake(withdrawal)["rejected"])
        self.assertNotIn(withdrawal["message_id"], self.acked)

        with coordinator.queue_database(self.state, change=True) as db:
            coordinator.change_grant(db, "release", first["grant_id"], int(time.time()))
        released = self.request_snapshot(original)[1]
        self.assertEqual(released["state"], "released")

        replacement = self.request(self.owner, 2 * GIB)
        self.assertTrue(self.intake(replacement)["accepted"])
        successor = self.grant(available=6 * GIB)["request"]
        self.assertEqual(successor["state"], "granted")

        for message, authority in ((self.withdraw(self.peer, original), self.authority),
                                   (withdrawal, {**self.authority, "binding": "other-binding"})):
            self.assertTrue(self.intake(message, authority=authority)["rejected"])
            self.assertNotIn(message["message_id"], self.acked)

        def verify_before_ack(message_id):
            self.assertEqual(message_id, withdrawal["message_id"])
            self.assertEqual(self.request_snapshot(original)[1], released)
            self.assertEqual(self.request_snapshot(replacement)[1], successor)

        for _ in range(2):
            accepted = self.intake(withdrawal, on_ack=verify_before_ack)["accepted"]
            self.assertEqual(accepted, [{"message_id": withdrawal["message_id"], "replayed": True,
                                         "acknowledged": True}])

    def scoped_session(self):
        registry = f"{self.state}/registry"
        (ROOT / registry).mkdir(mode=0o700)
        self.authority["server"] = origin = "http://127.0.0.1:4310"
        tenant = self.authority["tenant_id"]
        boot = str(uuid4())
        tick = 100 * 10**9
        binding = sha256(json.dumps([origin, self.owner], separators=(",", ":")).encode()).hexdigest()
        owner = {"scope": "a" * 64, "worktree": "fixture", "state_directory": ".mailbox/cli"}
        attached = {"state": "attached", "session_digest": "b" * 64, "worker": "c" * 64, "supervisor": "d" * 64}
        observation = {"type": "reasonbraid.mailbox.wake-observation.v1", "binding": binding,
                       "role_id": self.owner, "tenant_id": tenant, "origin": origin, "owner_scope": owner["scope"],
                       "boot_session": boot, "observed_tick": tick, "wake": {"state": "observed"},
                       "session_lifecycle": attached}

        def publish(**overrides):
            with (open_ownership_store(registry, identify_volume=False) as store,
                  hold_mailbox_claim(store, binding, owner) as retained):
                publish_owned_wake(store, retained, {**observation, **overrides})

        def read_session(authority, role):
            self.assertEqual(authority, self.authority)
            with open_ownership_store(registry, identify_volume=False) as store:
                return read_published_wake(store, origin, tenant, role, boot, tick, include_session=True)

        return attached, boot, tick, publish, read_session

    def scoped_request(self, peak, attached):
        message = self.request(self.owner, peak)
        message["body"] = json.dumps({**json.loads(message["body"]), "listener_registration": attached["worker"]})
        return message

    def test_scoped_intake_pins_the_original_attached_listener(self):
        attached, boot, tick, publish, read_session = self.scoped_session()
        original = self.scoped_request(2 * GIB, attached)
        self.assertTrue(self.intake(original, read_session=read_session)["rejected"])
        for overrides in ({"observed_tick": tick - 46 * 10**9}, {"boot_session": str(uuid4())},
                          {"session_lifecycle": {**attached, "worker": "e" * 64}}):
            with self.subTest(overrides=overrides):
                publish(**overrides)
                self.assertTrue(self.intake(original, read_session=read_session)["rejected"])
                self.assertNotIn(original["message_id"], self.acked)

        publish()
        authoritative = read_session(self.authority, self.owner)
        expected = {key: authoritative[key] for key in ("boot_session", "owner_revision")}
        expected.update({key: attached[key] for key in ("session_digest", "worker", "supervisor")})

        def binding_before_ack(wanted):
            with coordinator.queue_database(self.state, change=False) as db:
                row = db.execute("""
                    SELECT session.* FROM mailbox_request_sessions AS session
                    JOIN mailbox_requests AS source USING (request_id) WHERE source.message_id = ?
                """, (wanted,)).fetchone()
                self.assertEqual({key: row[key] for key in expected}, expected)

        accepted = self.intake(original, read_session=read_session, on_ack=binding_before_ack)["accepted"][0]
        self.assertEqual(accepted, {"message_id": original["message_id"], "replayed": False, "acknowledged": True})
        publish(session_lifecycle={"state": "departed", "session_digest": attached["session_digest"],
                                   "registration": attached["worker"]})
        self.assertTrue(self.intake(original, read_session=read_session, on_ack=binding_before_ack)["accepted"][0]["replayed"])
        self.assertTrue(self.intake(self.request(self.owner, GIB))["accepted"])
        with coordinator.queue_database(self.state, change=False) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM mailbox_request_sessions").fetchone()[0], 1)

    def test_scheduler_retires_only_exact_waiting_work_after_verified_exit(self):
        attached, boot, tick, publish, read_session = self.scoped_session()
        original = self.scoped_request(6 * GIB, attached)
        holder = self.scoped_request(GIB, attached)
        publish()
        self.assertEqual(len(self.intake(original, holder, read_session=read_session)["accepted"]), 2)
        protection = self.grant(available=6 * GIB)["protection"]
        retired_worker = {**attached, "worker": "e" * 64}
        sibling = self.scoped_request(GIB, retired_worker)
        publish(session_lifecycle=retired_worker)
        self.assertTrue(self.intake(sibling, read_session=read_session)["accepted"])
        replacement = {**attached, "worker": "f" * 64, "supervisor": "a" * 64}
        successor = self.scoped_request(GIB, replacement)
        legacy = self.request(self.owner, GIB)
        publish(session_lifecycle=replacement)
        self.assertEqual(len(self.intake(successor, legacy, read_session=read_session)["accepted"]), 2)

        now = int(time.time())
        normal = Memory(24 * GIB, 8 * GIB, "fixture", pressure_level=1)
        holder_id = self.request_snapshot(holder)[1]["request_id"]
        with coordinator.queue_database(self.state, change=True) as db:
            admitted = coordinator.grant_selected(db, holder_id, 86, now, lambda: normal, lambda: now, lambda _: True)
            active = admitted["request"]
            self.assertEqual(admitted["decision"], "granted")
        sibling_id = self.request_snapshot(sibling)[1]["request_id"]

        def schedule(authority=self.authority, observe=read_session, roles=None):
            @contextmanager
            def pinned(*_):
                yield "fixture", authority, {}, lambda: None

            args = SimpleNamespace(allow_role=roles or self.allowed.allow_role, max_used_percent=86)
            with patch.object(mailbox, "pinned_mailbox", pinned), coordinator.pin_queue_identity() as (verify, scope):
                return mailbox.describe_dispatch(mailbox.schedule_once(
                    args, self.state, lambda: normal, lambda: boot, lambda: tick, verify, scope, read_session=observe))

        departure = {"state": "departed", "session_digest": attached["session_digest"],
                     "registration": attached["supervisor"]}
        invalid = ({}, {"session_lifecycle": departure, "observed_tick": tick - 46 * 10**9},
                   {"session_lifecycle": departure, "boot_session": str(uuid4())},
                   {"session_lifecycle": {**departure, "registration": "0" * 64}},
                   {"session_lifecycle": {**departure, "session_digest": "0" * 64}})
        for overrides in invalid:
            with self.subTest(overrides=overrides):
                publish(**overrides)
                self.assertEqual(schedule()["reason"], "monitor_missing")
                self.assertEqual(self.request_state(original), (protection, "ready"))

        publish(session_lifecycle=departure)

        def changed_owner(authority, role):
            return {**read_session(authority, role), "owner_revision": "0" * 64}

        self.assertEqual(schedule(observe=changed_owner)["reason"], "monitor_missing")
        self.assertEqual(schedule(authority={**self.authority, "binding": "0" * 64})["reason"], "monitor_missing")
        self.assertEqual(schedule(roles=[self.peer])["reason"], "monitor_missing")
        self.assertEqual(self.request_state(original), (protection, "ready"))
        self.assertEqual(schedule(), {"decision": "cancelled_session_exit",
                                      "cancelled_requests": [protection["request_id"], sibling_id]})
        self.assertEqual(schedule()["reason"], "monitor_missing")
        for message in (original, sibling):
            self.assertEqual(self.request_state(message), (None, "cancelled"))
        for message in (successor, legacy):
            self.assertEqual(self.request_state(message), (None, "ready"))
        self.assertEqual(self.request_snapshot(holder), (None, active))
        with coordinator.queue_database(self.state, change=False) as db:
            for request_id in (protection["request_id"], sibling_id):
                self.assertEqual(coordinator.status(db, request_id, now)["cancellation_reason"], "verified_session_exit")
            proof = db.execute("SELECT DISTINCT registration FROM mailbox_request_session_exits").fetchall()
            self.assertEqual([row["registration"] for row in proof], [departure["registration"]])

    def test_revision_preserves_protected_standing_and_exact_replay_after_grant(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        waiting = self.request(self.peer, GIB)
        contender = self.request(self.other, GIB)
        self.assertEqual(len(self.intake(original, waiting, contender)["accepted"]), 3)
        self.assertEqual(self.grant(available=6 * GIB)["decision"], "insufficient_headroom")
        overlap = self.grant(available=6 * GIB, managed_overlap=True)
        self.assertEqual(overlap["request"]["role"], self.peer)
        with coordinator.queue_database(self.state, change=True) as db:
            coordinator.change_grant(db, "release", overlap["request"]["grant_id"], int(time.time()))
        preserved, before = self.request_snapshot(original)
        first = self.replan(self.owner, original, 4 * GIB)

        def committed(message_id):
            self.assertEqual(message_id, first["message_id"])
            protected, after = self.request_snapshot(original)
            self.assertEqual(protected, preserved)
            for name in ("request_id", "position", "submitted_at"):
                self.assertEqual(after[name], before[name])
            self.assertEqual(after["peak_bytes"], 4 * GIB)

        self.assertFalse(self.intake(first, on_ack=committed)["accepted"][0]["replayed"])
        self.assertTrue(self.intake(first, on_ack=committed)["accepted"][0]["replayed"])
        self.assertEqual(self.grant(available=6 * GIB, managed_overlap=True)["decision"], "insufficient_headroom")
        self.assertEqual(self.request_state(contender)[1], "ready")
        revised = self.replan(self.owner, original, GIB, previous=first)
        self.assertTrue(self.intake(revised)["accepted"])
        self.assertTrue(self.intake(first)["accepted"][0]["replayed"])
        self.assertEqual(self.request_snapshot(original)[1]["peak_bytes"], GIB)

        granted = self.grant(available=6 * GIB)
        self.assertEqual(granted["request"]["request_id"], before["request_id"])
        self.assertEqual(granted["request"]["peak_bytes"], GIB)
        self.assertTrue(self.intake(revised)["accepted"][0]["replayed"])
        stale = self.replan(self.owner, original, 2 * GIB, previous=revised)
        rejected = self.intake(stale)
        self.assertIn("ungranted", rejected["rejected"][0]["reason"])
        self.assertNotIn(stale["message_id"], self.acked)

    def test_revision_refuses_other_role_changed_binding_stale_revision_and_later_protected_start(self):
        original = self.request(self.owner, 6 * GIB)
        self.assertTrue(self.intake(original)["accepted"])
        self.assertEqual(self.grant(available=6 * GIB)["decision"], "insufficient_headroom")
        cases = [
            (self.replan(self.peer, original, GIB), self.authority, "original requester"),
            (self.replan(self.owner, original, GIB), {**self.authority, "binding": "other"}, "original requester"),
            (self.replan(self.owner, original, GIB, previous=self.withdraw(self.owner, original)),
             self.authority, "current revision"),
            (self.replan(self.owner, original, GIB, earliest="2099-01-01T00:00:00Z"),
             self.authority, "protected request"),
        ]
        before = self.request_snapshot(original)
        for request, authority, reason in cases:
            with self.subTest(reason=reason):
                result = self.intake(request, authority=authority)
                self.assertIn(reason, result["rejected"][0]["reason"])
                self.assertNotIn(request["message_id"], self.acked)
                self.assertEqual(self.request_snapshot(original), before)

    def test_one_fitting_shared_job_preserves_the_protected_request(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        short = self.request(self.peer, 2 * GIB, duration=coordinator.HEADROOM_BACKFILL_SECONDS)
        other = self.request(self.other, GIB)
        self.assertEqual(len(self.intake(original, short, other)["accepted"]), 3)
        normal = self.grant(available=6 * GIB)
        self.assertEqual(normal["decision"], "insufficient_headroom")
        protected = normal["protection"]

        backfill = self.grant(available=6 * GIB, managed_overlap=True)
        self.assertEqual(backfill["decision"], "granted")
        self.assertEqual(backfill["request"]["role"], self.peer)
        self.assertEqual(backfill["protection"], protected)
        overlap = backfill["request"]["admission"]["managed_overlap"]
        self.assertEqual(overlap["basis"], "measured_memory")
        self.assertEqual(overlap["protected_since"], protected["protected_since"])
        self.assertLess(backfill["request"]["expected_end"], overlap["finish_before"])
        self.assertLessEqual(backfill["memory"]["projected_used_bytes"], 24 * GIB * 86 // 100)

        with coordinator.queue_database(self.state, change=True) as db:
            coordinator.change_grant(db, "release", backfill["request"]["grant_id"], int(time.time()))
        still_held = self.grant(available=6 * GIB, managed_overlap=True)
        self.assertEqual(still_held["decision"], "insufficient_headroom")
        self.assertEqual(still_held["protection"], protected)
        self.assertEqual(self.request_state(other)[1], "ready")

        priority = self.grant(available=10 * GIB, managed_overlap=True)
        self.assertEqual(priority["decision"], "granted")
        self.assertEqual(priority["request"]["request_id"], protected["request_id"])
        self.assertIsNone(self.request_state(other)[0])

    def test_backfill_refuses_a_large_peak_long_window_or_elevated_pressure(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        too_large = self.request(self.peer, 9 * GIB // 2)
        too_long = self.request(self.other, GIB, duration=coordinator.HEADROOM_BACKFILL_SECONDS + 1)
        self.assertEqual(len(self.intake(original, too_large, too_long)["accepted"]), 3)
        self.assertEqual(self.grant(available=6 * GIB, managed_overlap=True)["decision"], "insufficient_headroom")
        replacement = self.request(self.other, GIB)
        self.assertEqual(len(self.intake(self.withdraw(self.other, too_long), replacement)["accepted"]), 2)
        self.assertEqual(self.grant(available=6 * GIB, managed_overlap=True, pressure=2)["decision"],
                         "memory_pressure")
        self.assertEqual(self.request_state(replacement)[1], "ready")

    def test_one_hour_job_advances_after_a_used_short_window_and_prolonged_memory_hold(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        short = self.request(self.peer, GIB)
        hour = self.request(self.other, 9 * GIB // 2, duration=3600)
        repeat = self.request(self.other, 4 * GIB, duration=120)
        second = self.request(self.peer, 4 * GIB, duration=1800)
        short_again = self.request(self.peer, 2 * GIB, duration=60)
        self.assertEqual(len(self.intake(original, short, hour, repeat, second, short_again)["accepted"]), 6)
        now = int(time.time())

        def schedule(offset, *, available=8 * GIB, pressure=1):
            return self.grant(available=available, managed_overlap=True, now=now + offset, pressure=pressure)

        def release(granted, offset):
            with coordinator.queue_database(self.state, change=True) as db:
                coordinator.change_grant(db, "release", granted["request"]["grant_id"], now + offset)

        first = schedule(0)
        protected = first["protection"]
        self.assertEqual(first["request"]["role"], self.peer)
        self.assertEqual(first["request"]["duration_seconds"], 240)
        release(first, 1)
        self.assertEqual(schedule(299)["decision"], "insufficient_headroom")
        self.assertEqual(schedule(300, pressure=2)["decision"], "memory_pressure")
        self.assertEqual(schedule(300, available=6 * GIB)["decision"], "insufficient_headroom")

        long = schedule(300)
        request = long["request"]
        self.assertEqual((long["decision"], long["protection"]), ("granted", protected))
        self.assertEqual((request["role"], request["expected_end"]), (self.other, now + 3900))
        self.assertEqual(request["admission"]["managed_overlap"], {
            "basis": "measured_memory", "protected_request_id": protected["request_id"],
            "protected_since": now, "prolonged_wait": True, "finish_before": now + 3901, "release_grant_ids": [],
        })
        self.assertTrue(coordinator.requires_managed_custody(request["admission"]))
        self.assertEqual(schedule(301, available=10 * GIB)["decision"], "held")

        release(long, 302)
        later = schedule(3902)
        self.assertEqual((later["decision"], later.get("protection")), ("granted", protected))
        self.assertEqual(later["request"]["request_id"], self.request_snapshot(second)[1]["request_id"])
        self.assertEqual(later["request"]["role"], self.peer)
        self.assertLessEqual(later["memory"]["projected_used_bytes"], 24 * GIB * 86 // 100)
        release(later, 3903)
        self.assertEqual(schedule(3904, pressure=2)["decision"], "memory_pressure")
        repeated = schedule(3905)
        self.assertEqual((repeated["decision"], repeated.get("protection")), ("granted", protected))
        self.assertEqual(repeated["request"]["request_id"], self.request_snapshot(repeat)[1]["request_id"])
        self.assertEqual(repeated["request"]["expected_end"], now + 4025)
        release(repeated, 4025)
        repeated = schedule(4026)
        self.assertEqual((repeated["decision"], repeated.get("protection")), ("granted", protected))
        self.assertEqual(repeated["request"]["request_id"], self.request_snapshot(short_again)[1]["request_id"])
        self.assertLessEqual(repeated["memory"]["projected_used_bytes"], 24 * GIB * 86 // 100)
        release(repeated, 4086)
        priority = schedule(4087, available=10 * GIB)
        self.assertEqual(priority["request"]["request_id"], protected["request_id"])

    def test_prolonged_window_can_be_used_with_no_prior_short_grant(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        overlong = self.request(self.peer, GIB, duration=3601)
        fitting = self.request(self.other, 4 * GIB, duration=3600)
        self.assertEqual(len(self.intake(original, overlong, fitting)["accepted"]), 3)
        now = int(time.time())
        held = self.grant(available=8 * GIB, managed_overlap=True, now=now)
        self.assertEqual(held["decision"], "insufficient_headroom")
        grant = self.grant(available=8 * GIB, managed_overlap=True, now=now + 301)
        self.assertEqual((grant["decision"], grant["request"]["role"]), ("granted", self.other))
        self.assertEqual(grant["protection"], held["protection"])
        self.assertEqual(self.request_state(overlong)[1], "ready")

    def test_operator_selects_one_bound_request_without_losing_protection(self):
        original = self.request(self.owner, 6 * GIB, shared=False)
        selected = self.request(self.peer, 4 * GIB)
        exclusive = self.request(self.other, GIB, shared=False)
        future = self.request(self.other, GIB)
        terms = json.loads(future["body"])
        terms["earliest"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() + 120))
        future["body"] = json.dumps(terms)
        self.assertEqual(len(self.intake(original, selected, exclusive, future)["accepted"]), 4)
        protected = self.grant(available=8 * GIB)["protection"]
        now = int(time.time())
        notice_id = f"msg_{uuid4().hex}"
        # Exercise the real queue fingerprint with a stable fixture volume.
        self.enterContext(patch.object(coordinator, "volume_identity", return_value=str(uuid4())))
        with coordinator.coordinator_scope(self.state) as (root, directory):
            fingerprint = coordinator.coordinator_directory_fingerprint(root, directory)

        def boot():
            return "fixture-boot"

        normal = Memory(24 * GIB, 8 * GIB, "fixture", pressure_level=1)
        with coordinator.queue_database(self.state, change=True) as db:
            memory = coordinator.sample_host_memory(lambda: normal, now, time.time)
            pressure = coordinator.describe_pressure(db, 86, now, memory)
            coordinator.record_pressure(db, pressure, now, boot, time.monotonic_ns, time.time)

        @contextmanager
        def pinned(*_):
            yield "fixture", self.authority, {}, lambda: None

        def run(source, *, available=8 * GIB, pressure_level=1, roles=None, queue_fingerprint=fingerprint):
            request_id = str(UUID(source["message_id"][4:]))
            output = StringIO()
            allowed = roles if roles is not None else self.allowed.allow_role
            options = ["--grant-request", request_id, "--if-queue", queue_fingerprint,
                       "--state-dir", self.state, "--mailbox", "fixture",
                       "--mailbox-state-dir", self.state, "--binding", self.authority["binding"]]
            for role in allowed:
                options.extend(("--allow-role", role))
            observed = Memory(24 * GIB, available, "fixture", pressure_level=pressure_level)
            with redirect_stdout(output):
                self.assertEqual(mailbox.main(options, read_memory=lambda: observed, read_boot=boot), 0)
            return json.loads(output.getvalue())

        with (patch.object(mailbox, "pinned_mailbox", pinned),
              patch.object(mailbox, "send_coordinator_message", return_value=(notice_id, False)) as notice):
            error = StringIO()
            with redirect_stderr(error), self.assertRaises(SystemExit) as mismatch:
                run(selected, queue_fingerprint=f"{int(fingerprint, 16) ^ 1:064x}")
            self.assertEqual(mismatch.exception.code, 2)
            self.assertIn("does not match the authorized queue fingerprint", error.getvalue())
            self.assertEqual(run(selected, roles=[self.owner])["reason"], "request_outside_scope")
            self.assertEqual(run(future)["reason"], "request_not_ready")
            self.assertEqual(run(selected, available=7 * GIB)["decision"], "insufficient_headroom")
            self.assertEqual(run(selected, pressure_level=2)["decision"], "memory_pressure")
            self.assertEqual(self.request_state(original), (protected, "ready"))
            notice.assert_not_called()

            granted = run(selected)
            self.assertEqual(granted["decision"], "granted")
            self.assertEqual(granted["protection"], protected)
            self.assertTrue(granted["request"]["admission"]["operator_selected"])
            grant_id = granted["request"]["grant_id"]
            _, sender, recipient, key, body, _, _ = notice.call_args.args
            self.assertEqual((sender, recipient), (self.authority, self.peer))
            self.assertEqual(key, f"host-grant-v1-{grant_id}")
            self.assertEqual(body["source_message"], selected["message_id"])
            self.assertTrue(body["trusted_launcher_required"])

            replay = run(selected)
            self.assertEqual(replay["decision"], "already_granted")
            self.assertEqual(replay["request"]["grant_id"], grant_id)
            self.assertEqual(run(exclusive, available=12 * GIB)["reason"], "exclusive")
            notice.assert_called_once()

        with coordinator.queue_database(self.state, change=True) as db:
            coordinator.change_grant(db, "release", grant_id, int(time.time()))
        priority = self.grant(available=10 * GIB, managed_overlap=True)
        self.assertEqual(priority["request"]["request_id"], protected["request_id"])
