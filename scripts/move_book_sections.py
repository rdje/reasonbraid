#!/usr/bin/env python3
"""Move sections of a book page to other pages, losing nothing (`BOOK.6`).

The director, 2026-10-02: material too technical for a chapter goes to annexes.
A page here grew by appending, so separating it is a mechanical job that must be
exact: every line lands once, every link that crossed a page still lands on its
heading, and nothing a test or a gate reads goes missing silently.

A plan (JSON) names the source page, an optional *In short* for it, and for each
destination page its title, its opening and the sections it takes. A section is
named by its heading's anchor and moves with its whole subtree (every heading
below it until one at its own level or higher); `shift` re-levels the moved
headings, never a `#` inside fenced code. Destinations are written in the
source's order of sections.

A destination that exists already takes the moved sections where the plan says,
`"after": "<anchor>"`, just past that section's subtree; its own anchors must not
change, so an insertion that would renumber one (a duplicate title placed above
a heading of the same title) is refused.

    {"page": "authority.md",
     "in_short": ["How authority works …"],
     "moves": [{"to": "annex-authority.md",
                "opening": ["# Annex C — …", "", "## In short", "", "…"],
                "sections": [{"anchor": "guard-lifetime-and-failure-handling", "shift": -1}]}]}

Then every link in the book whose anchor moved is rewritten to its new page
(and within a page that now holds the heading, to `#anchor`). Before writing,
the conservation check compares the source's non-blank lines with the moved and
remaining ones, heading levels and link targets normalised and the inserted
openings removed: any line lost or doubled refuses the write.

Usage:
    python3 -B scripts/move_book_sections.py <plan.json>            # dry run
    python3 -B scripts/move_book_sections.py <plan.json> --write
    python3 -B scripts/move_book_sections.py --self-test
"""

from __future__ import annotations

import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "docs" / "book" / "src"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_book_pages import FENCE, headings  # noqa: E402

LINK = re.compile(r"\]\(([a-z0-9-]+\.md)?#([^)\s]+)\)")


class PlanError(ValueError):
    """The plan does not describe a clean move."""


def subtree(heads: list[tuple[int, str, str, int]], anchor: str, last_line: int) -> tuple[int, int, int]:
    """The (first line, last line, level) of the section `anchor` heads."""
    for i, (level, _, slug, line) in enumerate(heads):
        if slug == anchor:
            end = last_line
            for later_level, _, _, later_line in heads[i + 1:]:
                if later_level <= level:
                    end = later_line - 1
                    break
            return line, end, level
    raise PlanError(f"no heading with the anchor `{anchor}`")


def fenced_lines(lines: list[str]) -> set[int]:
    inside, found = False, set()
    for number, line in enumerate(lines, start=1):
        if FENCE.match(line):
            inside = not inside
        elif inside:
            found.add(number)
    return found


def normalise(line: str) -> str:
    line = re.sub(r"^#+(\s)", r"#\1", line)
    return LINK.sub("](#)", line)


def plan_move(plan: dict, pages: dict[str, str]) -> dict[str, str]:
    """The pages after the move, or a PlanError."""
    source = plan["page"]
    text = pages[source]
    lines = text.split("\n")
    last = len(lines) - (1 if lines[-1] == "" else 0)
    heads = headings(text)
    heading_lines = {line for *_, line in heads}
    fenced = fenced_lines(lines)
    owner: dict[int, tuple[str, int]] = {}
    hosts: dict[str, tuple[list[str], int]] = {}
    for move in plan["moves"]:
        to = move["to"]
        if to == source:
            raise PlanError(f"`{to}` cannot take sections from itself")
        if to not in pages:
            if "after" in move:
                raise PlanError(f"`{to}` does not exist, so there is nothing to insert after")
            continue
        if "after" not in move:
            raise PlanError(f"`{to}` exists already; name the section to insert `after`")
        host = pages[to].split("\n")
        host_last = len(host) - (1 if host[-1] == "" else 0)
        _, end, _ = subtree(headings(pages[to]), move["after"], host_last)
        hosts[to] = (host[:host_last], end)
    for move in plan["moves"]:
        for section in move["sections"]:
            first, end, _ = subtree(heads, section["anchor"], last)
            for number in range(first, end + 1):
                if number in owner:
                    raise PlanError(f"line {number} is claimed twice (`{section['anchor']}`)")
                owner[number] = (move["to"], int(section.get("shift", 0)))
    out: dict[str, list[str]] = {move["to"]: list(move.get("opening", [])) for move in plan["moves"]}
    kept: list[str] = []
    for number, line in enumerate(lines[:last], start=1):
        if number not in owner:
            kept.append(line)
            continue
        target, shift = owner[number]
        if shift and number in heading_lines and number not in fenced:
            m = re.match(r"^(#+)(\s.*)$", line)
            level = len(m.group(1)) + shift
            if level < 2:
                raise PlanError(f"line {number} would rise to a page title")
            line = "#" * level + m.group(2)
        out[target].append(line)
    if plan.get("in_short"):
        if not kept or not kept[0].startswith("# "):
            raise PlanError(f"`{source}` does not open with its title")
        kept[1:1] = ["", "## In short", ""] + list(plan["in_short"])
    result = {source: "\n".join(kept).rstrip("\n") + "\n"}
    inserted_at: dict[str, tuple[int, int]] = {}  # a host's inserted lines, 0-based [start, stop)
    for name, body in out.items():
        if name not in hosts:
            result[name] = "\n".join(body).rstrip("\n") + "\n"
            continue
        host, end = hosts[name]
        before_part, after_part = host[:end], host[end:]
        if before_part and before_part[-1].strip():
            before_part = before_part + [""]
        while body and not body[-1].strip():
            body = body[:-1]
        block = body + ([""] if after_part else [])
        inserted_at[name] = (len(before_part), len(before_part) + len(block))
        result[name] = "\n".join(before_part + block + after_part).rstrip("\n") + "\n"
    # Conservation: every non-blank source line exactly once, openings aside.
    inserted = Counter()
    for move in plan["moves"]:
        inserted.update(normalise(x) for x in move.get("opening", []) if x.strip())
    if plan.get("in_short"):
        inserted.update(normalise(x) for x in ["## In short"] + list(plan["in_short"]) if x.strip())
    before = Counter(normalise(x) for x in lines[:last] if x.strip())
    for host, _ in hosts.values():
        before.update(normalise(x) for x in host if x.strip())
    after = Counter(normalise(x) for body in result.values() for x in body.split("\n") if x.strip())
    after.subtract(inserted)
    after = +after
    if before != after:
        lost, extra = before - after, after - before
        raise PlanError(f"conservation failed: {sum(lost.values())} line(s) lost, "
                        f"{sum(extra.values())} extra; first lost: {list(lost)[:2]}")
    # Where each anchor of the source page now lives, with its new id.
    moved: dict[str, tuple[str, str]] = {}
    new_heads = {name: [h for h in headings(body)] for name, body in result.items()}
    for name, body_heads in new_heads.items():
        if name in inserted_at:
            start, stop = inserted_at[name]
            kept_slugs = [h[2] for h in body_heads if not start < h[3] <= stop]
            if kept_slugs != [h[2] for h in headings(pages[name])]:
                raise PlanError(f"inserting into `{name}` would renumber one of its own anchors")
            body_heads = [h for h in body_heads if start < h[3] <= stop]
        titles = [(h[1], h[2]) for h in body_heads]
        for level, title, slug, line in heads:
            if owner.get(line, (source, 0))[0] != name:
                continue
            match = next((new for t, new in titles if t == title), None)
            if match is None:
                raise PlanError(f"heading `{title}` was lost from `{name}`")
            titles.remove((title, match))
            moved[slug] = (name, match)

    def rewrite(page: str, body: str, was_source: bool) -> str:
        def sub(m: re.Match) -> str:
            target, slug = m.group(1), m.group(2)
            local = target is None
            if local and not was_source:
                return m.group(0)
            if not local and target != source:
                return m.group(0)
            if slug not in moved:
                return m.group(0)
            name, new = moved[slug]
            return f"](#{new})" if name == page else f"]({name}#{new})"
        return LINK.sub(sub, body)

    final = {}
    for name, body in result.items():
        if name not in inserted_at:
            final[name] = rewrite(name, body, True)
            continue
        start, stop = inserted_at[name]
        parts = body.split("\n")
        final[name] = "\n".join([rewrite(name, "\n".join(parts[:start]), False),
                                 rewrite(name, "\n".join(parts[start:stop]), True),
                                 rewrite(name, "\n".join(parts[stop:]), False)])
    for name, body in pages.items():
        if name in final:
            continue
        rewritten = rewrite(name, body, False)
        if rewritten != body:
            final[name] = rewritten
    return final


def self_test() -> int:
    page = ("# Page\n\nLead.\n\n## Keep\n\nSee [the guard](#guard).\n\n## Guard\n\nInternals.\n\n"
            "### Detail\n\n```\n# not a heading\n```\n\n## Tail\n\nEnd.\n")
    other = "# Other\n\nSee [guard](page.md#guard) and [keep](page.md#keep) and [own](#here).\n\n## Here\n"
    plan = {"page": "page.md", "in_short": ["Plain."],
            "moves": [{"to": "annex.md", "opening": ["# Annex", "", "Intro."],
                       "sections": [{"anchor": "guard", "shift": 0}]}]}
    failed = 0

    def expect(label, got, want):
        nonlocal failed
        if got != want:
            failed += 1
            print(f"self-test FAILED: {label}: got {got!r}, want {want!r}", file=sys.stderr)

    out = plan_move(plan, {"page.md": page, "other.md": other})
    expect("the section and its subtree move, code untouched",
           out["annex.md"], "# Annex\n\nIntro.\n## Guard\n\nInternals.\n\n### Detail\n\n```\n# not a heading\n```\n")
    expect("the source keeps the rest, with its In short",
           out["page.md"].split("\n")[:5], ["# Page", "", "## In short", "", "Plain."])
    expect("a local link that crossed a page is rewritten",
           "See [the guard](annex.md#guard)." in out["page.md"], True)
    expect("another page's links follow; its own anchors are left alone",
           out["other.md"].split("\n")[2],
           "See [guard](annex.md#guard) and [keep](page.md#keep) and [own](#here).")
    shifted = plan_move({**plan, "moves": [{**plan["moves"][0],
                         "sections": [{"anchor": "detail", "shift": -1}]}]}, {"page.md": page})
    expect("a shift re-levels headings only", "## Detail" in shifted["annex.md"]
           and "# not a heading" in shifted["annex.md"], True)
    host = "# Host\n\n## First\n\nSee [first](#first).\n\n## Last\n\nEnd.\n"
    into = {"page": "page.md", "moves": [{"to": "host.md", "after": "first",
                                          "sections": [{"anchor": "guard"}]}]}
    out = plan_move(into, {"page.md": page, "host.md": host, "other.md": other})
    expect("an existing page takes the section after the named one, its own links untouched",
           out["host.md"], "# Host\n\n## First\n\nSee [first](#first).\n\n## Guard\n\nInternals.\n\n"
           "### Detail\n\n```\n# not a heading\n```\n\n## Last\n\nEnd.\n")
    expect("and links follow the section into it",
           "[guard](host.md#guard)" in out["other.md"] and "[the guard](host.md#guard)" in out["page.md"], True)
    out = plan_move(into, {"page.md": page.replace("Internals.", "Internals; see [keep](#keep)."),
                           "host.md": host})
    expect("a moved section's link to what stayed now names the page it stayed on",
           "Internals; see [keep](page.md#keep)." in out["host.md"], True)
    own = "# Host\n\n## Detail\n\nSee [mine](#detail).\n\n## After\n\nAgain [mine](#detail).\n"
    out = plan_move({**into, "moves": [{**into["moves"][0], "after": "detail"}]},
                    {"page.md": page, "host.md": own})
    expect("a host's own link keeps its anchor when a moved heading shares the title",
           "See [mine](#detail)." in out["host.md"] and "Again [mine](#detail)." in out["host.md"]
           and "### Detail" in out["host.md"], True)
    for label, bad, pages_, message in [
        ("an insertion that renumbers the host's anchors", into,
         {"page.md": page, "host.md": host.replace("## Last", "## Guard")}, "renumber"),
        ("inserting after a section of a page that does not exist",
         {**into, "moves": [{**into["moves"][0], "to": "nowhere.md"}]}, {"page.md": page}, "does not exist"),
        ("an existing page with no place named",
         {**into, "moves": [{k: v for k, v in into["moves"][0].items() if k != "after"}]},
         {"page.md": page, "host.md": host}, "insert `after`"),
    ]:
        try:
            plan_move(bad, pages_)
            got = "accepted"
        except PlanError as error:
            got = str(error)
        expect(label, message in got, True)
    for label, bad, message in [
        ("an unknown anchor", {**plan, "moves": [{**plan["moves"][0], "sections": [{"anchor": "nope"}]}]},
         "no heading"),
        ("a line claimed twice", {**plan, "moves": [{**plan["moves"][0],
         "sections": [{"anchor": "guard"}, {"anchor": "detail"}]}]}, "claimed twice"),
        ("rising to a title", {**plan, "moves": [{**plan["moves"][0],
         "sections": [{"anchor": "guard", "shift": -1}]}]}, "page title"),
    ]:
        try:
            plan_move(bad, {"page.md": page})
            got = "accepted"
        except PlanError as error:
            got = str(error)
        expect(label, message in got, True)
    if failed:
        return 1
    print("self-test: 15 cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    if not argv:
        print(__doc__, file=sys.stderr)
        return 1
    plan = json.loads(Path(argv[0]).read_text())
    pages = {path.name: path.read_text() for path in BOOK.glob("*.md")}
    try:
        final = plan_move(plan, pages)
    except PlanError as error:
        print(f"move_book_sections: refused: {error}", file=sys.stderr)
        return 1
    for name in sorted(final):
        state = "new" if name not in pages else "changed"
        print(f"{state:8} docs/book/src/{name} ({len(final[name].split(chr(10)))} lines)")
    if "--write" in argv:
        for name, body in final.items():
            (BOOK / name).write_text(body)
        print("written")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
