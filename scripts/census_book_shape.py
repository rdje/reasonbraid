#!/usr/bin/env python3
"""Census the book's shape: how much of each page a newcomer can read.

`BOOK.1` (the director, 2026-10-02: the book builds up for newcomers without
boring experts, and gains a glossary, annexes and an index). Before the book is
reshaped it is measured, and after each reshaping the same instrument says
whether a page moved, so "more approachable" is a number that can be re-derived
rather than a feeling.

Per page, in `SUMMARY.md` order:

- `words` — the page's size;
- `refs` — references to this project's own work tracking (a task-leaf id such
  as `PHASE-8.6.4` or `` `.6.4.3` ``, a work unit such as `REPAIR-0644`), which
  mean nothing to a reader without the repository;
- `refs/kw` — those per thousand words, the page's density of project jargon;
- `first` — those within the page's first 300 words, the screen a newcomer
  reads before deciding whether to go on;
- `short` — those inside the page's *In short* section, the plain opening each
  chapter gains (`BOOK.6`), or `-` where the page has none yet: the target is 0;
- `marks` — warning and emphasis marks (⚠️ ⛔ 🔴 ⭐ 🔎), which in this book
  usually open a repair history;
- `code%` — the share of lines inside fenced blocks;
- `paths` — how many tracked files outside the book name the page, which a
  move must carry with it (tests that read the page, gates that quote it).

Usage:
    python3 -B scripts/census_book_shape.py [--json]
    python3 -B scripts/census_book_shape.py --self-test

⛔ A census, never a gate: what a newcomer can read is a judgement over prose,
and these numbers only point at where to look.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "docs" / "book" / "src"
FIRST_SCREEN_WORDS = 300

# A task-leaf id (`PHASE-8.6.4`, `SIGNOFF-REPAIR.11.80`, `RB-SEED.2`), a relative
# leaf id in backticks (`` `.6.4.3` ``), or a work unit (`REPAIR-0644`, `DOC-0228`).
REF = re.compile(
    r"\b(?:PHASE-\d+(?:\.\d+)*|SIGNOFF-REPAIR(?:\.\d+)+|[A-Z][A-Z-]+\.\d+(?:\.\d+)*"
    r"|(?:REPAIR|DOC|SHOWCASE|MAINTENANCE)-\d{4})\b"
    r"|`\.\d+(?:\.\d+)*`"
)
MARKS = ("⚠️", "⛔", "🔴", "⭐", "🔎")
FENCE = re.compile(r"^\s*(```|~~~)")


def summary_pages(summary: str) -> list[str]:
    """The pages `SUMMARY.md` links, in order."""
    return re.findall(r"\]\(([^)#]+\.md)(?:#[^)]*)?\)", summary)


def in_short(text: str) -> str | None:
    """The body of the page's `## In short` section, or None."""
    m = re.search(r"^## In short\s*$(.*?)(?=^#{1,2} |\Z)", text, re.MULTILINE | re.DOTALL)
    return m.group(1) if m else None


def measure(text: str) -> dict[str, float]:
    words = text.split()
    short = in_short(text)
    refs = REF.findall(text)
    first = REF.findall(" ".join(words[:FIRST_SCREEN_WORDS]))
    lines = text.splitlines()
    fenced, inside = 0, False
    for line in lines:
        if FENCE.match(line):
            inside = not inside
            fenced += 1
        elif inside:
            fenced += 1
    return {
        "words": len(words),
        "refs": len(refs),
        "refs_per_kw": round(1000 * len(refs) / len(words), 1) if words else 0.0,
        "first": len(first),
        "short": None if short is None else len(REF.findall(short)),
        "marks": sum(text.count(mark) for mark in MARKS),
        "code_pct": round(100 * fenced / len(lines)) if lines else 0,
    }


def citing_files(page: str) -> int:
    """Tracked files outside the book that name the page."""
    result = subprocess.run(
        ["git", "grep", "-l", "-F", page, "--", ".", ":!docs/book"],
        cwd=ROOT, capture_output=True, text=True,
    )
    return len([line for line in result.stdout.splitlines() if line])


def census() -> list[dict[str, object]]:
    rows = []
    for page in summary_pages((BOOK / "SUMMARY.md").read_text()):
        row: dict[str, object] = {"page": page}
        row.update(measure((BOOK / page).read_text()))
        row["paths"] = citing_files(page)
        rows.append(row)
    return rows


def report(rows: list[dict[str, object]]) -> None:
    print(f"{'page':30} {'words':>6} {'refs':>5} {'refs/kw':>8} {'first':>5} {'short':>5} "
          f"{'marks':>5} {'code%':>5} {'paths':>5}")
    for row in rows:
        short = "-" if row["short"] is None else row["short"]
        print(f"{row['page']:30} {row['words']:>6} {row['refs']:>5} {row['refs_per_kw']:>8} "
              f"{row['first']:>5} {short:>5} {row['marks']:>5} {row['code_pct']:>5} {row['paths']:>5}")
    total = sum(int(row["words"]) for row in rows)
    refs = sum(int(row["refs"]) for row in rows)
    print(f"\n{len(rows)} pages, {total} words, {refs} work-tracking references "
          f"({round(1000 * refs / total, 1) if total else 0} per thousand words)")


def self_test() -> int:
    cases = [
        ("a leaf id", "see PHASE-8.6.4 for it", 1),
        ("the corrective tree", "owned by SIGNOFF-REPAIR.11.80", 1),
        ("another tree", "the BOOK.1 census and RB-SEED.2", 2),
        ("a relative leaf in backticks", "closed by `.6.4.3`", 1),
        ("a work unit", "commit REPAIR-0644 and DOC-0228", 2),
        ("a section number is not a ref", "ROADMAP.md §9.5 and version 0.5", 0),
        ("a version string is not a ref", "reasonbraid/0.5 and channel 6", 0),
        ("an unbackticked decimal is not a ref", "4.5 seconds", 0),
    ]
    failed = 0
    for label, text, expected in cases:
        got = measure(text)["refs"]
        if got != expected:
            failed += 1
            print(f"self-test FAILED: {label}: expected {expected}, got {got}", file=sys.stderr)
    shape = measure("# T\n\n```text\na\nb\n```\nplain ⚠️ text\n")
    if (shape["code_pct"], shape["marks"]) != (57, 1):
        failed += 1
        print(f"self-test FAILED: fences and marks: {shape}", file=sys.stderr)
    first = measure(" ".join(["w"] * FIRST_SCREEN_WORDS) + " PHASE-1.2")
    if (first["refs"], first["first"]) != (1, 0):
        failed += 1
        print(f"self-test FAILED: a ref after the first screen: {first}", file=sys.stderr)
    shorts = (measure("# T\n\n## In short\n\nPlain words.\n\n## Detail\n\nPHASE-1.2 here.\n")["short"],
              measure("# T\n\nNo opening yet.\n")["short"],
              measure("# T\n\n## In short\n\nSee PHASE-1.2.\n")["short"])
    if shorts != (0, None, 1):
        failed += 1
        print(f"self-test FAILED: the In short column: {shorts}", file=sys.stderr)
    order = summary_pages("- [A](a.md)\n  - [B](sub/b.md#x)\n- [C](c.md)")
    if order != ["a.md", "sub/b.md", "c.md"]:
        failed += 1
        print(f"self-test FAILED: summary order: {order}", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases) + 4} cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    rows = census()
    if "--json" in argv:
        print(json.dumps(rows, indent=2))
    else:
        report(rows)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
