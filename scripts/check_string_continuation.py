#!/usr/bin/env python3
"""STRING-CONTINUATION: a Rust string literal never holds, inside one source
line, the indentation of a line break that lost its `\\` (`SIGNOFF-REPAIR.11.75`).

A long message is written across lines with a trailing `\\`, which drops the
newline and the next line's leading spaces. When the break is joined without
that continuation, the next line's indentation lands in the text: a `400`
refusal read *"requires the current step to be                          `evidence_request`"*,
and the `digest_note` written into every Git acquisition's stored receipt carried
two runs of 29 spaces. Measured before the repair: 8 sites, 5 of them text a
client reads or a row stores. A reviewer reads past it in a diff, because the
run sits mid-line in a long literal.

    python3 -B scripts/check_string_continuation.py              # the check
    python3 -B scripts/check_string_continuation.py --census     # every run of 2+ spaces, by length
    python3 -B scripts/check_string_continuation.py --self-test

THE RULE: in an ordinary (non-raw) string literal of a tracked `*.rs` file, a
run of `MIN_RUN` or more spaces between two non-space characters on one source
line, unless it follows an escape such as `\\n` (indentation after an escaped
newline is deliberate).

⚠️ WHY `MIN_RUN` IS 8, measured over every tracked `*.rs` file at the commit
before the repair with `--census`: every deliberate run was 2 spaces (column
separators, fixtures) or 4 (indentation after `\\n`); every lost continuation was
10 to 29, an indentation depth. 8 refuses all of them, admits all of those, and
leaves alignment of up to 7 spaces free.

⚠️ SCOPE. Raw strings (`r"…"`, `r#"…"#`) are verbatim text whose spacing is
deliberate, and are not read; nor are comments. Tests are read, because a
test's message is what its failure prints. It reads tokens, not Rust: a nested
block comment is followed, a macro that builds text from pieces is not.
"""

from __future__ import annotations

import bisect
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MIN_RUN = 8

TOKEN = re.compile(
    r"""
      (?P<line>//[^\n]*)
    | (?P<block>/\*)
    | (?P<raw>(?<![A-Za-z0-9_])[bc]?r(?P<hashes>\#*)")
    | (?P<char>(?<![A-Za-z0-9_])b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]{1,6}\}|[^\n])|[^\\'\n])')
    | (?P<lifetime>'[A-Za-z_][A-Za-z0-9_]*)
    | (?P<string>(?<![A-Za-z0-9_])[bc]?"(?:\\.|[^"\\])*")
    """,
    re.VERBOSE | re.DOTALL,
)
# A run between two non-space characters, on one physical line of the literal.
RUN = re.compile(r"(?<=[^ \n])( {2,})(?=[^ \n])")
# The run directly follows an escape that ends a line or tabulates: `\n`, `\r`, `\t`.
AFTER_ESCAPE = re.compile(r"\\[nrt]$")


def block_end(text: str, start: int) -> int:
    """The offset just past the block comment opening at `start`, nesting followed."""
    depth, at = 1, start + 2
    while depth and at < len(text):
        if text.startswith("/*", at):
            depth, at = depth + 1, at + 2
        elif text.startswith("*/", at):
            depth, at = depth - 1, at + 2
        else:
            at += 1
    return at


def literals(text: str):
    """Every ordinary string literal as (offset of its opening quote, its source text)."""
    at = 0
    while (match := TOKEN.search(text, at)) is not None:
        if match.group("block") is not None:
            at = block_end(text, match.start())
        elif match.group("raw") is not None:
            close = '"' + match.group("hashes")
            end = text.find(close, match.end())
            at = len(text) if end < 0 else end + len(close)
        elif match.group("string") is not None:
            yield match.start(), match.group("string")
            at = match.end()
        else:
            at = match.end()


def runs(text: str, min_run: int):
    """Every run of at least `min_run` spaces, as (offset, length), in `text`."""
    for offset, literal in literals(text):
        # The content only: an opening `b"` or `"` and the closing `"` are not
        # characters of the text, so spaces before the closing quote are trailing.
        opening = literal.index('"') + 1
        position = offset + opening
        for segment in literal[opening:-1].split("\n"):
            for match in RUN.finditer(segment):
                if len(match.group(1)) >= min_run and not AFTER_ESCAPE.search(segment[: match.start()]):
                    yield position + match.start(), len(match.group(1))
            position += len(segment) + 1


def tracked_rust() -> list[str]:
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", "*.rs"], cwd=ROOT, capture_output=True, check=True
    ).stdout.decode()
    return sorted(path for path in listed.split("\0") if path)


def findings(min_run: int = MIN_RUN) -> list[tuple[str, int, int, str]]:
    found = []
    for path in tracked_rust():
        text = (ROOT / path).read_text(encoding="utf-8")
        # Sound pre-filter: a run inside a literal is a run in the file's text.
        if not re.search("[^ \n] {%d,}[^ \n]" % min_run, text):
            continue
        hits = list(runs(text, min_run))
        if not hits:
            continue  # the common case: no line index needed
        newlines = [match.start() for match in re.finditer("\n", text)]
        lines = text.split("\n")
        for offset, length in hits:
            line = bisect.bisect_left(newlines, offset) + 1
            found.append((path, line, length, lines[line - 1].strip()[:140]))
    return found


def self_test() -> int:
    cases = [
        ('let m = "requires the step to be            `evidence_request`";', [12]),
        ('let m = "a long message \\\n            continued properly";', []),
        ('let m = "two  spaces and seven       spaces";', []),
        ('let m = "eight        spaces";', [8]),
        ('let m = "line\\n        indented after an escape";', []),
        ('let m = r"raw          text is verbatim";', []),
        ('let m = r#"raw "quoted"          text"#;', []),
        ('// a comment with "a          run"', []),
        ('/* outer /* inner "a          run" */ still comment */ let x = 1;', []),
        ("let c = '\"'; let m = \"after a char literal          run\";", [10]),
        ("fn f<'a>(x: &'a str) -> &'a str { \"lifetime then          run\" }", [10]),
        ('let m = format!("{x} —          {y}");', [10]),
        ('let m = "escaped \\"quote\\"          then a run";', [10]),
        ('let m = "ends with spaces          ";', []),
        ('let m = c"ordinary C string          text";', [10]),
        ('let m = cr#"raw C string \"quoted\"          text"#;', []),
        ('let m = br#"raw byte string \"quoted\"          text"#;', []),
    ]
    failed = 0
    for source, expected in cases:
        got = [length for _, length in runs(source, MIN_RUN)]
        if got != expected:
            failed += 1
            print(f"self-test FAILED: {source!r}: expected {expected}, got {got}", file=sys.stderr)
    if failed:
        return 1
    print(f"self-test: {len(cases)} cases pass (refusals and admissions both)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    if "--census" in argv:
        every = findings(min_run=2)
        print("run length -> runs:", dict(sorted(Counter(length for *_, length, _ in every).items())))
        for path, line, length, source in sorted(every, key=lambda f: -f[2]):
            print(f"{length:3}  {path}:{line}  {source}")
        return 0
    found = findings()
    if not found:
        return 0
    print(
        "STRING-CONTINUATION: a string literal holds a run of spaces on one source line —\n"
        "the indentation of a line break that lost its trailing `\\`:",
        file=sys.stderr,
    )
    for path, line, length, source in found:
        print(f"  {path}:{line}  ({length} spaces)  {source}", file=sys.stderr)
    print(
        "\n  Break the literal with a trailing `\\` (it drops the newline and the next\n"
        "  line's indentation), or write it on one line. Deliberate spacing belongs in\n"
        "  a raw string.",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
