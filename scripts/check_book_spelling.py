#!/usr/bin/env python3
"""One spelling for each word the book uses (`BOOK.7`).

`BOOK.3`'s census found the book spelling *enrollment* and *enrolment*, and
*journaled* and *journalled*, side by side: 130 against 51, and 14 against 3, in
the chapters at `REASONBRAID-DOC-0243` (`BOOK.3` had counted 117 and 50). A reader who searches for one misses the other. The
book takes the US spelling, as the code's identifiers and routes do (`enroll`,
`NodeEnrollRequest`, `/v1/nodes/enroll`). The code's own prose still mixes the
two, and some server messages say *enrolment*. Those are the server's words, and
the book quotes them as they are.

The check refuses the other spelling in the book's prose. Fenced code, inline
code, link targets and HTML comments are not prose and are left alone: they hold
identifiers, file names and the server's own text. The derived pages follow
their chapters and are not read.

Usage:
    python3 -B scripts/check_book_spelling.py              # the BOOK-SPELLING gate
    python3 -B scripts/check_book_spelling.py --fix        # rewrite the prose in place
    python3 -B scripts/check_book_spelling.py --self-test

`--fix` refuses to change a heading, because that moves its anchor: rename such
a heading by hand and rewrite the links to it.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "docs" / "book" / "src"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_book_pages import DERIVED, FENCE, HEADING  # noqa: E402

# The other spelling → the book's. Whole words only, so *enrolled* and
# *enrolling*, which the two spellings share, are never touched.
SPELLING = {
    "enrolment": "enrollment",
    "enrolments": "enrollments",
    "enrol": "enroll",
    "enrols": "enrolls",
    "journalled": "journaled",
    "journalling": "journaling",
}
WORD = re.compile(r"\b(" + "|".join(sorted(SPELLING, key=len, reverse=True)) + r")\b", re.IGNORECASE)
# What is not prose, inside a paragraph: inline code (it may wrap a line, never a
# paragraph), a link target, an HTML comment.
NOT_PROSE = re.compile(r"`[^`]*`|\]\([^)]*\)|<!--.*?-->", re.DOTALL)


def prose_mask(text: str) -> list[bool]:
    """For each character of `text`, whether it is prose."""
    mask = [True] * len(text)
    offset, inside, block = 0, False, []
    lines = text.split("\n")
    starts = []
    for line in lines:
        starts.append(offset)
        offset += len(line) + 1
    for number, line in enumerate(lines):
        if FENCE.match(line) or inside:
            for i in range(starts[number], starts[number] + len(line)):
                mask[i] = False
        if FENCE.match(line):
            inside = not inside
    for paragraph in re.finditer(r"(?:[^\n]+\n?)+", text):
        for m in NOT_PROSE.finditer(paragraph.group(0)):
            for i in range(paragraph.start() + m.start(), paragraph.start() + m.end()):
                mask[i] = False
    return mask


def respell(word: str) -> str:
    wanted = SPELLING[word.lower()]
    if word.isupper():
        return wanted.upper()
    if word[0].isupper():
        return wanted[0].upper() + wanted[1:]
    return wanted


def findings(name: str, text: str) -> list[tuple[int, int, str]]:
    """(line, offset, word) for each other spelling in the page's prose."""
    mask = prose_mask(text)
    return [(text.count("\n", 0, m.start()) + 1, m.start(), m.group(0))
            for m in WORD.finditer(text) if mask[m.start()]]


def fixed(name: str, text: str) -> str:
    """The page with its prose respelled, or a ValueError naming a heading."""
    found = findings(name, text)
    lines = text.split("\n")
    for line, _, word in found:
        if HEADING.match(lines[line - 1]):
            raise ValueError(f"{name}:{line}: a heading says `{word}`; its anchor would move")
    out, last = [], 0
    for _, start, word in found:
        out.append(text[last:start])
        out.append(respell(word))
        last = start + len(word)
    out.append(text[last:])
    return "".join(out)


def pages() -> dict[str, str]:
    return {p.name: p.read_text() for p in sorted(BOOK.glob("*.md"))
            if p.name not in DERIVED and p.name != "SUMMARY.md"}


def self_test() -> int:
    failed = 0

    def expect(label: str, got, want) -> None:
        nonlocal failed
        if got != want:
            failed += 1
            print(f"self-test FAILED: {label}: got {got!r}, want {want!r}", file=sys.stderr)

    page = ("# P\n\nEnrolment is joining; a node may re-enrol. It was journalled.\n\n"
            "Shared: enrolled, enrolling, enrollment.\n\n"
            "`enrolment` in code, [a link](d/2026_enrolment.md), <!-- also: enrolment -->,\n"
            "and a span that wraps `GET\n/v1/enrolment` a line.\n\n```\nenrolment in a fence\n```\n")
    expect("the other spelling in prose is found, by line, and nothing else is",
           [(line, word) for line, _, word in findings("p.md", page)],
           [(3, "Enrolment"), (3, "enrol"), (3, "journalled")])
    expect("the fix respells the prose, keeping case, and leaves the rest",
           fixed("p.md", page).split("\n")[2],
           "Enrollment is joining; a node may re-enroll. It was journaled.")
    expect("and the rest of the page is untouched",
           fixed("p.md", page).split("\n")[3:], page.split("\n")[3:])
    try:
        fixed("h.md", "# H\n\n## Enrolment\n")
        got = "accepted"
    except ValueError as error:
        got = str(error)
    expect("a heading is refused, since its anchor would move", "anchor would move" in got, True)
    expect("a capitalised word stays capitalised; an all-capital one stays so",
           (respell("Enrol"), respell("JOURNALLED")), ("Enroll", "JOURNALED"))
    if failed:
        return 1
    print("self-test: 5 cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    book = pages()
    if "--fix" in argv:
        changed = 0
        try:
            new = {name: fixed(name, text) for name, text in book.items()}
        except ValueError as error:
            print(f"check_book_spelling: refused: {error}", file=sys.stderr)
            return 1
        for name, text in new.items():
            if text != book[name]:
                (BOOK / name).write_text(text)
                changed += 1
        print(f"check_book_spelling: respelled {changed} page(s)")
        return 0
    found = [(name, line, word) for name, text in book.items() for line, _, word in findings(name, text)]
    for name, line, word in found:
        print(f"BOOK-SPELLING: {name}:{line} says `{word}`; the book spells it "
              f"`{respell(word)}`", file=sys.stderr)
    if found:
        print("BOOK-SPELLING: run python3 -B scripts/check_book_spelling.py --fix", file=sys.stderr)
        return 1
    print(f"BOOK-SPELLING: OK — {len(book)} pages spell each word one way")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
