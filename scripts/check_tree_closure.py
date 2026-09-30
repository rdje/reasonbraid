#!/usr/bin/env python3
"""TREE-CLOSURE — a tree the index calls done holds no open leaf, and a deferred
leaf says so where limits are read (`SIGNOFF-REPAIR.11.71.5`).

`docs/TASK_TREE.md` gives each tree one status. Each leaf in the tree gives its
own. Those are two statements of one fact, and nothing related them: on
2026-09-30 four trees the index called `done` (`PHASE-0` to `PHASE-3`) carried 22
leaves whose own status was not `done` (`SIGNOFF-REPAIR.11.71`). Twenty were
finished and never said so, four of them in a word no reader knew (`complete`);
`PHASE-3.7` was never built and still read `proposed`, with a gate requiring the
subtraction record Phase 3 closed without; `PHASE-2.5` was still `active`, with
the OpenTelemetry sink it once owned deferred elsewhere with no open owner.

    python3 -B scripts/check_tree_closure.py            # the census
    python3 -B scripts/check_tree_closure.py --check    # the gate
    python3 -B scripts/check_tree_closure.py --self-test
    python3 -B scripts/check_tree_closure.py --at REV    # the census at a commit

THE FOUR RULES:

  1. every leaf in a tree whose index row says `done` has its own status `done`
     or `deferred` (read through `scripts/leaf_reader.py`, both leaf forms);
  2. every leaf, in any tree, whose status is `deferred` is named in backticks
     on `docs/book/src/qualification-review.md`, the page a reader trusts for
     what is not true today;
  3. every leaf's status, in any tree, is a word of the lifecycle
     `docs/TASK_TREE.md` documents — so `done` stays the one closed word, and a
     finished leaf cannot hide behind a synonym only its author reads as closed;
  4. an open leaf whose nearest ancestor leaf is `done` is named, by its id, in
     that ancestor's own status (`SIGNOFF-REPAIR.11.73`). A parent may close ahead
     of a child it defers, and fourteen did; none of them said so, and one said
     *"every child done"* beside the open one. Only the NEAREST done ancestor is
     asked: a grandparent cannot be asked to name every grandchild. ⚠️ A child is
     named by its own id in backticks: a range (`` `.3.1`–`.3` ``) does not name
     the leaves inside it, so write the open one out.

⛔ RULE 2 IS WHAT MAKES `deferred` MORE THAN A POLITER `proposed`. Without it the
word would close a tree over work nobody will be told is missing, which is the
defect this gate exists for, one word later.

⚠️ WHAT THIS DOES NOT DO. It cannot tell whether a `done` leaf is finished, or
whether a deferral's trigger is honest; it proves the narrower thing that went
wrong: a closed tree whose leaves say otherwise. A leaf with no readable status
counts as open under rule 1; rule 3 judges only a word it can read.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import leaf_reader  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INDEX = ROOT / "docs" / "TASK_TREE.md"
TASKS = ROOT / "docs" / "tasks"
PAGE = ROOT / "docs" / "book" / "src" / "qualification-review.md"

ROW = re.compile(r"^\| \[`(?P<tree>[A-Z][A-Z0-9-]*)`\]\(tasks/(?P<file>[\w.-]+\.md)\) \| `(?P<status>[\w-]+)` \|")
CLOSED = {"done", "deferred"}
# `docs/TASK_TREE.md`, *Leaf lifecycle (statuses)*: the words a leaf's status may take.
LIFECYCLE = {"proposed", "pending", "active", "in_progress", "blocked", "done", "deferred"}


def index_rows(index: str) -> list[tuple[str, str, str]]:
    """(tree, file, status) for every tree row of the index."""
    return [(m["tree"], m["file"], m["status"]) for m in map(ROW.match, index.splitlines()) if m]


def open_leaves(tree: str) -> list[tuple[str, int, str]]:
    """(id, line, status) for each leaf of a done tree that is neither done nor deferred."""
    return [(leaf.id, leaf.start, leaf.status or "unreadable")
            for leaf in leaf_reader.leaves(tree) if leaf.status not in CLOSED]


def unnamed_deferrals(tree: str, page: str) -> list[tuple[str, int]]:
    """(id, line) for each deferred leaf the qualification review never names."""
    return [(leaf.id, leaf.start) for leaf in leaf_reader.leaves(tree)
            if leaf.status == "deferred" and f"`{leaf.id}`" not in page]


def unknown_words(tree: str) -> list[tuple[str, int, str]]:
    """(id, line, word) for each leaf whose status is not a lifecycle word."""
    return [(leaf.id, leaf.start, leaf.status) for leaf in leaf_reader.leaves(tree)
            if leaf.status is not None and leaf.status not in LIFECYCLE]


def status_text(lines: list[str], leaf) -> str:
    """A leaf's own status: its status line and the list form's continuation lines."""
    at = (leaf.statuses or leaf.opened)[0][0]
    field = lines[at - 1]
    indent = len(field) - len(field.lstrip())
    block = [field]
    for line in lines[at:]:
        if not line.strip() or len(line) - len(line.lstrip()) <= indent:
            break
        if re.match(r"^\s*(- |[A-Z][\w -]*: )", line):
            break
        block.append(line)
    return " ".join(block)


def unnamed_open_children(tree: str) -> list[tuple[str, int, str]]:
    """(child, line, ancestor) for each open leaf whose nearest ancestor leaf is
    `done` and does not name it in its own status (rule 4)."""
    lines = tree.split("\n")
    found = leaf_reader.leaves(tree)
    by = {leaf.id: leaf for leaf in found}
    out = []
    for leaf in found:
        if leaf.status in CLOSED or "." not in leaf.id:
            continue
        ancestor = leaf.id.rsplit(".", 1)[0]
        while ancestor not in by and "." in ancestor:
            ancestor = ancestor.rsplit(".", 1)[0]
        parent = by.get(ancestor)
        if parent is None or parent.status != "done":
            continue
        relative = leaf.id[len(leaf.id.split(".")[0]):]
        text = status_text(lines, parent)
        if f"`{relative}`" not in text and f"`{leaf.id}`" not in text:
            out.append((leaf.id, leaf.start, parent.id))
    return out


def breaches(index: str, read, page: str) -> list[str]:
    """Every breach of the three rules, as printable lines. `read(file)` returns a tree's text."""
    out: list[str] = []
    for tree, file, status in index_rows(index):
        text = read(file)
        if text is None:
            continue
        if status == "done":
            for leaf, line, own in open_leaves(text):
                out.append(f"docs/tasks/{file}:{line}: {leaf} reads `{own}` in `{tree}`, which the index calls `done`")
        for leaf, line in unnamed_deferrals(text, page):
            out.append(f"docs/tasks/{file}:{line}: {leaf} is `deferred` and "
                       f"{PAGE.relative_to(ROOT)} never names it")
        for leaf, line, word in unknown_words(text):
            out.append(f"docs/tasks/{file}:{line}: {leaf} reads `{word}`, which is not a word of "
                       f"the lifecycle docs/TASK_TREE.md documents")
        for leaf, line, parent in unnamed_open_children(text):
            out.append(f"docs/tasks/{file}:{line}: {leaf} is open under {parent}, which reads "
                       f"`done` and does not name it in its status")
    return out


def read_tree(file: str) -> str | None:
    path = TASKS / file
    return path.read_text(encoding="utf-8") if path.is_file() else None


def at(rev: str):
    """The index, a tree reader and the page as they stood at `rev`, for calibration."""
    import subprocess

    def show(path: str) -> str | None:
        done = subprocess.run(["git", "-C", str(ROOT), "show", f"{rev}:{path}"],
                              capture_output=True, text=True)
        return done.stdout if done.returncode == 0 else None

    return (show("docs/TASK_TREE.md") or "", lambda file: show(f"docs/tasks/{file}"),
            show("docs/book/src/qualification-review.md") or "")


def run(check: bool, rev: str | None = None) -> int:
    if rev:
        index, read, page = at(rev)
    else:
        index, read, page = INDEX.read_text(encoding="utf-8"), read_tree, PAGE.read_text(encoding="utf-8")
    found = breaches(index, read, page)
    if not found:
        print("TREE-CLOSURE: OK — every tree the index calls done holds only done or deferred "
              "leaves, and every deferred leaf is named on the qualification review")
        return 0
    stream = sys.stderr if check else sys.stdout
    print(f"TREE-CLOSURE: {len(found)} breach(es)", file=stream)
    for line in found:
        print(f"  {line}", file=stream)
    print("  A tree is done when its leaves are. Close the leaf (`done`), defer it with a trigger "
          "(`deferred`, named on the qualification review), or reopen the tree.", file=stream)
    return 1 if check else 0


def self_test() -> int:
    failures = cases = 0

    def expect(name: str, got, want) -> None:
        nonlocal failures, cases
        cases += 1
        if got != want:
            failures += 1
            print(f"FAIL {name}: got {got!r}, want {want!r}")

    index = "\n".join([
        "| Tree | Status | Frontier | Scope |",
        "| --- | --- | --- | --- |",
        "| [`T`](tasks/T.md) | `done` | complete | repo-local |",
        "| [`U`](tasks/U.md) | `active` | `.1` | repo-local |",
    ])
    listed = "\n".join([
        "## Task Tree", "",
        "- ID: `T.1`", "  Status: `done`", "",
        "  - ID: `T.1.1`", "    Status: `done`", "",
        "- ID: `T.2`", "  Status: `deferred` — not built.", "",
    ])
    headed = "\n".join([
        "### U.1 — a", "", "- Status: `pending`", "",
        "### U.2 — b", "", "- Status: `deferred`", "",
    ])
    trees = {"T.md": listed, "U.md": headed}
    page = "| a limit | a trigger | `T.2` |\n| another | its trigger | `U.2` |\n"

    expect("rows", index_rows(index), [("T", "T.md", "done"), ("U", "U.md", "active")])
    expect("a done tree of done and named-deferred leaves passes", breaches(index, trees.get, page), [])

    # Rule 1, in the list form: an open leaf in a done tree.
    reopened = dict(trees, **{"T.md": listed.replace("    Status: `done`", "    Status: `active`")})
    expect("an active leaf in a done tree is refused",
           [b.split(": ", 1)[1] for b in breaches(index, reopened.get, page)],
           ["T.1.1 reads `active` in `T`, which the index calls `done`",
            "T.1.1 is open under T.1, which reads `done` and does not name it in its status"])
    # `complete` is not a second closed word.
    worded = dict(trees, **{"T.md": listed.replace("  Status: `done`\n\n  - ID", "  Status: `complete`\n\n  - ID")})
    expect("`complete` in a done tree is refused as open and as an unknown word",
           [b.split(": ", 1)[1] for b in breaches(index, worded.get, page)],
           ["T.1 reads `complete` in `T`, which the index calls `done`",
            "T.1 reads `complete`, which is not a word of the lifecycle docs/TASK_TREE.md documents"])
    # Rule 3 holds in a tree that is not done, and every lifecycle word passes it.
    synonym = dict(trees, **{"U.md": headed.replace("- Status: `pending`", "- Status: `closed`")})
    expect("a synonym in an active tree is refused by rule 3 alone",
           [b.split(": ", 1)[1] for b in breaches(index, synonym.get, page)],
           ["U.1 reads `closed`, which is not a word of the lifecycle docs/TASK_TREE.md documents"])
    for word in sorted(LIFECYCLE - {"deferred"}):
        lived = dict(trees, **{"U.md": headed.replace("- Status: `pending`", f"- Status: `{word}`")})
        expect(f"`{word}` is a lifecycle word", breaches(index, lived.get, page), [])
    # A leaf with no status is open.
    silent = dict(trees, **{"T.md": listed + "- ID: `T.3`\n  Goal: nothing said\n"})
    expect("a leaf without a status is refused",
           [b.split(": ", 1)[1] for b in breaches(index, silent.get, page)],
           ["T.3 reads `unreadable` in `T`, which the index calls `done`"])
    # Rule 1 reads the heading form too, and only when the index says done.
    closed_u = index.replace("[`U`](tasks/U.md) | `active`", "[`U`](tasks/U.md) | `done`")
    expect("a pending heading-form leaf in a done tree is refused", len(breaches(closed_u, trees.get, page)), 1)
    # Rule 2, in both forms: a deferral the page never names.
    expect("an unnamed list-form deferral is refused",
           [b.split(": ", 1)[1] for b in breaches(index, trees.get, "| a limit | a trigger | `U.2` |\n")],
           ["T.2 is `deferred` and docs/book/src/qualification-review.md never names it"])
    expect("an unnamed heading-form deferral is refused, in a tree that is not done",
           len(breaches(index, trees.get, "| a limit | a trigger | `T.2` |\n")), 1)
    # A prefix is not a name: `T.2` must not be satisfied by `T.2.1`.
    expect("a longer id does not name a shorter one",
           len(breaches(index, trees.get, "`T.2.1` and `U.2`")), 1)
    # A missing tree file is not this gate's to judge (INDEX-FRONTIER owns the link).
    expect("a missing tree file is skipped", breaches(index, {"U.md": headed}.get, page), [])
    # Rule 4, in the list form: a done parent above an open child it does not name.
    ahead = listed.replace("  - ID: `T.1.1`\n    Status: `done`", "  - ID: `T.1.1`\n    Status: `pending`")
    active = index.replace("[`T`](tasks/T.md) | `done`", "[`T`](tasks/T.md) | `active`")
    expect("an open child its done parent does not name is refused",
           [b.split(": ", 1)[1] for b in breaches(active, dict(trees, **{"T.md": ahead}).get, page)],
           ["T.1.1 is open under T.1, which reads `done` and does not name it in its status"])
    named = ahead.replace("  Status: `done`\n\n  - ID", "  Status: `done` — closed ahead of `.1.1`, deferred\n\n  - ID")
    expect("a named open child passes", breaches(active, dict(trees, **{"T.md": named}).get, page), [])
    wrapped = ahead.replace("  Status: `done`\n\n  - ID", "  Status: `done` — closed ahead of\n    `.1.1`, deferred\n\n  - ID")
    expect("the list form's continuation line is the status too",
           breaches(active, dict(trees, **{"T.md": wrapped}).get, page), [])
    # In the heading form, and past a missing level to the nearest ancestor that exists.
    deep = headed.replace("### U.2 — b", "### U.1.4.2 — b") .replace("### U.1 — a\n\n- Status: `pending`", "### U.1 — a\n\n- Status: `done`")
    expect("the nearest existing ancestor is asked, in the heading form",
           [b.split(": ", 1)[1] for b in breaches(index, dict(trees, **{"U.md": deep}).get, "`T.2` `U.1.4.2`")],
           [])
    deep_open = deep.replace("### U.1.4.2 — b\n\n- Status: `deferred`", "### U.1.4.2 — b\n\n- Status: `blocked`")
    expect("an unnamed open grandchild is refused at its nearest ancestor",
           [b.split(": ", 1)[1] for b in breaches(index, dict(trees, **{"U.md": deep_open}).get, "`T.2`")],
           ["U.1.4.2 is open under U.1, which reads `done` and does not name it in its status"])

    if failures:
        print(f"TREE-CLOSURE self-test: {failures} failure(s)")
        return 1
    print(f"TREE-CLOSURE self-test: OK ({cases} cases)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    rev = argv[argv.index("--at") + 1] if "--at" in argv else None
    return run("--check" in argv, rev)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
