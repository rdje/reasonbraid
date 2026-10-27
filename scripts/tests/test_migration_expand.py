"""MIGRATION-EXPAND's statement boundaries (`PARTICIPATION.2.2.1`), held against
every migration in the repository. The gate's own `--self-test` cases run on
every commit through `SELF-TEST` (`scripts/check_self_tests.sh`); these add
what a case list cannot: the boundaries of the real corpus."""

from pathlib import Path
import sys
import sqlite3
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_migration_expand as expand

ROOT = Path(__file__).resolve().parents[2]


class MigrationExpandTests(unittest.TestCase):
    def test_committed_node_triggers_match_native_sqlite_statement_boundaries(self):
        sql = (ROOT / "crates/reasonbraid-node/migrations/0008_host_budget_closures.sql").read_text()
        native = []
        with sqlite3.connect(":memory:") as connection:
            self.addCleanup(connection.close)
            connection.executescript(
                "CREATE TABLE host_budget_scopes(scope_id TEXT PRIMARY KEY);"
                "CREATE TABLE host_call_holds(call_id TEXT, scope_id TEXT);"
                "CREATE TABLE host_call_facts(call_id TEXT, kind TEXT);"
            )
            connection.set_trace_callback(native.append)
            connection.executescript(sql)
        statements = expand.statements(sql)
        self.assertEqual(len(native), 4)  # actual table, two triggers, pragma
        self.assertEqual(len(statements), len(native))
        self.assertTrue(all(sqlite3.complete_statement(text + ";") for text, _ in statements))

    def test_sqlite_case_end_literals_and_waiver_stay_in_the_trigger(self):
        sql = (
            "-- expand-safe: this trigger only\n"
            "CREATE TEMP TRIGGER guard AFTER INSERT ON t BEGIN\n"
            "UPDATE t SET v=CASE WHEN NEW.v=1 THEN 2 ELSE 3 END;\n"
            "SELECT 'END; BEGIN'; -- a semicolon; in a comment\n"
            "DELETE FROM t WHERE v<0; END;\n"
            "DELETE FROM t;"
        )
        statements = expand.statements(sql)
        self.assertEqual(len(statements), 2)
        self.assertEqual(statements[0][1], "this trigger only")
        self.assertIsNone(statements[1][1])
        self.assertEqual(len(expand.findings("0122_trigger.sql", sql)), 1)
        with sqlite3.connect(":memory:") as connection:
            self.addCleanup(connection.close)
            connection.execute("CREATE TABLE t(v INTEGER)")
            for text, _ in statements:
                connection.executescript(text + ";")
        # Without the reviewed reason, a deletion inside the trigger is visible.
        self.assertEqual(len(expand.findings("0122_trigger.sql", sql.split("\n", 1)[1])), 2)

    def test_postgres_trigger_with_quoted_begin_keeps_its_ordinary_boundary(self):
        sql = ("CREATE TRIGGER guard AFTER INSERT ON t EXECUTE FUNCTION f('BEGIN; END');"
               "ALTER TABLE t DROP COLUMN v;")
        self.assertEqual(len(expand.statements(sql)), 2)
        self.assertEqual(len(expand.findings("0122_trigger.sql", sql)), 1)

    def test_a_semicolon_in_a_comment_does_not_end_the_statement(self):
        # The defect: split on every `;`, the index below began with the
        # comment's tail, the anchored match missed it, and it passed unseen.
        sql = "-- one; two\nCREATE UNIQUE INDEX t_a ON threads (a);"
        self.assertEqual(
            [" ".join(text.split()) for text, _ in expand.statements(sql)],
            ["CREATE UNIQUE INDEX t_a ON threads (a)"],
        )
        self.assertEqual(len(expand.findings("0122_x.sql", sql)), 1)

    def test_a_reason_is_read_from_its_own_statements_comments(self):
        sql = (
            "-- expand-safe: the first; it holds a semicolon\n"
            "CREATE UNIQUE INDEX t_a ON threads (a);\n"
            "CREATE UNIQUE INDEX t_b ON threads (b);"
        )
        found = expand.findings("0122_x.sql", sql)
        self.assertEqual(len(found), 1, found)
        self.assertIn("t_b", found[0])
        # And the first is WAIVED, not unseen: the reason names its statement.
        accepted = expand.waivers("0122_x.sql", sql)
        self.assertEqual(len(accepted), 1, accepted)
        self.assertIn("t_a", accepted[0])
        self.assertIn("the first; it holds a semicolon", accepted[0])

    def test_every_migration_ends_in_one_statement_per_semicolon_outside_text(self):
        # Every statement the lexer returns starts with a SQL keyword: a
        # fragment of a comment or a literal would not. ⛔ Not vacuous: the
        # migrations read are counted against the repository's own.
        read = 0
        for directory, _ in expand.DIRECTORIES:
            for path in sorted(directory.glob("*.sql")):
                read += 1
                for text, _ in expand.statements(path.read_text()):
                    first = text.split()[0].upper()
                    self.assertIn(
                        first,
                        {"CREATE", "ALTER", "INSERT", "UPDATE", "DELETE", "DO", "DROP",
                         "COMMENT", "GRANT", "REVOKE", "SELECT", "WITH", "SET", "REFRESH",
                         "TRUNCATE", "PRAGMA", "BEGIN", "COMMIT"},
                        f"{path.relative_to(ROOT)}: a statement begins `{text[:60]}`",
                    )
                    if directory == ROOT / "crates/reasonbraid-node/migrations":
                        self.assertTrue(sqlite3.complete_statement(text + ";"),
                                        f"{path.relative_to(ROOT)}: incomplete SQLite statement")
        on_disk = len(list((ROOT / "migrations").glob("*.sql"))) + len(
            list((ROOT / "crates" / "reasonbraid-node" / "migrations").glob("*.sql"))
        )
        self.assertGreater(on_disk, 100)
        self.assertEqual(read, on_disk)


if __name__ == "__main__":
    unittest.main()
