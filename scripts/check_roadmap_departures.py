#!/usr/bin/env python3
"""A departure from the frozen roadmap is decided and recorded in one step (`BOOK.2.1`).

`ROADMAP.md` v0.4.1 is frozen, so where the product deliberately does something
else, the book's qualification review lists it in *Where the build departs from
the plan on purpose*, row by row: what the plan says (its section first), what
the product does instead, and the record that decided it. The director asked on
2026-10-02 for the roadmap, the code and the book to stay in lockstep, and this
table is how a frozen plan stays in step. It was complete when `BOOK.2` wrote it
from a read of every ADR; this keeps it so.

A record that departs carries one line in its header,

    - **Departs from:** `ROADMAP.md` §9.5, §9.1

and the check refuses, each by name:

- a marked record the table does not name (a departure decided and not told);
- a record the table names that carries no marker (a row the records disown);
- a section a marker names that the first cell of no row naming that record
  quotes (the table and the record disagree on what was departed from).

A row names a record as `ADR-NNN` (`docs/adr/NNN-*.md`) or as a decision
record's file name in backticks (`docs/decisions/<name>.md`).

Usage:
    python3 -B scripts/check_roadmap_departures.py [--self-test]
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PAGE = ROOT / "docs" / "book" / "src" / "qualification-review.md"
SECTION = "## Where the build departs from the plan on purpose"
MARKER = re.compile(r"^- \*\*Departs from:\*\* (.+)$", re.MULTILINE)
SECTION_NUMBER = re.compile(r"§(\d+(?:\.\d+)*)")
ADR = re.compile(r"ADR-(\d{3})")
DECISION = re.compile(r"`(\d{4}-\d{2}-\d{2}_[^`]+\.md)`")


def table_rows(page: str) -> list[tuple[str, set[str]]]:
    """Each row: its first cell, and the records its last cell names (as keys
    `adr/NNN` or `decisions/<file>`)."""
    if SECTION not in page:
        return []
    body = page.split(SECTION, 1)[1]
    body = re.split(r"^## ", body, maxsplit=1, flags=re.MULTILINE)[0]
    rows = []
    for line in body.splitlines():
        if not line.startswith("| ") or line.startswith("| ---") or line.startswith("| The plan says"):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        names = {f"adr/{n}" for n in ADR.findall(cells[-1])}
        names |= {f"decisions/{n}" for n in DECISION.findall(cells[-1])}
        rows.append((cells[0], names))
    return rows


def record_key(path: Path) -> str:
    if path.parent.name == "adr":
        return f"adr/{path.name[:3]}"
    return f"decisions/{path.name}"


def findings(page: str, records: dict[str, str]) -> list[str]:
    """`records` maps a record key to its text."""
    problems = []
    rows = table_rows(page)
    if not rows:
        return [f"{PAGE.name} has no rows under `{SECTION}`"]
    named = set().union(*(names for _, names in rows))
    marked = {key: MARKER.search(text) for key, text in records.items()}
    for key, match in sorted(marked.items()):
        if match and key not in named:
            problems.append(f"{key} departs from {match.group(1)} and the table names it in no row")
    for key in sorted(named):
        if key not in records:
            problems.append(f"the table names {key}, which is no record")
        elif not marked.get(key):
            problems.append(f"the table names {key}, which carries no `Departs from` line")
    for key, match in sorted(marked.items()):
        if not match or key not in named:
            continue
        cells = " ".join(first for first, names in rows if key in names)
        quoted = set(SECTION_NUMBER.findall(cells))
        for number in SECTION_NUMBER.findall(match.group(1)):
            if number not in quoted:
                problems.append(f"{key} departs from §{number}, which no row naming it quotes")
    return problems


def load_records() -> dict[str, str]:
    paths = sorted((ROOT / "docs" / "adr").glob("[0-9][0-9][0-9]-*.md"))
    paths += sorted((ROOT / "docs" / "decisions").glob("*.md"))
    return {record_key(path): path.read_text() for path in paths}


def self_test() -> int:
    page = (f"# Q\n\n{SECTION}\n\n| The plan says | The product does | Decided in |\n| --- | --- | --- |\n"
            "| §9.5: tolerant | strict | ADR-036 |\n"
            "| §16.12: blocked | two gates | `2026-09-25_gate.md` |\n\n## Next\n")
    records = {"adr/036": "# ADR\n\n- **Departs from:** `ROADMAP.md` §9.5\n",
               "decisions/2026-09-25_gate.md": "# Gate\n\n- **Departs from:** `ROADMAP.md` §16.12\n",
               "adr/001": "# ADR\n\n- **Status:** fine\n"}
    cases = [
        ("a whole table", page, records, ""),
        ("a departure the table does not name", page,
         dict(records, **{"adr/001": "# ADR\n\n- **Departs from:** `ROADMAP.md` §2.7\n"}),
         "adr/001 departs from"),
        ("a row whose record carries no marker", page,
         dict(records, **{"adr/036": "# ADR\n"}), "carries no `Departs from` line"),
        ("a row naming no record", page.replace("| ADR-036 |", "| ADR-036, ADR-099 |"), records,
         "adr/099, which is no record"),
        ("a marker section the row does not quote", page,
         dict(records, **{"adr/036": "# ADR\n\n- **Departs from:** `ROADMAP.md` §9.5, §9.1\n"}),
         "§9.1, which no row naming it quotes"),
        ("no table", "# Q\n", records, "has no rows"),
    ]
    failed = 0
    for label, text, recs, expected in cases:
        got = findings(text, recs)
        ok = (not got) if not expected else (len(got) == 1 and expected in got[0])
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
    problems = findings(PAGE.read_text(), load_records())
    if problems:
        print(f"ROADMAP-DEPARTURES: {len(problems)} problem(s):", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    rows = table_rows(PAGE.read_text())
    print(f"ROADMAP-DEPARTURES: OK — {len(rows)} departures, each decided by a record that says so")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
