#!/usr/bin/env python3
"""EXTENSION-REGISTRY: every `rb.` extension key the product's code uses is
registered on the published protocol page (`PHASE-8.6.3.5`, ADR-036).

ADR-036 lets each protocol message carry an `extensions` object of namespaced
keys; the `rb` namespace is ReasonBraid's own, and every `rb` key is listed in
one registry the book publishes: the table under `<!-- extension-registry -->`
in `docs/book/src/protocol.md`, with the messages it rides, its type, whether it
is preserved, and the leaf that owns it. A key used in code and missing there is
protocol an outside implementer cannot learn, which is the gap G8 exists to
close.

    python3 -B scripts/check_extension_registry.py              # the check
    python3 -B scripts/check_extension_registry.py --census     # registered and used keys
    python3 -B scripts/check_extension_registry.py --self-test

THE RULE: every string literal in product Rust (tracked `crates/*/src/**/*.rs`,
`#[cfg(test)]` code blanked) whose whole text is an `rb.` key is a registered
key; every registered key is well-formed and listed once. A test may send an
unregistered key on purpose (to prove it is ignored), so test code is not read.
Keys of other namespaces belong to third parties and are not checked.

⚠️ It reads string literals whole: a key assembled at run time from pieces is
not seen. At the leaf that built it the population was 0 (`git grep -E
'"rb\\.[A-Za-z0-9_]' -- '*.rs'` → 0 lines), so the check guards what comes next.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from census_route_documentation import test_block_spans  # noqa: E402  (one definition of test code)
from check_string_continuation import literals  # noqa: E402  (one tokenizer for Rust literals)

PAGE = "docs/book/src/protocol.md"
MARKER = "<!-- extension-registry -->"
# ADR-036 §3: `<namespace>.<name>`, lowercase, dot-separated; `rb` is ours.
KEY = re.compile(r"rb(?:\.[a-z][a-z0-9_]*)+")


def registered(page: str) -> tuple[list[str], list[str]]:
    """The registry's keys, and any row that is not a well-formed `rb` key."""
    after = page.split(MARKER, 1)
    if len(after) != 2:
        return [], [f"{PAGE} has no `{MARKER}` registry"]
    keys, problems = [], []
    for line in after[1].lstrip("\n").splitlines():
        if not line.startswith("|"):
            break
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if not cells or cells[0] in ("Key",) or set(cells[0]) <= set("-: "):
            continue
        key = cells[0].strip("`")
        if not KEY.fullmatch(key):
            problems.append(f"registry row `{cells[0]}` is not an `rb.` key of ADR-036's shape")
        elif key in keys:
            problems.append(f"registry key `{key}` is listed twice")
        else:
            keys.append(key)
    return keys, problems


def product_text(text: str) -> str:
    """The source with `#[cfg(test)]` code blanked, offsets kept."""
    chars = list(text)
    for start, end in test_block_spans(text):
        for index in range(start, end):
            if chars[index] != "\n":
                chars[index] = " "
    return "".join(chars)


def used(sources: dict[str, str]) -> list[tuple[str, int, str]]:
    """Every `rb.` key a product string literal spells whole, with where."""
    found = []
    for path, text in sorted(sources.items()):
        # Sound pre-filter: a literal that spells an `rb.` key whole holds `"rb.`.
        if '"rb.' not in text:
            continue
        product = product_text(text)
        for offset, literal in literals(product):
            content = literal[literal.index('"') + 1 : -1]
            if KEY.fullmatch(content):
                found.append((path, product.count("\n", 0, offset) + 1, content))
    return found


def tracked_sources() -> dict[str, str]:
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", "crates/*/src/*.rs", "crates/*/src/**/*.rs"],
        cwd=ROOT, capture_output=True, check=True,
    ).stdout.decode()
    return {path: (ROOT / path).read_text(encoding="utf-8") for path in listed.split("\0") if path}


def findings(page: str, sources: dict[str, str]) -> list[str]:
    keys, problems = registered(page)
    for path, line, key in used(sources):
        if key not in keys:
            problems.append(f"{path}:{line} uses `{key}`, which {PAGE}'s registry does not list")
    return problems


def self_test() -> int:
    page = (
        "# p\n\n" + MARKER + "\n| Key | Carried on | Type | Preserved | Owner |\n"
        "| --- | --- | --- | --- | --- |\n| `rb.trace_id` | handshake | string | no | `X.1` |\n\ntext\n"
    )
    cases = [
        ("a registered key", page, {"a.rs": 'let k = "rb.trace_id";'}, 0),
        ("an unregistered key", page, {"a.rs": 'let k = "rb.other";'}, 1),
        ("an unregistered key in test code", page,
         {"a.rs": '#[cfg(test)]\nmod t { fn f() { let k = "rb.other"; } }\n'}, 0),
        ("a third party's key", page, {"a.rs": 'let k = "acme.trace_id";'}, 0),
        ("text that merely starts with rb.", page, {"a.rs": 'let k = "rb.toml is a file";'}, 0),
        ("a key in a comment", page, {"a.rs": '// "rb.other"\nlet x = 1;'}, 0),
        ("a malformed registry row", page.replace("`rb.trace_id`", "`rb.Trace`"), {}, 1),
        ("a key listed twice", page.replace("| `X.1` |\n", "| `X.1` |\n| `rb.trace_id` | poll | string | no | `X.2` |\n"), {}, 1),
        ("a page with no registry", "# p\n", {}, 1),
    ]
    failed = 0
    for label, case_page, sources, expected in cases:
        got = len(findings(case_page, sources))
        if got != expected:
            failed += 1
            print(f"self-test FAILED: {label}: expected {expected} finding(s), got {got}", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases)} cases pass (refusals and admissions both)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    page = (ROOT / PAGE).read_text(encoding="utf-8")
    sources = tracked_sources()
    if "--census" in argv:
        keys, _ = registered(page)
        print(f"registered: {len(keys)}", *keys, sep="\n  ")
        uses = used(sources)
        print(f"used in product code: {len(uses)}", *(f"{p}:{n} {k}" for p, n, k in uses), sep="\n  ")
        return 0
    problems = findings(page, sources)
    if not problems:
        return 0
    print("EXTENSION-REGISTRY: the published extension registry and the product code disagree:", file=sys.stderr)
    for problem in problems:
        print(f"  {problem}", file=sys.stderr)
    print(f"\n  Every `rb` key is a row of {PAGE}'s registry (ADR-036 §3 and §5).", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
