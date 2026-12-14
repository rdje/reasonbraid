"""Exercise replanning and bounded admission during a protected capacity hold."""

from contextlib import contextmanager
import json
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "deploy"))
import coordinate_host as coordinator
import coordinate_host_mailbox as mailbox
from guard_startup_diagnostic import Memory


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
        self.authority = {"binding": "fixture-binding", "role_id": f"rol_{uuid4()}", "tenant_id": "fixture"}
        self.allowed = SimpleNamespace(allow_role=[self.owner, self.peer, self.other])
        self.acked = []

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

    def intake(self, *messages, on_ack=None, authority=None):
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
            return mailbox.intake_once(self.allowed, self.state, None, verify)

    def request_state(self, original):
        turn, request = self.request_snapshot(original)
        return turn, request["state"]

    def request_snapshot(self, original):
        with coordinator.queue_database(self.state, change=False) as db:
            return coordinator.saved_turn(db), mailbox.saved_intake(
                db, original["message_id"], self.authority, self.allowed.allow_role,
            )["request"]

    def grant(self, *, available, managed_overlap=False, pressure=1):
        now = int(time.time())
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
