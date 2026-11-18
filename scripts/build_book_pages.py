#!/usr/bin/env python3
"""Derive the book's Contents page and its Index (`BOOK.4`).

The director, 2026-10-02: the book has *"a glossary, annexes and an index"* and
*"of course … a TOC too"*. Both pages are derived here and never edited by hand,
because a hand-kept index or table of contents is stale on the next commit:

- `contents.md` — every part and chapter `SUMMARY.md` lists, in its order and
  nesting, each with its one-line purpose: the first sentence of the chapter's
  *In short* section when it has one, otherwise of its first paragraph.
- `book-index.md` — every term `glossary.md` defines (and the other spellings
  its `<!-- also: … -->` comment lists), with a link to its definition and, for
  each other page that uses it, a link to the first heading it is used under.
  Fenced code does not count as a use; inline code does.

Usage:
    python3 -B scripts/build_book_pages.py            # write both pages
    python3 -B scripts/build_book_pages.py --check    # the BOOK-PAGES gate
    python3 -B scripts/build_book_pages.py --self-test
    python3 -B scripts/build_book_pages.py --renderer   # anchors against the built book

`--check` refuses when an ignored local page differs from what this derives now, and
(`BOOK.6.5`) when a chapter does not open with an *In short* a newcomer can read:
every page `SUMMARY.md` lists but the derived pages and the glossary opens with
one, and it carries no work-tracking reference, no roadmap section number and no
code block. The chapter's own detail starts at the next heading, so an expert
skips the *In short* by skipping one section. And (`BOOK.9`) it refuses a table
row glued to the paragraph above it with no delimiter row after it: mdBook
renders that row as text, which is how two capabilities fell out of a table. A
header and delimiter row directly under a paragraph do render, as a table does
after an HTML comment; both were measured on mdBook itself, not assumed.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "docs" / "book" / "src"
CONTENTS = "contents.md"
INDEX = "book-index.md"
GLOSSARY = "glossary.md"
DERIVED = (CONTENTS, INDEX)
NOTICE = "<!-- derived by scripts/build_book_pages.py; edit SUMMARY.md, the chapters or glossary.md instead -->"

SUMMARY_LINK = re.compile(r"^(\s*)- \[([^\]]+)\]\(([^)#]+\.md)\)\s*$")
# A prefix or suffix chapter: unnumbered, outside the list.
SUMMARY_LOOSE = re.compile(r"^\[([^\]]+)\]\(([^)#]+\.md)\)\s*$")
ANCHORED_LINK = re.compile(r"\]\(([a-z0-9-]+\.md)?#([^)\s]+)\)")
PART = re.compile(r"^# (?!Summary\s*$)(.+?)\s*$")
HEADING = re.compile(r"^(#{1,6})\s+(.+?)\s*#*\s*$")
FENCE = re.compile(r"^\s*(```|~~~)")
ALSO = re.compile(r"<!--\s*also:\s*(.*?)\s*-->")
sys.path.insert(0, str(Path(__file__).resolve().parent))
from census_book_shape import REF, in_short  # noqa: E402  one definition of a reference


def plain(markdown: str) -> str:
    """A heading or sentence as text: links to their text, code and emphasis bare.
    A code span is kept verbatim (an underscore in `max_delegation_depth` is not
    emphasis), and `_` emphasises only between non-word characters, as CommonMark
    has it."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", markdown)
    spans: list[str] = []

    def keep(m: re.Match) -> str:
        spans.append(m.group(1))
        return f"\x00{len(spans) - 1}\x00"

    text = re.sub(r"`([^`]*)`", keep, text)
    text = re.sub(r"(\*\*|\*)(?=\S)(.+?)(?<=\S)\1", r"\2", text)
    text = re.sub(r"(?<![A-Za-z0-9])(__|_)(?=\S)(.+?)(?<=\S)\1(?![A-Za-z0-9])", r"\2", text)
    text = re.sub("\x00(\\d+)\x00", lambda m: spans[int(m.group(1))], text)
    return text.strip()


def anchor(heading: str) -> str:
    """mdBook's heading id: alphanumerics, `_` and `-` lowercased, whitespace to
    `-`, everything else dropped (`mdbook::utils::normalize_id`)."""
    out = []
    for ch in plain(heading):
        if ch.isalnum() or ch in "_-":
            out.append(ch.lower())
        elif ch.isspace():
            out.append("-")
    return "".join(out)


def headings(text: str) -> list[tuple[int, str, str, int]]:
    """Each heading outside fenced code: (level, text, unique anchor, line)."""
    found, seen, inside = [], {}, False
    for number, line in enumerate(text.splitlines(), start=1):
        if FENCE.match(line):
            inside = not inside
            continue
        if inside:
            continue
        if m := HEADING.match(line):
            base = anchor(m.group(2))
            count = seen.get(base, 0)
            seen[base] = count + 1
            unique = base if count == 0 else f"{base}-{count}"
            found.append((len(m.group(1)), plain(m.group(2)), unique, number))
    return found


def summary_entries(summary: str) -> list[tuple[str, int, str, str]]:
    """`SUMMARY.md` as ("part", 0, title, "") and ("chapter", depth, title, file)."""
    entries = []
    for line in summary.splitlines():
        if m := PART.match(line):
            entries.append(("part", 0, m.group(1), ""))
        elif m := SUMMARY_LINK.match(line):
            entries.append(("chapter", len(m.group(1)) // 2, m.group(2), m.group(3)))
        elif m := SUMMARY_LOOSE.match(line):
            entries.append(("chapter", 0, m.group(1), m.group(2)))
    return entries


def first_sentence(text: str) -> str:
    """The first sentence of the *In short* section, else of the first paragraph."""
    lines = text.splitlines()
    start = 0
    for number, line in enumerate(lines):
        if HEADING.match(line) and plain(HEADING.match(line).group(2)).lower() == "in short":
            start = number + 1
            break
    paragraph, inside = [], False
    for line in lines[start:]:
        if FENCE.match(line):
            inside = not inside
            continue
        if inside or HEADING.match(line) or line.lstrip().startswith(("|", ">", "- ", "* ", "<!--")):
            if paragraph:
                break
            continue
        if not line.strip():
            if paragraph:
                break
            continue
        paragraph.append(line.strip())
    text = plain(" ".join(paragraph))
    m = re.search(r"^(.+?[.!?])(?:\s|$)", text)
    sentence = m.group(1) if m else text
    if len(sentence) <= 240:
        return sentence
    return sentence[:240].rsplit(" ", 1)[0].rstrip(",;:—-") + " …"


def contents(summary: str, pages: dict[str, str]) -> str:
    entries = summary_entries(summary)
    # Say the parts build on each other only when there are parts.
    order = ("in reading order, in parts arranged so that each builds on the ones before it"
             if any(kind == "part" for kind, *_ in entries) else "in the order the sidebar lists it")
    out = ["# Contents", "", NOTICE, "",
           f"Every chapter of this book, {order}, each with the sentence it opens with.", ""]
    for kind, depth, title, file in entries:
        if kind == "part":
            out += ["", f"## {title}", ""]
        elif file != CONTENTS:
            purpose = first_sentence(pages.get(file, ""))
            line = f"{'  ' * depth}- [{title}]({file})"
            out.append(f"{line} — {purpose}" if purpose else line)
    return "\n".join(out).rstrip() + "\n"


def glossary_terms(glossary: str) -> list[tuple[str, list[str]]]:
    """Each glossary term with the spellings that count as using it."""
    terms, current, forms = [], None, []
    for line in glossary.splitlines():
        if m := re.match(r"^### (.+?)\s*$", line):
            if current:
                terms.append((current, forms))
            current = m.group(1)
            forms = [re.sub(r"\s*\(.*?\)\s*", " ", current).strip()]
        elif current and (m := ALSO.search(line)):
            forms += [form.strip() for form in m.group(1).split(",") if form.strip()]
    if current:
        terms.append((current, forms))
    return terms


def first_use(text: str, forms: list[str]) -> tuple[int, str, str] | None:
    """The heading (level, text, anchor) a page first uses any form under, outside
    code. A heading that names the term is itself the place it is used."""
    patterns = [re.compile(r"(?<![A-Za-z0-9])" + re.escape(form) + r"(?![A-Za-z0-9])", re.IGNORECASE)
                for form in forms]
    marks = {line: (level, title, slug) for level, title, slug, line in headings(text)}
    current: tuple[int, str, str] = (0, "", "")
    inside = False
    for number, line in enumerate(text.splitlines(), start=1):
        if FENCE.match(line):
            inside = not inside
            continue
        if number in marks:
            current = marks[number]
            if any(p.search(current[1]) for p in patterns):
                return current
            continue
        if not inside and any(p.search(line) for p in patterns):
            return current
    return None


def index(glossary: str, summary: str, pages: dict[str, str]) -> str:
    titles = {file: title for kind, _, title, file in summary_entries(summary) if kind == "chapter"}
    order = [file for kind, _, _, file in summary_entries(summary)
             if kind == "chapter" and file not in DERIVED + (GLOSSARY,)]
    terms = glossary_terms(glossary)
    out = ["# Index", "", NOTICE, "",
           "Every term the [glossary](glossary.md) defines, with its definition first and then "
           "each chapter that uses it, linked to the first section it appears in.", ""]
    letter = None
    for term, forms in sorted(terms, key=lambda t: t[0].lower()):
        if term[0].upper() != letter:
            letter = term[0].upper()
            out += ["", f"## {letter}", ""]
        links = [f"[definition]({GLOSSARY}#{anchor(term)})"]
        for file in order:
            hit = first_use(pages.get(file, ""), forms)
            if hit is not None:
                level, heading, slug = hit
                # A page's own title is the page: name it once.
                label = titles.get(file, file) + (f" › {heading}" if level > 1 else "")
                links.append(f"[{label}]({file}#{slug})" if level > 1 else f"[{label}]({file})")
        out.append(f"- **{term}** — " + "; ".join(links))
    return "\n".join(out).rstrip() + "\n"


def broken_anchors(pages: dict[str, str]) -> list[str]:
    """Every anchored link in the book whose target has no such heading. The
    link checker strips anchors, so these landed a reader at the top of the page
    unnoticed (three, when `BOOK.3` first looked)."""
    known = {name: {slug for _, _, slug, _ in headings(text)} for name, text in pages.items()}
    broken = []
    for name, text in sorted(pages.items()):
        for number, line in enumerate(text.splitlines(), start=1):
            for target, slug in ANCHORED_LINK.findall(line):
                target = target or name
                if target in known and slug not in known[target]:
                    broken.append(f"{name}:{number} links to {target}#{slug}, which is no heading")
    return broken


def opening_problems(summary: str, pages: dict[str, str]) -> list[str]:
    """Each chapter's *In short*: present, and plain (see the module notes)."""
    problems = []
    for kind, _, _, file in summary_entries(summary):
        if kind != "chapter" or file in DERIVED + (GLOSSARY,) or file not in pages:
            continue
        body = in_short(pages[file])
        if body is None:
            problems.append(f"{file} opens with no `## In short`")
            continue
        for what, pattern in (("a work-tracking reference", REF),
                              ("a roadmap section number", re.compile(r"§\s*\d")),
                              ("a code block", re.compile(r"^\s*(```|~~~)", re.MULTILINE))):
            if m := pattern.search(body):
                problems.append(f"{file}: its In short carries {what} (`{m.group(0).strip()}`)")
    return problems


DELIMITER_ROW = re.compile(r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$")


def glued_rows(pages: dict[str, str]) -> list[str]:
    """Table rows that render as text: a line that starts AND ends with `|` (a
    wrapped list item may start with one and is prose) directly under a line of
    prose (not a row, not blank, not the end of an HTML comment), and that does
    not start a table, because no delimiter row follows it."""
    found = []
    for name, text in sorted(pages.items()):
        lines, inside = text.splitlines(), False
        for number, line in enumerate(lines, start=1):
            if FENCE.match(line):
                inside = not inside
                continue
            row = line.strip()
            if inside or not (row.startswith("|") and row.endswith("|") and len(row) > 1) or number == 1:
                continue
            above = lines[number - 2].strip()
            below = lines[number] if number < len(lines) else ""
            if above and not above.startswith("|") and not above.endswith("-->") \
                    and not DELIMITER_ROW.match(below):
                found.append(f"{name}:{number} is a table row glued to the line above; it renders as text")
    return found


def derive() -> dict[str, str]:
    summary = (BOOK / "SUMMARY.md").read_text()
    pages = {path.name: path.read_text() for path in BOOK.glob("*.md")
             if path.name not in DERIVED}
    derived = {}
    if GLOSSARY in pages:
        derived[INDEX] = index(pages[GLOSSARY], summary, pages)
    # Contents also describes the derived index. Read its fresh text, so a cold
    # checkout and a second invocation produce exactly the same page.
    derived[CONTENTS] = contents(summary, {**pages, **derived})
    return derived


def self_test() -> int:
    failed = 0

    def expect(label: str, got, want) -> None:
        nonlocal failed
        if got != want:
            failed += 1
            print(f"self-test FAILED: {label}: got {got!r}, want {want!r}", file=sys.stderr)

    expect("anchor, code and punctuation", anchor("The `extensions` slot, and *why*"), "the-extensions-slot-and-why")
    expect("anchor, a link", anchor("See [the node](node.md) — now"), "see-the-node--now")
    expect("anchor, unicode letters stay", anchor("Évidence — résumé"), "évidence--résumé")
    expect("anchor, underscores in code stay",
           anchor("What `delegable` and `max_delegation_depth` do not do"),
           "what-delegable-and-max_delegation_depth-do-not-do")
    expect("plain, _emphasis_ between words goes", plain("an _emphasised_ word"), "an emphasised word")
    expect("duplicate headings get a suffix",
           [h[2] for h in headings("# A\n## B\n## B\n```\n## not a heading\n```\n## B\n")],
           ["a", "b", "b-1", "b-2"])
    expect("summary with parts and nesting",
           summary_entries("# Summary\n\n- [I](i.md)\n\n# Part one\n\n- [A](a.md)\n  - [B](b.md)\n"),
           [("chapter", 0, "I", "i.md"), ("part", 0, "Part one", ""),
            ("chapter", 0, "A", "a.md"), ("chapter", 1, "B", "b.md")])
    expect("first sentence of the first paragraph",
           first_sentence("# T\n\n| a |\n\nIt **does** this. Then more.\n"), "It does this.")
    expect("a long sentence is cut at a word, not inside one",
           first_sentence("# T\n\n" + "word " * 60 + "end.\n").endswith("word …"), True)
    expect("the In short section wins",
           first_sentence("# T\n\nIntro words.\n\n## In short\n\nThe [point](x.md) here. More.\n"),
           "The point here.")
    page = "# P\n\n```\nadapter\n```\n\n## First\n\nno\n\n## Second\n\nAn `adapter` here.\n"
    expect("first use skips fenced code", first_use(page, ["Adapter"]), (2, "Second", "second"))
    expect("a heading naming the term is its use",
           first_use("# P\n\n## About adapters\n\n## The adapter\n\ntext\n", ["adapter"]),
           (2, "The adapter", "the-adapter"))
    expect("a word inside another is no use", first_use("# P\n\nreadapters\n", ["adapter"]), None)
    glossary = "# G\n\n## A\n\n### Agent role (role)\n\n<!-- also: role -->\nX. See [p](p.md).\n"
    expect("glossary forms", glossary_terms(glossary), [("Agent role (role)", ["Agent role", "role"])])
    summary = "# Summary\n\n- [Contents](contents.md)\n- [P](p.md)\n- [Glossary](glossary.md)\n"
    built = index(glossary, summary, {"p.md": "# P\n\n## Who\n\nA role acts.\n"})
    expect("index entry", built.splitlines()[-1],
           "- **Agent role (role)** — [definition](glossary.md#agent-role-role); [P › Who](p.md#who)")
    built = index(glossary, summary, {"p.md": "# P\n\nA role acts.\n"})
    expect("a use under the page's own title links the page", built.splitlines()[-1],
           "- **Agent role (role)** — [definition](glossary.md#agent-role-role); [P](p.md)")
    toc = contents(summary + "\n[Index](book-index.md)\n",
                   {"p.md": "# P\n\nIt does this. More.\n", "glossary.md": "# G\n\nTerms.\n",
                    "book-index.md": "# I\n\nEvery term.\n"})
    expect("no parts, no claim that parts build up",
           "in the order the sidebar lists it" in toc and "in parts" not in toc, True)
    parted = contents("# Summary\n\n# One\n\n- [P](p.md)\n", {"p.md": "# P\n\nIt does.\n"})
    expect("parts are named, and said to build up",
           ("## One" in parted, "in reading order, in parts arranged" in parted), (True, True))
    expect("contents lists every chapter but itself, suffix chapters included",
           [line for line in toc.splitlines() if line.startswith("- ")],
           ["- [P](p.md) — It does this.", "- [Glossary](glossary.md) — Terms.",
            "- [Index](book-index.md) — Every term."])
    expect("a prefix chapter outside the list",
           summary_entries("# Summary\n\n[Contents](contents.md)\n\n- [A](a.md)\n"),
           [("chapter", 0, "Contents", "contents.md"), ("chapter", 0, "A", "a.md")])
    expect("anchored links: one good, one to nowhere, one on the same page",
           broken_anchors({"a.md": "# A\n\n## Here\n\n[x](b.md#there) [y](b.md#gone) [z](#here)\n",
                           "b.md": "# B\n\n## There\n"}),
           ["a.md:5 links to b.md#gone, which is no heading"])
    summary = "# Summary\n\n- [A](a.md)\n\n[Glossary](glossary.md)\n"
    plain_page = "# A\n\n## In short\n\nPlain words.\n\n## Detail\n\nSee PHASE-1.2 and §4.1.\n"
    expect("a plain In short passes, its detail may cite, and the glossary needs none",
           opening_problems(summary, {"a.md": plain_page, "glossary.md": "# Glossary\n"}), [])
    for label, page, want in [
        ("an In short citing a task", plain_page.replace("Plain words.", "Plain (PHASE-1.2)."),
         "a work-tracking reference (`PHASE-1.2`)"),
        ("an In short citing the roadmap", plain_page.replace("Plain words.", "See §14."),
         "a roadmap section number (`§1`)"),
        ("an In short holding code", plain_page.replace("Plain words.", "```\nrb\n```"), "a code block"),
        ("a chapter with no In short", "# A\n\nWords.\n", "opens with no `## In short`"),
    ]:
        got = opening_problems(summary, {"a.md": page})
        expect(label, len(got) == 1 and want in got[0], True)
    expect("a row glued to prose is found; a header under prose, a table after a comment,"
           " a pipe in code and a list item wrapped at a pipe are not",
           glued_rows({"t.md": "# T\n\nProse.\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\nMore prose.\n"
                                "| x | y |\n\n<!-- m -->\n| k | v |\n| --- | --- |\n\n```\nok\n| z |\n```\n\n"
                                "- one of `a`\n  | `b` (prose)\n"}),
           ["t.md:9 is a table row glued to the line above; it renders as text"])
    if failed:
        return 1
    print("self-test: 27 cases pass")
    return 0


def renderer() -> int:
    """Ask the renderer, not the specification: every heading's computed anchor
    must be an id mdBook wrote into the built book (`make book` first)."""
    built = ROOT / "docs" / "book" / "book"
    if not built.exists():
        print("renderer: no built book at docs/book/book — run `make book` first", file=sys.stderr)
        return 1
    total, missing = 0, []
    for page in sorted(BOOK.glob("*.md")):
        html = built / f"{page.stem}.html"
        if page.name == "SUMMARY.md" or not html.exists():
            continue
        ids = set(re.findall(r'<h[1-6] id="([^"]+)"', html.read_text()))
        for _, _, slug, line in headings(page.read_text()):
            total += 1
            if slug not in ids:
                missing.append(f"{page.name}:{line} {slug}")
    for item in missing:
        print(f"renderer: no such id in the built page: {item}", file=sys.stderr)
    print(f"renderer: {total} headings, {len(missing)} anchors the renderer did not write")
    return 1 if missing else 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    if "--renderer" in argv:
        return renderer()
    from build_change_views import main as change_views
    if change_views(["--check", "--staged"] if "--check" in argv else []):
        return 1
    derived = derive()
    if "--check" in argv:
        stale = [name for name, text in derived.items()
                 if not (BOOK / name).exists() or (BOOK / name).read_text() != text]
        pages = {path.name: path.read_text() for path in BOOK.glob("*.md")}
        broken = (broken_anchors(pages) + opening_problems((BOOK / "SUMMARY.md").read_text(), pages)
                  + glued_rows(pages))
        if stale:
            print("BOOK-PAGES: derived page(s) out of date: " + ", ".join(stale)
                  + " — run python3 -B scripts/build_book_pages.py", file=sys.stderr)
        for item in broken:
            print(f"BOOK-PAGES: {item}", file=sys.stderr)
        if stale or broken:
            return 1
        print(f"BOOK-PAGES: OK — {', '.join(sorted(derived))} match what is derived now; "
              f"every anchored link names a heading; every chapter opens with a plain In short; "
              f"no table row renders as text")
        return 0
    for name, text in derived.items():
        (BOOK / name).write_text(text)
        print(f"wrote docs/book/src/{name}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
