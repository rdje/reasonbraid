#!/usr/bin/env python3
"""A new migration expands; a contraction says so in its name (`PHASE-8.6.6.2`).

ROADMAP §17.6: *"Use expand/migrate/contract schema changes … destructive
contraction occurs only after compatibility windows and rollback points."*
`rb-server` now starts on a database that a newer binary EXPANDED, so a release
rolls back by binary (`crates/reasonbraid-server/src/schema_window.rs`). That
holds only while what a newer binary added leaves everything an older binary
uses in place. A migration that removes or narrows something is a CONTRACTION:
it must be named `NNNN_contract_<what>.sql`, which makes every older binary
refuse the database plainly instead of failing somewhere later.

This refuses, in any migration after the baseline that is not so named:

- dropping or renaming anything (`DROP TABLE|COLUMN|VIEW|INDEX|…`, `RENAME`);
- changing a column's type, or making it `NOT NULL`;
- adding a `NOT NULL` column without a `DEFAULT`;
- adding a constraint, or a unique index, to a table the same file did not
  create, since an older binary may write what the constraint forbids;
- deleting or truncating rows.

The node's journal (`crates/reasonbraid-node/migrations`, SQLite) is under the
same rule since `PHASE-8.6.6.4`, from its own baseline, `0005`.

A table the same migration creates is the file's own, and changes to it are
allowed. A statement the rule cannot see is safe, such as a `CHECK` over
columns the same statement adds, which an older binary never writes, may carry
`-- expand-safe: <why>` inside it, and the gate prints each one it accepts. The
baseline is `0121`, the last migration before the rule: earlier files were
written without it (33 of them would have needed the contraction name or a
reason), and the rollback window starts at the next one.

Usage:
    python3 -B scripts/check_migration_expand.py [--self-test]
"""

from __future__ import annotations

import re
import sqlite3
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Each migrations directory, and the last migration written before the rule.
DIRECTORIES = [(ROOT / "migrations", 121), (ROOT / "crates" / "reasonbraid-node" / "migrations", 5)]
BASELINE = 121
NAME = re.compile(r"^(\d{4})_([a-z0-9_]+)\.sql$")
IDENT = r'"?([a-z_][a-z0-9_]*)"?'
TABLE = rf"(?:public\.)?{IDENT}"
RULES = [
    (re.compile(r"\bDROP\s+(TABLE|COLUMN|VIEW|INDEX|TYPE|SCHEMA|FUNCTION|TRIGGER|CONSTRAINT|MATERIALIZED\s+VIEW)\b", re.I),
     "drops a {0}"),
    (re.compile(r"\bRENAME\b", re.I), "renames something"),
    (re.compile(r"\bALTER\s+COLUMN\s+\w+\s+(SET\s+DATA\s+)?TYPE\b", re.I), "changes a column's type"),
    (re.compile(r"\bSET\s+NOT\s+NULL\b", re.I), "makes a column NOT NULL"),
    (re.compile(r"\b(DELETE\s+FROM|TRUNCATE)\b", re.I), "deletes rows"),
]


DOLLAR = re.compile(r"\$([A-Za-z_][A-Za-z0-9_]*)?\$")


def lex(sql: str) -> list[tuple[str, str]]:
    """Each statement as (its code, its comments), split at the semicolons
    that end a statement (`PARTICIPATION.2.2.1`). A `;` inside a comment, a
    string, a quoted name, a dollar-quoted body or an unfinished SQLite trigger
    body ends nothing. In the code a
    comment becomes a space, so a rule never reads prose as SQL, and the
    comments are kept apart, `--` and all, for the `-- expand-safe:` reason.

    ⛔ A literal and a dollar-quoted body stay in the code, keyword and all: a
    `DO` block runs at migration time and `EXECUTE` runs a string, so a
    contraction written inside one is still refused. A keyword that is only
    text there is a refusal a reason waives, which is the safe direction."""
    out, code, notes, i, n = [], [], [], 0, len(sql)
    prefix, trigger_body = [], False
    while i < n:
        c = sql[i]
        if sql.startswith("--", i):
            end = sql.find("\n", i)
            end = n if end < 0 else end
            notes.append(sql[i:end] + "\n")
            code.append(" ")
            i = end
        elif sql.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if sql.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif sql.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            notes.append(sql[i:j] + "\n")
            code.append(" ")
            i = j
        elif c in "'\"":
            j = i + 1
            while j < n:
                if sql[j] == c and sql[j + 1:j + 2] == c:
                    j += 2
                elif sql[j] == c:
                    break
                else:
                    j += 1
            code.append(sql[i:j + 1])
            i = j + 1
        elif c == "$" and (m := DOLLAR.match(sql, i)):
            end = sql.find(m.group(0), m.end())
            end = n if end < 0 else end + len(m.group(0))
            code.append(sql[i:end])
            i = end
        elif c == ";":
            # SQLite CREATE TRIGGER bodies contain statement semicolons, unlike
            # ordinary DDL. Consult the installed SQLite boundary recognizer
            # only after an unquoted BEGIN in that form. PostgreSQL triggers
            # using EXECUTE FUNCTION remain ordinary semicolon boundaries.
            if trigger_body and not sqlite3.complete_statement("".join(code) + ";"):
                code.append(c)
                i += 1
                continue
            out.append(("".join(code), "".join(notes)))
            code, notes = [], []
            prefix, trigger_body = [], False
            i += 1
        elif c.isalpha() or c == "_":
            j = i + 1
            while j < n and (sql[j].isalnum() or sql[j] == "_"):
                j += 1
            word = sql[i:j]
            code.append(word)
            if len(prefix) < 3:
                prefix.append(word.upper())
            if (word.upper() == "BEGIN" and
                    (prefix[:2] == ["CREATE", "TRIGGER"] or
                     prefix in (["CREATE", "TEMP", "TRIGGER"],
                                ["CREATE", "TEMPORARY", "TRIGGER"]))):
                trigger_body = True
            i = j
        else:
            code.append(c)
            i += 1
    out.append(("".join(code), "".join(notes)))
    return out


def strip_comments(sql: str) -> str:
    return ";".join(code for code, _ in lex(sql))


WAIVER = re.compile(r"--\s*expand-safe:\s*(\S[^\n]*)")


def statements(sql: str) -> list[tuple[str, str | None]]:
    """Each statement with its comments removed, and the reason its
    `-- expand-safe:` comment gives, if it has one with a reason."""
    out = []
    for code, notes in lex(sql):
        text = code.strip()
        if text:
            waiver = WAIVER.search(notes)
            out.append((text, waiver.group(1).strip() if waiver else None))
    return out


def waivers(name: str, sql: str, baseline: int = BASELINE) -> list[str]:
    match = NAME.match(name)
    if not match or int(match.group(1)) <= baseline:
        return []
    return [f"{name}: `{' '.join(text.split())[:60]}` — {why}" for text, why in statements(sql) if why]


def findings(name: str, sql: str, baseline: int = BASELINE) -> list[str]:
    match = NAME.match(name)
    if not match or int(match.group(1)) <= baseline or match.group(2).startswith("contract_"):
        return []
    own = {m.group(1).lower() for m in re.finditer(rf"\bCREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?{TABLE}", strip_comments(sql), re.I)}
    problems = []
    for statement, waived in statements(sql):
        if waived:
            continue
        altered = re.match(rf"ALTER\s+TABLE\s+(?:IF\s+EXISTS\s+)?(?:ONLY\s+)?{TABLE}", statement, re.I)
        indexed = re.match(rf"CREATE\s+UNIQUE\s+INDEX\b.*?\bON\s+(?:ONLY\s+)?{TABLE}", statement, re.I | re.S)
        target = (altered or indexed).group(1).lower() if (altered or indexed) else None
        if target in own:
            continue
        first = " ".join(statement.split())[:80]
        for pattern, what in RULES:
            m = pattern.search(statement)
            if m:
                problems.append(f"{name}: {what.format(m.group(1).lower() if m.groups() and m.group(1) else '')} "
                                f"in `{first}`")
        if altered and re.search(r"\bADD\s+(COLUMN\s+)?(?:IF\s+NOT\s+EXISTS\s+)?\w+[^,]*\bNOT\s+NULL\b", statement, re.I) \
                and not re.search(r"\bDEFAULT\b", statement, re.I):
            problems.append(f"{name}: adds a NOT NULL column without a DEFAULT in `{first}`")
        if altered and re.search(r"\bADD\s+CONSTRAINT\b|\bADD\s+(CHECK|UNIQUE|FOREIGN\s+KEY|PRIMARY\s+KEY)\b", statement, re.I):
            problems.append(f"{name}: adds a constraint to `{target}`, which it did not create, in `{first}`")
        if indexed:
            problems.append(f"{name}: adds a unique index to `{target}`, which it did not create, in `{first}`")
    return problems


def self_test() -> int:
    cases = [
        ("an added nullable column", "0122_add_note.sql", "ALTER TABLE threads ADD COLUMN note TEXT;", None),
        ("a NOT NULL column with a default", "0122_add_flag.sql",
         "ALTER TABLE threads ADD COLUMN flag BOOLEAN NOT NULL DEFAULT false;", None),
        ("a new table with its own constraints", "0122_new.sql",
         "CREATE TABLE notes (id TEXT PRIMARY KEY);\nALTER TABLE notes ADD CONSTRAINT c CHECK (id <> '');\n"
         "CREATE UNIQUE INDEX notes_id ON notes (id);", None),
        ("a comment that mentions DROP TABLE", "0122_c.sql", "-- we never DROP TABLE here\nSELECT 1;", None),
        ("a baseline migration", "0121_old.sql", "ALTER TABLE threads DROP COLUMN note;", None),
        ("a named contraction", "0122_contract_drop_note.sql", "ALTER TABLE threads DROP COLUMN note;", None),
        ("a dropped column", "0122_x.sql", "ALTER TABLE threads DROP COLUMN note;", "drops a column"),
        ("a rename", "0122_x.sql", "ALTER TABLE threads RENAME COLUMN a TO b;", "renames something"),
        ("a type change", "0122_x.sql", "ALTER TABLE threads ALTER COLUMN a TYPE BIGINT;", "changes a column's type"),
        ("SET NOT NULL", "0122_x.sql", "ALTER TABLE threads ALTER COLUMN a SET NOT NULL;", "makes a column NOT NULL"),
        ("a NOT NULL column without a default", "0122_x.sql",
         "ALTER TABLE threads ADD COLUMN a TEXT NOT NULL;", "adds a NOT NULL column without a DEFAULT"),
        ("a constraint on an existing table", "0122_x.sql",
         "ALTER TABLE threads ADD CONSTRAINT c CHECK (a > 0);", "adds a constraint to `threads`"),
        ("a unique index on an existing table", "0122_x.sql",
         "CREATE UNIQUE INDEX t_a ON threads (a);", "adds a unique index to `threads`"),
        ("deleted rows", "0122_x.sql", "DELETE FROM threads WHERE a IS NULL;", "deletes rows"),
        ("a reviewed exception", "0122_x.sql",
         "ALTER TABLE outbox ADD COLUMN a TEXT NULL,\n  -- expand-safe: the check covers only the new column\n"
         "  ADD CONSTRAINT c CHECK (a IS NULL OR a <> '');", None),
        ("the node journal's own baseline", "0006_x.sql", "ALTER TABLE attempts DROP COLUMN note;",
         "drops a column"),
        ("an exception without a reason is none", "0122_x.sql",
         "ALTER TABLE outbox ADD CONSTRAINT c CHECK (a > 0); -- expand-safe:", "adds a constraint to `outbox`"),
        # `PARTICIPATION.2.2.1`: a semicolon in a comment or a literal is not the
        # end of a statement. Split on every `;`, the statement after a comment
        # holding one began with the comment's tail, the anchored match missed
        # it, and the unique index below passed unseen.
        ("a semicolon in a comment hides nothing", "0122_x.sql",
         "-- one; two\nCREATE UNIQUE INDEX t_a ON threads (a);", "adds a unique index to `threads`"),
        ("a semicolon in a comment inside a statement hides nothing", "0122_x.sql",
         "ALTER TABLE outbox ADD COLUMN a TEXT NULL,\n  -- a note; more\n  ADD CONSTRAINT c CHECK (a > 0);",
         "adds a constraint to `outbox`"),
        ("a reason holding a semicolon covers its whole statement", "0122_x.sql",
         "ALTER TABLE outbox ADD COLUMN a TEXT NULL,\n  -- expand-safe: only the new column; nothing older writes it\n"
         "  ADD CONSTRAINT c CHECK (a IS NULL OR a <> '');", None),
        ("a semicolon in a literal ends nothing", "0122_x.sql",
         "ALTER TABLE threads ADD COLUMN a TEXT DEFAULT 'x;y',\n  ADD CONSTRAINT c CHECK (a <> '');",
         "adds a constraint to `threads`"),
        ("a contraction a DO block executes is refused", "0122_x.sql",
         "DO $$ BEGIN EXECUTE 'ALTER TABLE threads DROP COLUMN note'; END $$;", "drops a column"),
        ("a semicolon in a dollar-quoted body ends nothing", "0122_x.sql",
         "CREATE FUNCTION f() RETURNS int AS $body$ SELECT 1; $body$ LANGUAGE sql;\n"
         "CREATE UNIQUE INDEX t_a ON threads (a);", "adds a unique index to `threads`"),
        ("a block comment holding a semicolon hides nothing", "0122_x.sql",
         "/* a; b */ ALTER TABLE threads DROP COLUMN note;", "drops a column"),
        ("a SQLite trigger body still exposes deletion", "0122_x.sql",
         "CREATE TRIGGER stop AFTER INSERT ON threads BEGIN DELETE FROM threads; END;",
         "deletes rows"),
        ("a trigger waiver does not cover the next statement", "0122_x.sql",
         "-- expand-safe: this trigger only\n"
         "CREATE TEMP TRIGGER stop AFTER INSERT ON threads BEGIN DELETE FROM threads; END;\n"
         "ALTER TABLE threads DROP COLUMN note;", "drops a column"),
    ]
    failed = 0
    for label, name, sql, expected in cases:
        got = findings(name, sql, 5 if label == "the node journal's own baseline" else BASELINE)
        ok = (not got) if expected is None else (len(got) == 1 and expected in got[0])
        if not ok:
            failed += 1
            print(f"self-test FAILED: {label}: expected {expected or 'nothing'!r}, got {got}", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases)} cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    files = [(f, base) for directory, base in DIRECTORIES for f in sorted(directory.glob("*.sql"))]
    problems = [f"{f.parent.relative_to(ROOT)}/{p}" for f, base in files
                for p in findings(f.name, f.read_text(), base)]
    if problems:
        print("MIGRATION-EXPAND: a migration after the rollback window opened contracts without "
              "saying so (ROADMAP §17.6):", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        print("  Make it additive, or name it NNNN_contract_<what>.sql so every older binary "
              "refuses the database plainly.", file=sys.stderr)
        return 1
    newer = [(f, base) for f, base in files
             if NAME.match(f.name) and int(NAME.match(f.name).group(1)) > base]
    for waiver in [w for f, base in newer for w in waivers(f.name, f.read_text(), base)]:
        print(f"MIGRATION-EXPAND: accepted as expand-safe: {waiver}")
    print(f"MIGRATION-EXPAND: OK — {len(newer)} migration(s) after the baselines (server 0121, "
          "node journal 0005), each additive or named a contraction")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
