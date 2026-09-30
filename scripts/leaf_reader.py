#!/usr/bin/env python3
"""One reading of a task-tree leaf, for both forms (`SIGNOFF-REPAIR.11.70.2`).

A leaf is written in one of two forms. The LIST form is the one
`docs/tasks/TEMPLATE.md` prescribes, and every `PHASE-*` tree uses it: an item
`- ID: \\`<ID>\\`` at any indent, with its fields (`Status:`, `Goal:`, …) and its
bullets indented beneath it. The HEADING form is `SIGNOFF-REPAIR`'s: a heading
`### <ID> — <title>` with `- Status:` and the other fields as bullets.

The gates that read leaves were written against the heading form alone, and
`scripts/census_leaf_forms.py` measured four of them blind to the list form.
This module is the one place a leaf is read, so the next gate cannot learn only
one form again.

A leaf's SECTION is its own text: from the line that opens it to the line
before the next leaf opens or any heading begins. A list-form tree writes a
child as a LATER item, not as text nested inside its parent, so the next `- ID:`
ends a leaf whatever its indent. Fenced blocks are never read as structure.

An ATTACHED section is a heading that is not a leaf's own but NAMES one — the
template's `## Acceptance Checklist` sections, `SIGNOFF-REPAIR`'s `## Commit
acceptance — <ID>` — and it belongs to the first leaf id its heading names, as
the gates read it before this module: a leaf's evidence is its own section and
every section attached to it.

A BULLET is read whole: its first line and every following line indented more
deeply than its marker, up to a blank line or the next bullet. A long box wraps
in both forms, and a gate reading only its first line misses what the rest says:
that is how `REASONBRAID-REPAIR-0600`'s false LOCKSTEP box passed.

    python3 -B scripts/leaf_reader.py --sections FILE        # <id> <form> <start> <end>, attached sections too
    python3 -B scripts/leaf_reader.py --attached FILE        # <id> attached <start> <end>
    python3 -B scripts/leaf_reader.py --units FILE           # <line> <id> for every line inside a leaf or attached section
    python3 -B scripts/leaf_reader.py --statuses FILE...     # <path> <id> <form> <line> <value>
    python3 -B scripts/leaf_reader.py --leaf-at FILE LINE    # the leaf a line falls in
    python3 -B scripts/leaf_reader.py --bullets-at FILE LINES # <id> <start> <end> <bullet, joined>, once per bullet
    python3 -B scripts/leaf_reader.py --bullets FILE ID      # <start> <end> <bullet, joined>
    python3 -B scripts/leaf_reader.py --all-bullets FILE     # <id> <status> <start> <end> <bullet, joined>
    python3 -B scripts/leaf_reader.py --self-test
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass, field

# A tree's own id has no dot (`PHASE-8`): the list form writes it as the first
# item, with a status of its own.
LEAF_ID = r"[A-Z](?:[A-Z0-9-]*[A-Z0-9])?(?:\.\d+)*"
LIST_OPEN = re.compile(rf"^(?P<indent>[ ]*)- ID: `(?P<id>{LEAF_ID})`")
# A heading-form leaf always carries a dot: a dotless heading (`### WP0 — …`
# in `PHASE-0`) is a section of prose, not a leaf.
HEADING_OPEN = re.compile(rf"^#{{3,6}} (?P<id>{LEAF_ID}\.\d+) — ")
ANY_HEADING = re.compile(r"^[ ]{0,3}#{1,6}[ \t]")
# Any indent: inside a list item a fence is indented with the item's content,
# which CommonMark's three-space limit for a TOP-LEVEL fence would reject.
FENCE = re.compile(r"^[ ]*(```+|~~~+)")
# A status line: a list-form field (`Status: ` at the field indent) or a
# heading-form bullet (`- Status: `). `Opened:` is how some heading leaves
# state the status they were opened with.
STATUS = re.compile(r"^[ ]*(?:- )?(?P<kind>Status|Opened): `(?P<value>[\w-]+)`")
# A heading leaf opened and closed in one commit says so in one bullet and has no
# status word: `census_open_leaves` has read it as `done` since `SIGNOFF-REPAIR.12.3`,
# and until `SIGNOFF-REPAIR.11.73` this reader read no status at all.
OPENED_AND_CLOSED = re.compile(r"^- Opened and closed\b")
BULLET = re.compile(r"^(?P<indent>[ ]*)[-*+] ")
# The first leaf id a non-leaf heading names, anywhere in its text: the reading the
# gates had of an attached section before this module, kept so their verdicts hold.
NAMED_ID = re.compile(r"[A-Z][A-Z0-9-]+(?:\.\d+)+")


@dataclass
class Leaf:
    id: str
    form: str
    start: int  # 1-based, the line that opens the leaf
    end: int  # 1-based, inclusive: the leaf's own last line
    statuses: list[tuple[int, str]] = field(default_factory=list)  # (line, value), `Status:` only
    opened: list[tuple[int, str]] = field(default_factory=list)  # (line, value), `Opened:` only

    @property
    def status(self) -> str | None:
        """The leaf's own status: its `Status:` line, else its `Opened:` one."""
        for found in (self.statuses, self.opened):
            if found:
                return found[0][1]
        return None


def fenced(lines: list[str]) -> list[bool]:
    """Whether each line is inside (or opens or closes) a fenced block."""
    inside, mark, out = False, "", []
    for line in lines:
        m = FENCE.match(line)
        if m:
            kind = m.group(1)[0]
            if not inside:
                inside, mark = True, kind
                out.append(True)
                continue
            if kind == mark:
                inside = False
                out.append(True)
                continue
        out.append(inside)
    return out


def leaves(text: str) -> list[Leaf]:
    """Every leaf of a tree's text, in document order, with its own section."""
    lines = text.split("\n")
    fence = fenced(lines)
    found: list[Leaf] = []
    current: Leaf | None = None
    for number, line in enumerate(lines, start=1):
        if fence[number - 1]:
            continue
        opened = LIST_OPEN.match(line) or HEADING_OPEN.match(line)
        if opened or ANY_HEADING.match(line):
            if current:
                current.end = number - 1
                found.append(current)
                current = None
            if opened:
                form = "list" if opened.re is LIST_OPEN else "heading"
                current = Leaf(opened.group("id"), form, number, number)
            continue
        if current:
            status = STATUS.match(line)
            if status:
                bucket = current.statuses if status.group("kind") == "Status" else current.opened
                bucket.append((number, status.group("value")))
            elif OPENED_AND_CLOSED.match(line):
                current.opened.append((number, "done"))
    if current:
        current.end = len(lines)
        found.append(current)
    for leaf in found:
        while leaf.end > leaf.start and not lines[leaf.end - 1].strip():
            leaf.end -= 1
    return found


def attached(text: str) -> list[Leaf]:
    """Every ATTACHED section: a heading that opens no leaf but names one, with
    the lines to the next heading, attributed to the first id it names. Its
    status lines are its own (`statuses`, `opened`); its form is `attached`."""
    lines = text.split("\n")
    fence = fenced(lines)
    found: list[Leaf] = []
    current: Leaf | None = None
    for number, line in enumerate(lines, start=1):
        if fence[number - 1]:
            continue
        if ANY_HEADING.match(line):
            if current:
                current.end = number - 1
                found.append(current)
                current = None
            named = None if HEADING_OPEN.match(line) else NAMED_ID.search(line)
            if named:
                current = Leaf(named.group(0), "attached", number, number)
            continue
        if current:
            status = STATUS.match(line)
            if status:
                bucket = current.statuses if status.group("kind") == "Status" else current.opened
                bucket.append((number, status.group("value")))
    if current:
        current.end = len(lines)
        found.append(current)
    for part in found:
        while part.end > part.start and not lines[part.end - 1].strip():
            part.end -= 1
    return found


def leaf_at(text: str, line: int) -> Leaf | None:
    """The leaf whose own section holds `line`, if any."""
    for leaf in leaves(text):
        if leaf.start <= line <= leaf.end:
            return leaf
    return None


def bullets(text: str, leaf: Leaf) -> list[tuple[int, int, str]]:
    """The bullets of a leaf's section (or an attached one), each read WHOLE:
    (first line, last line, the text with its continuation lines joined by
    single spaces)."""
    lines = text.split("\n")
    fence = fenced(lines)
    out: list[tuple[int, int, str]] = []
    number = leaf.start + 1
    while number <= leaf.end:
        line = lines[number - 1]
        m = BULLET.match(line)
        if not m or fence[number - 1]:
            number += 1
            continue
        indent = len(m.group("indent"))
        parts, last = [line.strip()], number
        follow = number + 1
        while follow <= leaf.end:
            nxt = lines[follow - 1]
            if not nxt.strip() or fence[follow - 1] or BULLET.match(nxt):
                break
            if len(nxt) - len(nxt.lstrip(" ")) <= indent:
                break
            parts.append(nxt.strip())
            last = follow
            follow += 1
        out.append((number, last, " ".join(parts)))
        number = last + 1
    return out


def bullets_at(text: str, numbers: list[int]) -> list[tuple[str, int, int, str]]:
    """The WHOLE bullet around each line: (the leaf or attached section it is
    in, its first line, its last line, its text joined), once per bullet. A
    line in no leaf and no attached section is returned as itself, with no id."""
    lines = text.split("\n")
    spans = leaves(text) + attached(text)
    out: list[tuple[str, int, int, str]] = []
    seen: set[tuple[int, int]] = set()
    for number in sorted(set(numbers)):
        span = next((s for s in spans if s.start <= number <= s.end), None)
        if span is None:
            if (number, number) not in seen and 0 < number <= len(lines):
                seen.add((number, number))
                out.append(("", number, number, lines[number - 1].strip()))
            continue
        for start, end, joined in bullets(text, span):
            if start <= number <= end and (start, end) not in seen:
                seen.add((start, end))
                out.append((span.id, start, end, joined))
    return out


def self_test() -> int:
    listed = "\n".join([
        "# P: a tree",
        "## Task Tree",
        "",
        "- ID: `P`",
        "  Status: `active`",
        "",
        "  - ID: `P.1`",
        "    Status: `done` — closed",
        "    Goal: a goal that wraps",
        "      onto a second line.",
        "    - [x] **LOCKSTEP** — the book and",
        "      `CHANGELOG.md`.",
        "    - [x] **FIX** — one line.",
        "",
        "  - ID: `P.1.1`",
        "    Status: `pending`",
        "    Status: `done`",
        "    ```",
        "    - ID: `P.9` inside a fence is not a leaf",
        "    ```",
        "",
        "- ID: `P.2`",
        "  Status: `pending`",
        "",
        "## Current Frontier",
        "",
        "| 1 | `P.1.1` | `pending` | next |",
    ])
    found = leaves(listed)
    assert [(l.id, l.form) for l in found] == [
        ("P", "list"), ("P.1", "list"), ("P.1.1", "list"), ("P.2", "list")], found
    by = {l.id: l for l in found}
    assert (by["P"].start, by["P"].end) == (4, 5), by["P"]
    assert (by["P.1"].start, by["P.1"].end) == (7, 13), by["P.1"]
    assert (by["P.2"].start, by["P.2"].end) == (22, 23), "a heading ends the last leaf"
    assert by["P.1"].status == "done" and by["P.1.1"].statuses == [(16, "pending"), (17, "done")]
    assert all(l.id != "P.9" for l in found), "a fenced `- ID:` is not a leaf"
    assert leaf_at(listed, 12).id == "P.1" and leaf_at(listed, 26) is None
    got = bullets(listed, by["P.1"])
    assert got == [(11, 12, "- [x] **LOCKSTEP** — the book and `CHANGELOG.md`."),
                   (13, 13, "- [x] **FIX** — one line.")], got

    heading = "\n".join([
        "# S: a tree",
        "",
        "### S.1 — a leaf",
        "",
        "- Status: `done` — closed.",
        "- [x] **LOCKSTEP** — the book and",
        "  `MEMORY.md`.",
        "",
        "#### S.1.1 — a child",
        "",
        "- Opened: `pending` by someone.",
        "",
        "#### S.1.2 — found and fixed at once",
        "",
        "- Opened and closed: `done`; one commit.",
        "",
        "## Current Frontier",
        "",
        "### Notes, not a leaf",
        "- Status: `done` is prose here.",
    ])
    found = leaves(heading)
    assert [(l.id, l.form, l.start, l.end) for l in found] == [
        ("S.1", "heading", 3, 7), ("S.1.1", "heading", 9, 11), ("S.1.2", "heading", 13, 15)], found
    assert found[1].status == "pending" and found[1].statuses == [], "`Opened:` stands in"
    assert found[2].status == "done" and found[2].statuses == [], "opened and closed is done"
    assert bullets(heading, found[0])[1] == (6, 7, "- [x] **LOCKSTEP** — the book and `MEMORY.md`.")
    assert leaf_at(heading, 20) is None, "a heading that is not a leaf ends the last one"
    assert leaves("### WP0 — a work package\n\n- Status: `done`\n") == [], "a dotless heading"
    appendix = ("### SR.1 — a leaf\n\n- Status: `done`\n\n"
                "## Commit acceptance — SR.1\n\n- [x] **NO REGRESSION** — rc=0\n")
    parts = attached(appendix)
    assert [(a.id, a.form, a.start) for a in parts] == [("SR.1", "attached", 5)], parts
    assert bullets(appendix, parts[0]) == [(7, 7, "- [x] **NO REGRESSION** — rc=0")]
    assert leaves(appendix)[0].end == 3, "an attached heading ends the leaf's own section"
    around = bullets_at(listed, [12, 11, 13, 25])
    assert around == [("P.1", 11, 12, "- [x] **LOCKSTEP** — the book and `CHANGELOG.md`."),
                      ("P.1", 13, 13, "- [x] **FIX** — one line."),
                      ("", 25, 25, "## Current Frontier")], around
    assert attached(heading) == [], "a leaf's own heading is not an attachment of itself"
    print("leaf_reader: self-test OK (both forms: a section ends at the next leaf or any heading, "
          "a fenced `- ID:` is not a leaf, `Opened:` or *opened and closed* stands in for a missing `Status:`, two status "
          "lines are both reported, and a wrapped bullet is read whole)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    mode, path, *rest = argv
    if mode == "--statuses":
        for each in [path, *rest]:
            with open(each, encoding="utf-8") as stream:
                text = stream.read()
            for leaf in leaves(text) + attached(text):
                for line, value in leaf.statuses:
                    print(f"{each}\t{leaf.id}\t{leaf.form}\t{line}\t{value}")
        return 0
    with open(path, encoding="utf-8") as stream:
        text = stream.read()
    if mode == "--sections":
        for leaf in leaves(text) + attached(text):
            print(f"{leaf.id}\t{leaf.form}\t{leaf.start}\t{leaf.end}")
    elif mode == "--units":
        for leaf in leaves(text) + attached(text):
            for number in range(leaf.start, leaf.end + 1):
                print(f"{number}\t{leaf.id}")
    elif mode == "--attached":
        for part in attached(text):
            print(f"{part.id}\t{part.form}\t{part.start}\t{part.end}")
    elif mode == "--bullets-at":
        with open(rest[0], encoding="utf-8") as stream:
            numbers = [int(n) for n in stream.read().split()]
        for leaf_id, start, end, joined in bullets_at(text, numbers):
            print(f"{leaf_id}\t{start}\t{end}\t{joined}")
    elif mode == "--leaf-at":
        leaf = leaf_at(text, int(rest[0]))
        print(leaf.id if leaf else "")
    elif mode == "--all-bullets":
        for leaf in leaves(text) + attached(text):
            for start, end, joined in bullets(text, leaf):
                print(f"{leaf.id}\t{leaf.status or ''}\t{start}\t{end}\t{joined}")
    elif mode == "--bullets":
        match = [leaf for leaf in leaves(text) if leaf.id == rest[0]]
        for leaf in match[:1]:
            for start, end, joined in bullets(text, leaf):
                print(f"{start}\t{end}\t{joined}")
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
