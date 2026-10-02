#!/usr/bin/env python3
"""The independent node stays independent (`PHASE-8.6.5.3`).

`scripts/independent_node/node.py` is a ReasonBraid node written from the
published protocol alone, so that G8's question (can an implementation written
without this repository's code take part?) is answered by running one. The
discipline is only worth something if it holds after the first commit, so this
refuses the node when:

- it imports anything but the Python standard library (no module from this
  repository, no third-party package);
- it names a Rust source path (`*.rs`), which is how reading the code instead
  of the page would show;
- a function that sends a message does not say, in a `source:` note, which
  page section or schema it follows;
- its own `--self-test`, which holds its cached-decision rule to the cases the
  node-channel page names, fails (`PHASE-8.6.5.4`).

Usage:
    python3 -B scripts/check_independent_node.py [--self-test]
"""

from __future__ import annotations

import ast
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NODE = ROOT / "scripts" / "independent_node" / "node.py"
RUST_PATH = re.compile(r"[\w./-]+\.rs\b")
STDLIB = set(sys.stdlib_module_names) | {"__future__"}


def findings(source: str) -> list[str]:
    problems = []
    tree = ast.parse(source)
    for node in ast.walk(tree):
        names = []
        if isinstance(node, ast.Import):
            names = [alias.name for alias in node.names]
        elif isinstance(node, ast.ImportFrom):
            names = [node.module or ""] if node.level == 0 else ["." * node.level]
        for name in names:
            if name.split(".")[0] not in STDLIB:
                problems.append(f"line {node.lineno} imports `{name}`, which is not the standard library")
    for number, line in enumerate(source.splitlines(), start=1):
        for match in RUST_PATH.finditer(line):
            problems.append(f"line {number} names a Rust source path, `{match.group(0)}`")
    for function in ast.walk(tree):
        if not isinstance(function, ast.FunctionDef) or function.name == "post":
            continue
        sends = any(isinstance(call, ast.Call) and isinstance(call.func, ast.Name)
                    and call.func.id == "post" for call in ast.walk(function))
        if sends and "source:" not in (ast.get_source_segment(source, function) or ""):
            problems.append(f"`{function.name}` (line {function.lineno}) sends a message "
                            "and names no `source:`")
    return problems


def self_test() -> int:
    good = ('import json\nfrom pathlib import Path\n\ndef post(s, p, b):\n    pass\n\n'
            'def hello():\n    # source: protocol.md, "Running a node"\n    post(1, "/v1/nodes/x", {})\n')
    cases = [
        ("a node that follows the rules", good, None),
        ("a module from this repository", "import reasonbraid_tools\n" + good, "imports `reasonbraid_tools`"),
        ("a third-party package", "from cryptography import x509\n" + good, "imports `cryptography`"),
        ("a relative import", "from . import sibling\n" + good, "imports `.`"),
        ("a Rust source path", good + "# see crates/reasonbraid-server/src/api.rs\n", "names a Rust source path"),
        ("a message with no source", good.replace('    # source: protocol.md, "Running a node"\n', ""),
         "`hello` (line 7) sends a message and names no `source:`"),
    ]
    failed = 0
    for label, text, expected in cases:
        got = findings(text)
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
    problems = findings(NODE.read_text())
    # The node's own self-test holds its cached-decision rule to the cases the
    # page names (`PHASE-8.6.5.4`); a node whose rule drifted is refused too.
    own = subprocess.run([sys.executable, "-B", str(NODE), "--self-test"],
                         capture_output=True, text=True)
    if own.returncode != 0:
        problems.append(f"its own --self-test fails: {own.stderr.strip() or own.stdout.strip()}")
    if problems:
        print(f"INDEPENDENT-NODE: {NODE.relative_to(ROOT)} is no longer written from the page alone:",
              file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(f"INDEPENDENT-NODE: OK — {NODE.relative_to(ROOT)} imports only the standard library, "
          "names no Rust source, every message names its source, and its own self-test passes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
