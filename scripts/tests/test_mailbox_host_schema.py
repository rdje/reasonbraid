"""Actual SQLite structural controls; no Node/SQLx or producer qualification."""

import json
from contextlib import closing
from pathlib import Path
import sqlite3
import unittest


ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS = ROOT / "crates/reasonbraid-node/migrations"
UPGRADE = MIGRATIONS / "0017_mailbox_host_calls.sql"
NOW = "2026-11-08T12:00:00Z"


def schema(connection, maximum):
    for path in sorted(MIGRATIONS.glob("*.sql")):
        if int(path.name.split("_", 1)[0]) <= maximum:
            connection.executescript(path.read_text())


def insert(connection, table, **values):
    # All identifiers are fixed test vocabulary; fixture values stay parameters.
    connection.execute("INSERT INTO " + table + "(" + ",".join(values)
                       + ") VALUES(" + ",".join("?" for _ in values) + ")", tuple(values.values()))


def original(connection, suffix, *, local_hold=True):
    """Minimum SQL-valid parent DATA; not an authenticated runtime original."""
    command, attempt, request = (name + suffix for name in ("command", "attempt", "request"))
    data = {"command_id": command, "input": {"tenant_id": "tenant",
            "recipient_role": "role", "message_id": "input"},
            "root": {"root_message_id": "root"},
            "reservation": {"reservation_id": "reservation"}, "lease_epoch": 1}
    insert(connection, "mailbox_claims", request_id=request, tenant_id="tenant", recipient_role="role",
           node_id="node", lease_epoch=1, channel_version=9, created_at=NOW, command_id=command)
    insert(connection, "mailbox_commands", command_id=command, request_id=request, tenant_id="tenant",
           recipient_role="role", input_message_id="input", root_message_id="root",
           reservation_id="reservation", lease_epoch=1, command_json=json.dumps(data),
           command_sha256=bytes(32), body_sha256=bytes(32), recorded_at=NOW)
    insert(connection, "mailbox_operations", command_id=command, attempt_id=attempt, created_at=NOW)
    insert(connection, "mailbox_attempts", attempt_id=attempt, command_id=command,
           status="dispatched", created_at=NOW, updated_at=NOW)
    if local_hold:
        if not connection.execute("SELECT 1 FROM mailbox_local_roots").fetchone():
            insert(connection, "mailbox_local_roots", tenant_id="tenant", recipient_role="role",
                   root_message_id="root", first_command_id=command, original_limits="{}",
                   founding_policy="{}", policy_sha256=bytes(32), clock_offset_ms=0,
                   local_cut=NOW, created_at=NOW, admission_count=1)
        insert(connection, "mailbox_local_holds", command_id=command, attempt_id=attempt,
               tenant_id="tenant", recipient_role="role", root_message_id="root", held="{}",
               policy_json="{}", policy_sha256=bytes(32), command_sha256=bytes(32),
               clock_offset_ms=0, admitted_at=NOW, deadline=NOW)
    return command, attempt


class MailboxHostSchema(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.execute("PRAGMA foreign_keys=ON")
        schema(self.db, 16)

    def upgrade(self):
        self.db.executescript(UPGRADE.read_text())

    def hold(self, command, attempt, **changes):
        values = dict(call_id="call", command_id=command, attempt_id=attempt, calls=1,
                      input_tokens=0, output_tokens=0, wall_clock_seconds=1,
                      request_bytes=0, response_bytes=0, recorded_at=NOW)
        values.update(changes)
        insert(self.db, "mailbox_host_call_holds", **values)

    def test_upgrade_preserves_old_schema_and_parent_rows(self):
        command, attempt = original(self.db, "one")
        before = self.db.execute("SELECT type,name,tbl_name,sql FROM sqlite_master "
                                 "WHERE name NOT LIKE 'sqlite_%' ORDER BY name").fetchall()
        parent = self.db.execute("SELECT * FROM mailbox_local_holds").fetchall()
        self.upgrade()
        after = self.db.execute("SELECT type,name,tbl_name,sql FROM sqlite_master "
                                "WHERE name NOT LIKE 'sqlite_%' ORDER BY name").fetchall()
        self.assertTrue(set(before).issubset(after))
        self.assertEqual(parent, self.db.execute("SELECT * FROM mailbox_local_holds").fetchall())
        self.assertEqual(17, self.db.execute("PRAGMA user_version").fetchone()[0])
        self.hold(command, attempt)
        self.assertEqual([], self.db.execute("PRAGMA foreign_key_check").fetchall())

    def test_fresh_schema_and_empty_call_tables(self):
        with closing(sqlite3.connect(":memory:")) as fresh:
            fresh.execute("PRAGMA foreign_keys=ON")
            schema(fresh, 17)
            self.assertEqual(17, fresh.execute("PRAGMA user_version").fetchone()[0])
            for table in ("mailbox_host_call_holds", "mailbox_host_call_dispatches"):
                self.assertEqual(0, fresh.execute("SELECT count(*) FROM " + table).fetchone()[0])

    def test_exact_original_pair_and_existing_full_local_hold_required(self):
        first = original(self.db, "one")
        second = original(self.db, "two")
        no_hold = original(self.db, "three", local_hold=False)
        self.upgrade()
        for command, attempt in [(first[0], second[1]), no_hold, ("absent", "absent")]:
            with self.subTest(command=command, attempt=attempt), self.assertRaises(sqlite3.IntegrityError):
                self.hold(command, attempt)
        self.hold(*first)

    def test_command_and_attempt_must_share_the_same_local_hold(self):
        first = original(self.db, "one")
        second = original(self.db, "two")
        columns = [row[1] for row in self.db.execute("PRAGMA table_info(mailbox_local_holds)")]
        rows = [dict(zip(columns, row)) for row in self.db.execute("SELECT * FROM mailbox_local_holds")]
        # Deliberately incoherent SQL-only parent DATA: individual references
        # exist, but no local hold binds either command to its original attempt.
        self.db.execute("DELETE FROM mailbox_local_holds")
        for row in rows:
            row["attempt_id"] = second[1] if row["command_id"] == first[0] else first[1]
            insert(self.db, "mailbox_local_holds", **row)
        self.upgrade()
        for pair in (first, second):
            with self.subTest(pair=pair), self.assertRaises(sqlite3.IntegrityError):
                self.hold(*pair, call_id=pair[0])

    def test_maxima_use_exact_finite_integers_and_one_call(self):
        pair = original(self.db, "one")
        self.upgrade()
        for column in ("calls", "input_tokens", "output_tokens", "wall_clock_seconds",
                       "request_bytes", "response_bytes"):
            for value in (None, -1, 1.5, "unknown", float("inf"), 2**63):
                with self.subTest(column=column, value=value):
                    with self.assertRaises((sqlite3.IntegrityError, OverflowError)):
                        self.hold(*pair, **{column: value})
        for column, value in [("calls", 0), ("calls", 2), ("wall_clock_seconds", 0)]:
            with self.subTest(column=column, value=value), self.assertRaises(sqlite3.IntegrityError):
                self.hold(*pair, **{column: value})
        self.hold(*pair, input_tokens=2**63 - 1, output_tokens=2**63 - 1,
                  wall_clock_seconds=2**63 - 1, request_bytes=2**63 - 1, response_bytes=2**63 - 1)

    def test_hold_is_immutable_retained_and_not_replayed(self):
        pair = original(self.db, "one")
        self.upgrade()
        self.hold(*pair)
        for statement in ("UPDATE mailbox_host_call_holds SET input_tokens=1",
                          "DELETE FROM mailbox_host_call_holds"):
            with self.subTest(statement=statement), self.assertRaises(sqlite3.IntegrityError):
                self.db.execute(statement)
        with self.assertRaises(sqlite3.IntegrityError):
            self.hold(*pair)

    def test_replace_cannot_rewrite_hold_or_dispatch_history(self):
        pair = original(self.db, "one")
        self.upgrade()
        self.hold(*pair)
        self.db.execute("INSERT INTO mailbox_host_call_dispatches VALUES('call',?)", (NOW,))
        for table in ("mailbox_host_call_holds", "mailbox_host_call_dispatches"):
            with self.subTest(table=table), self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("INSERT OR REPLACE INTO " + table + " SELECT * FROM " + table)

    def test_dispatch_requires_original_hold_and_is_once_only_retained_data(self):
        pair = original(self.db, "one")
        self.upgrade()
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO mailbox_host_call_dispatches VALUES('absent',?)", (NOW,))
        self.hold(*pair)
        self.db.execute("INSERT INTO mailbox_host_call_dispatches VALUES('call',?)", (NOW,))
        for statement in ("INSERT INTO mailbox_host_call_dispatches VALUES('call','later')",
                          "UPDATE mailbox_host_call_dispatches SET recorded_at='later'",
                          "DELETE FROM mailbox_host_call_dispatches"):
            with self.subTest(statement=statement), self.assertRaises(sqlite3.IntegrityError):
                self.db.execute(statement)

    def test_transaction_rollback_leaves_no_partial_call_or_marker(self):
        pair = original(self.db, "one")
        self.upgrade()
        with self.assertRaises(sqlite3.IntegrityError):
            with self.db:
                self.hold(*pair)
                self.db.execute("INSERT INTO mailbox_host_call_dispatches VALUES('call',?)", (NOW,))
                self.db.execute("INSERT INTO mailbox_host_call_dispatches VALUES('call',?)", (NOW,))
        self.assertEqual(0, self.db.execute("SELECT count(*) FROM mailbox_host_call_holds").fetchone()[0])
        self.assertEqual(0, self.db.execute("SELECT count(*) FROM mailbox_host_call_dispatches").fetchone()[0])


if __name__ == "__main__":
    unittest.main()
