#!/usr/bin/env python3
"""Keep the book's glossary whole (`BOOK.3`).

The glossary, `docs/book/src/glossary.md`, is one page: a `## X` heading per
initial letter, and under it one `### Term` per entry, alphabetical, each a
plain definition that links to the chapter explaining it. The index
(`BOOK.4`) is derived from these terms, so a term here is what the book counts
as a term.

Refused, each by name:

- an entry under the wrong letter, or out of alphabetical order;
- a term defined twice;
- an entry with no link to another page of the book;
- a term no other page uses: a definition nobody needs is noise, and usually a
  term that was renamed. An entry may list other spellings the book uses in a
  comment, `<!-- also: enrollment, enrolled -->`, and any of them counts.

Usage:
    python3 -B scripts/check_glossary.py [--self-test]
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "docs" / "book" / "src"
GLOSSARY = "glossary.md"

LETTER = re.compile(r"^## (\S)\s*$")
TERM = re.compile(r"^### (.+?)\s*$")
ALSO = re.compile(r"<!--\s*also:\s*(.*?)\s*-->")
LINK = re.compile(r"\]\(([a-z0-9-]+\.md)(?:#[^)]*)?\)")
ANCHORED = re.compile(r"\]\(([a-z0-9-]+\.md)#([^)]+)\)")


def sort_key(term: str) -> str:
    """Alphabetical, ignoring case and anything but letters, digits and spaces."""
    return re.sub(r"[^a-z0-9 ]", "", term.lower())


def entries(text: str) -> list[dict[str, object]]:
    """Each entry: its term, its letter, its body, the line it starts on."""
    found: list[dict[str, object]] = []
    letter = None
    for number, line in enumerate(text.splitlines(), start=1):
        if m := LETTER.match(line):
            letter = m.group(1)
            continue
        if m := TERM.match(line):
            found.append({"term": m.group(1), "letter": letter, "body": "", "line": number})
            continue
        if found and not line.startswith("## "):
            found[-1]["body"] = str(found[-1]["body"]) + line + "\n"
    return found


def forms(entry: dict[str, object]) -> list[str]:
    """The spellings that count as the term being used: the term without any
    parenthesised qualifier, and the forms its `also` comment lists."""
    base = re.sub(r"\s*\(.*?\)\s*", " ", str(entry["term"])).strip()
    listed = []
    if m := ALSO.search(str(entry["body"])):
        listed = [form.strip() for form in m.group(1).split(",") if form.strip()]
    return [base] + listed


def used(form: str, others: dict[str, str]) -> bool:
    pattern = re.compile(r"(?<![A-Za-z0-9])" + re.escape(form) + r"(?![A-Za-z0-9])", re.IGNORECASE)
    return any(pattern.search(text) for text in others.values())


def page_anchors(text: str) -> set[str]:
    """The heading ids mdBook gives a page, as the contents-and-index builder
    computes them (checked against the rendered book by its `--renderer`)."""
    sys.path.insert(0, str(ROOT / "scripts"))
    from build_book_pages import headings
    return {slug for _, _, slug, _ in headings(text)}


def findings(glossary: str, others: dict[str, str]) -> list[str]:
    problems: list[str] = []
    listed = entries(glossary)
    if not listed:
        return [f"{GLOSSARY} defines no term"]
    seen: dict[str, int] = {}
    previous = None
    for entry in listed:
        term, line = str(entry["term"]), entry["line"]
        key = sort_key(term)
        # A duplicate is the same term whatever its qualifier: `Role` and
        # `Role (agent)` define one word twice.
        base = sort_key(forms(entry)[0])
        if entry["letter"] is None or not key.startswith(str(entry["letter"]).lower()):
            problems.append(f"{GLOSSARY}:{line}: `{term}` is under `## {entry['letter']}`")
        if base in seen:
            problems.append(f"{GLOSSARY}:{line}: `{term}` is defined twice (first at line {seen[base]})")
        seen.setdefault(base, int(line))
        if previous is not None and key < previous:
            problems.append(f"{GLOSSARY}:{line}: `{term}` is out of alphabetical order")
        previous = key
        if not any(page != GLOSSARY for page in LINK.findall(str(entry["body"]))):
            problems.append(f"{GLOSSARY}:{line}: `{term}` links to no chapter that explains it")
        for page, slug in ANCHORED.findall(str(entry["body"])):
            if page in others and slug not in page_anchors(others[page]):
                problems.append(f"{GLOSSARY}:{line}: `{term}` links to `{page}#{slug}`, no heading there")
        if not any(used(form, others) for form in forms(entry)):
            problems.append(
                f"{GLOSSARY}:{line}: `{term}` is used on no other page "
                f"(forms tried: {', '.join(forms(entry))})"
            )
    return problems


# Pages derived from the glossary itself (`BOOK.4`): the index names every term,
# so counting it as a use would make the rule pass whatever the book says.
DERIVED = ("contents.md", "book-index.md")


def book_pages() -> dict[str, str]:
    return {
        path.name: path.read_text()
        for path in BOOK.glob("*.md")
        if path.name not in (GLOSSARY, "SUMMARY.md") + DERIVED
    }


def self_test() -> int:
    good = (
        "# Glossary\n\n## A\n\n### Adapter\n\nThe part that calls a model. "
        "See [the adapter boundary](adapter-boundary.md).\n\n"
        "### Agent role (role)\n\nAn identity. See [profiles](profiles.md).\n\n"
        "## E\n\n### Enrolment\n\n<!-- also: enrollment -->\nJoining. See [cli](cli.md).\n"
    )
    pages = {"a.md": "an adapter, an agent role, and the enrollment"}
    cases = [
        ("a whole glossary", good, pages, ""),
        ("no term at all", "# Glossary\n", pages, "defines no term"),
        ("out of order", good.replace(
            "### Adapter\n\nThe part that calls a model. See [the adapter boundary](adapter-boundary.md).\n\n"
            "### Agent role (role)\n\nAn identity. See [profiles](profiles.md).\n\n",
            "### Agent role (role)\n\nAn identity. See [profiles](profiles.md).\n\n"
            "### Adapter\n\nThe part that calls a model. See [the adapter boundary](adapter-boundary.md).\n\n"), pages,
         "out of alphabetical order"),
        ("under the wrong letter", good.replace("## E\n", "## F\n"), pages, "is under `## F`"),
        ("defined twice, once with a qualifier",
         good.replace("## E\n", "### Agent role (the same)\n\nAgain. See [cli](cli.md).\n\n## E\n"), pages,
         "defined twice"),
        ("no chapter link", good.replace("See [the adapter boundary](adapter-boundary.md).", "No link."), pages,
         "links to no chapter"),
        ("a link to itself is no chapter", good.replace("(adapter-boundary.md)", "(glossary.md#x)"), pages,
         "links to no chapter"),
        ("unused, and the also-form missing", good, {"a.md": "an adapter and an agent role"},
         "`Enrolment` is used on no other page"),
        ("the parenthesised qualifier is not required", good, {"a.md": "adapter, agent role, enrollment"}, ""),
        ("a word inside another is not a use", good, {"a.md": "readapters, an agent role, enrollment"},
         "`Adapter` is used on no other page"),
        ("an anchor that is a heading", good.replace("(cli.md)", "(cli.md#the-flow)"),
         dict(pages, **{"cli.md": "# CLI\n\n## The flow\n"}), ""),
        ("an anchor that is no heading", good.replace("(cli.md)", "(cli.md#the-flow)"),
         dict(pages, **{"cli.md": "# CLI\n\n## Another\n"}), "no heading there"),
    ]
    failed = 0
    for label, text, others, expected in cases:
        got = findings(text, others)
        ok = (not got) if not expected else (len(got) == 1 and expected in got[0])
        if not ok:
            failed += 1
            print(f"self-test FAILED: {label}: expected {expected or 'nothing'!r}, got {got}",
                  file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases)} cases pass")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    path = BOOK / GLOSSARY
    if not path.exists():
        print(f"GLOSSARY: {path.relative_to(ROOT)} does not exist", file=sys.stderr)
        return 1
    problems = findings(path.read_text(), book_pages())
    if problems:
        print(f"GLOSSARY: {len(problems)} problem(s):", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(f"GLOSSARY: OK — {len(entries(path.read_text()))} terms, sorted, each linked and used")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
