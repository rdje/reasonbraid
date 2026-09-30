#!/usr/bin/env python3
"""Which leaf-reading gates see which leaf FORM (`SIGNOFF-REPAIR.11.70.1`).

A task-tree leaf is written in one of two forms. The LIST form is the one
`docs/tasks/TEMPLATE.md` prescribes, and every `PHASE-*` tree uses it:

    - ID: `PHASE-8.5.4.4.7`
      Status: `pending`
      Goal: ...

The HEADING form is `SIGNOFF-REPAIR`'s own dialect:

    ### SIGNOFF-REPAIR.11.70.2 — a title

    - Status: `pending` ...

The gates that read a leaf were built against the heading form. This census
MEASURES, rather than reads off each gate's source, which forms each gate sees:
in a detached scratch worktree of HEAD under `target/`, it injects the SAME
defect into a pending leaf of each form in the real trees, stages it, runs the
gate, and records whether it fires. A clean run first proves the gate passes
untouched, so a firing is the injection's and nothing else's.

    python3 -B scripts/census_leaf_forms.py              # the table
    python3 -B scripts/census_leaf_forms.py --self-test  # the injections, pure text

⚠️ A gate that fires on neither form is reported as such: the injection may not
be the defect that gate reads, and the census says so rather than guessing.
"""

from __future__ import annotations

import re
import subprocess
import sys
import uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

ROOT = Path(__file__).resolve().parents[1]
LIST_TREE = "docs/tasks/PHASE-8.md"
HEADING_TREE = "docs/tasks/SIGNOFF-REPAIR.md"
PROBE_CODE = "crates/reasonbraid-server/src/lib.rs"

LIST_LEAF = re.compile(r"^(?P<indent>[ ]*)- ID: `(?P<id>[A-Z][A-Z0-9-]*(?:\.\d+)+)`\n(?P=indent)  Status: `pending`", re.M)
HEADING_LEAF = re.compile(r"^#{3,6} (?P<id>[A-Z][A-Z0-9-]*(?:\.\d+)+) — [^\n]*\n\n- Status: `pending`", re.M)
ROW_ONE = re.compile(r"^\| 1 \| `(?P<id>[^`]+)` \| `(?P<status>[\w-]+)` \|", re.M)


@dataclass
class Leaf:
    """A pending leaf's id, the line that opens it, and the text a field of it
    is written with: an indent and a bullet for the list form, a bullet for
    the heading form."""
    form: str
    id: str
    status_line: str
    field: str

    def insert_after_status(self, text: str, line: str) -> str:
        """`text` with `line` added as a field of this leaf, just after its status."""
        at = text.index(self.status_line) + len(self.status_line)
        end = text.index("\n", at)
        return text[: end + 1] + self.field + line + "\n" + text[end + 1 :]


def pending_leaf(text: str, form: str) -> Leaf:
    """The first pending leaf of `form` in a tree's text."""
    if form == "list":
        m = LIST_LEAF.search(text)
        if not m:
            raise ValueError("no pending list-form leaf")
        indent = m.group("indent")
        return Leaf("list", m.group("id"), m.group(0), indent + "  ")
    m = HEADING_LEAF.search(text)
    if not m:
        raise ValueError("no pending heading-form leaf")
    return Leaf("heading", m.group("id"), m.group(0), "")


def frontier_heading(text: str) -> int:
    """Where the frontier HEADING starts. ⛔ Anchored to the line: the phrase
    also appears in prose, and `str.index` took `SIGNOFF-REPAIR`'s first
    mention of it, inside a leaf that records this same mistake."""
    m = re.search(r"^## Current Frontier$", text, re.M)
    if not m:
        raise ValueError("no frontier heading")
    return m.start()


# ── the defects, one per gate: (tree text, leaf) → (tree text, extra files) ──

def second_status(text: str, leaf: Leaf) -> tuple[str, dict]:
    bullet = "- " if leaf.form == "heading" else ""
    return leaf.insert_after_status(text, bullet + "Status: `done` — a second status line"), {}


def closed_without_checklist(text: str, leaf: Leaf) -> tuple[str, dict]:
    closed = leaf.status_line.replace("Status: `pending`", "Status: `done`")
    return text.replace(leaf.status_line, closed, 1), {PROBE_CODE: "// census_leaf_forms probe\n"}


def ticked_lockstep(text: str, leaf: Leaf) -> tuple[str, dict]:
    return leaf.insert_after_status(text, "- [x] **LOCKSTEP** — `CHANGELOG.md` updated."), {}


def wrapped_lockstep(text: str, leaf: Leaf) -> tuple[str, dict]:
    """The box as a wrapped bullet: the ledger named on its continuation line,
    which is how a list-form tree writes a long box."""
    cont = "  " if leaf.form == "heading" else "  "
    wrapped = "- [x] **LOCKSTEP** — the book and the live ledgers,\n" + leaf.field + cont + "`CHANGELOG.md` among them."
    return leaf.insert_after_status(text, wrapped), {}


def row_disagrees(text: str, leaf: Leaf) -> tuple[str, dict]:
    m = ROW_ONE.search(text)
    if not m:
        raise ValueError("no frontier row 1")
    row = m.group(0)
    other = "active" if m.group("status") != "active" else "pending"
    return text.replace(row, row.replace(f"`{m.group('status')}`", f"`{other}`"), 1), {}


def duplicated_id(text: str, leaf: Leaf) -> tuple[str, dict]:
    if leaf.form == "list":
        extra = f"\n  - ID: `{leaf.id}`\n    Status: `pending`\n    Goal: a second leaf with the same id.\n"
    else:
        extra = f"\n### {leaf.id} — a second leaf with the same id\n\n- Status: `pending`\n"
    anchor = frontier_heading(text)
    return text[:anchor] + extra + "\n" + text[anchor:], {}


def probe_leaf(text: str, leaf: Leaf, body: list[str]) -> str:
    """`text` with a FRESH leaf holding only `body`, just before the frontier:
    its own section, so nothing a real leaf says around it can discharge or
    trigger what it is testing. Its id is the tree's and cannot collide."""
    tree = leaf.id.split(".")[0]
    if leaf.form == "list":
        block = [f"  - ID: `{tree}.9999`", "    Status: `pending`"] + ["    " + line for line in body]
    else:
        block = [f"### {tree}.9999 — a probe leaf", "", "- Status: `pending`"] + body
    anchor = frontier_heading(text)
    return text[:anchor] + "\n".join(block) + "\n\n" + text[anchor:]


def unowned_waiver(text: str, leaf: Leaf) -> tuple[str, dict]:
    """A waiver seven lines from any id: the gate looks for an owner within six."""
    filler = ["A line of the probe's own prose."] * 7
    return probe_leaf(text, leaf, filler + ["Waiver note: the diagnosis-toolbox signatures do not apply here."]
                      + filler), {}


def unbacked_claim(text: str, leaf: Leaf) -> tuple[str, dict]:
    return probe_leaf(text, leaf, ["nothing checks the census-probe marker."]), {}


@dataclass
class Gate:
    name: str
    command: list[str]
    defect: Callable[[str, Leaf], tuple[str, dict]]
    reads: str  # what the gate is asked to catch, in words


GATES = [
    Gate("TASK-STATUS", ["bash", "scripts/check_task_status.sh"], second_status,
         "a leaf with two status lines"),
    Gate("TASK-ACCEPTANCE", ["bash", "scripts/check_task_acceptance.sh"], closed_without_checklist,
         "a leaf closed with code staged and no checklist"),
    Gate("LOCKSTEP-CLAIM", ["bash", "scripts/check_lockstep_claim.sh"], ticked_lockstep,
         "a ticked LOCKSTEP box naming an unstaged ledger, on one line"),
    Gate("LOCKSTEP-CLAIM", ["bash", "scripts/check_lockstep_claim.sh"], wrapped_lockstep,
         "the same box wrapped, the ledger on its continuation line"),
    Gate("FRONTIER-STATUS", ["python3", "-B", "scripts/check_frontier_status.py"], row_disagrees,
         "frontier row 1's status disagreeing with its leaf"),
    Gate("LEAF-ID-UNIQUE", ["bash", "scripts/check_leaf_id_unique.sh"], duplicated_id,
         "two leaves sharing one id"),
    Gate("WAIVER-ROUTING", ["bash", "scripts/check_waiver_routing.sh"], unowned_waiver,
         "a waiver naming no owning leaf"),
    Gate("GAP-CLAIM-CENSUS", ["bash", "scripts/check_gap_claims.sh"], unbacked_claim,
         "a 'nothing checks X' claim with no census in its own leaf"),
]


def git(worktree: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=worktree, check=True,
                          capture_output=True, text=True).stdout


def run_gate(worktree: Path, gate: Gate) -> tuple[int, str]:
    done = subprocess.run(gate.command, cwd=worktree, capture_output=True, text=True, timeout=600)
    said = (done.stderr + done.stdout).strip().splitlines()
    first = next((line.strip() for line in said if line.strip()), "")
    return done.returncode, first[:140]


def verdict(rc: int, first: str) -> str:
    if "NOT CHECKED" in first:
        return "NOT CHECKED"
    return f"fires (rc={rc})" if rc else "silent"


def census() -> int:
    scratch = ROOT / "target" / "census_leaf_forms"
    scratch.mkdir(parents=True, exist_ok=True)
    worktree = scratch / f"worktree-{uuid.uuid4().hex[:8]}"
    subprocess.run(["git", "worktree", "add", "-q", "--detach", str(worktree), "HEAD"],
                   cwd=ROOT, check=True)
    # The GATES are measured as they stand in the working tree, committed or not,
    # so a repair can be shown turning its row before it is committed; the TREES
    # are HEAD's. The overlay is committed to the scratch worktree's HEAD, so a
    # reset between gates keeps it.
    overlay = subprocess.run(["git", "ls-files", "-m", "-o", "--exclude-standard", "scripts"],
                             cwd=ROOT, check=True, capture_output=True, text=True).stdout.split()
    for rel in overlay:
        source = ROOT / rel
        if source.is_file():
            (worktree / rel).parent.mkdir(parents=True, exist_ok=True)
            (worktree / rel).write_bytes(source.read_bytes())
            (worktree / rel).chmod(source.stat().st_mode)
    if overlay:
        git(worktree, "add", "-A")
        git(worktree, "-c", "user.name=census", "-c", "user.email=census@localhost",
            "commit", "-q", "--no-verify", "-m", "census: the working tree's gates")
    rows = []
    try:
        for gate in GATES:
            git(worktree, "reset", "-q", "--hard", "HEAD")
            rc, first = run_gate(worktree, gate)
            cells = [f"clean: {verdict(rc, first)}"]
            for form, tree in (("heading", HEADING_TREE), ("list", LIST_TREE)):
                git(worktree, "reset", "-q", "--hard", "HEAD")
                path = worktree / tree
                text = path.read_text(encoding="utf-8")
                leaf = pending_leaf(text, form)
                text, extra = gate.defect(text, leaf)
                path.write_text(text, encoding="utf-8")
                for rel, addition in extra.items():
                    with (worktree / rel).open("a", encoding="utf-8") as stream:
                        stream.write(addition)
                git(worktree, "add", "-A")
                rc, first = run_gate(worktree, gate)
                cells.append(f"{form} ({leaf.id}): {verdict(rc, first)}")
            rows.append((gate, cells))
    finally:
        subprocess.run(["git", "worktree", "remove", "--force", str(worktree)], cwd=ROOT, check=False)
    head = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True,
                          text=True).stdout.strip()
    print(f"leaf-reading gates against both leaf forms, trees at {head}; gates as in the working tree"
          + (f" ({len(overlay)} uncommitted: {', '.join(overlay)})" if overlay else ""))
    blind = 0
    for gate, cells in rows:
        print(f"  {gate.name:18} — {gate.reads}")
        for cell in cells:
            print(f"      {cell}")
        clean, heading, listed = (cell.split(": ", 1)[1] for cell in cells)
        if clean == "silent" and heading.startswith("fires") and not listed.startswith("fires"):
            blind += 1
    print(f"blind to the list form while seeing the heading form: {blind} of {len(rows)}")
    return 0


def self_test() -> int:
    heading = (
        "### T.1 — done\n\n- Status: `done`\n\n"
        "### T.2 — open\n\n- Status: `pending` — opened today.\n- Goal: g.\n\n"
        "## Current Frontier\n\n| Order | Leaf | Status | Why |\n| --- | --- | --- | --- |\n"
        "| 1 | `T.2` | `pending` | next |\n"
    )
    listed = (
        "## Task Tree\n\n- ID: `P.1`\n  Status: `done`\n\n"
        "  - ID: `P.1.2`\n    Status: `pending`\n    Goal: g.\n\n"
        "## Current Frontier\n\n| Order | Leaf | Status | Why |\n| --- | --- | --- | --- |\n"
        "| 1 | `P.1.2` | `pending` | next |\n"
    )
    h = pending_leaf(heading, "heading")
    l = pending_leaf(listed, "list")
    assert (h.id, l.id) == ("T.2", "P.1.2"), (h, l)
    assert second_status(heading, h)[0].count("- Status:") == 3
    assert "    Status: `done` — a second status line" in second_status(listed, l)[0]
    closed, extra = closed_without_checklist(listed, l)
    assert "    Status: `done`" in closed and PROBE_CODE in extra
    assert "\n    - [x] **LOCKSTEP**" in ticked_lockstep(listed, l)[0]
    assert "\n- [x] **LOCKSTEP**" in ticked_lockstep(heading, h)[0]
    assert "| 1 | `P.1.2` | `active` |" in row_disagrees(listed, l)[0]
    assert duplicated_id(listed, l)[0].count("- ID: `P.1.2`") == 2
    assert duplicated_id(heading, h)[0].count("### T.2 — ") == 2
    assert "    Waiver note:" in unowned_waiver(listed, l)[0]
    waived = unowned_waiver(listed, l)[0].splitlines()
    at = next(i for i, line in enumerate(waived) if "Waiver note" in line)
    assert all("`P." not in line and "| 1 |" not in line for line in waived[at - 6: at + 7]), \
        "no id within the window"
    probed = unbacked_claim(heading, h)[0]
    assert "### T.9999 — a probe leaf\n\n- Status: `pending`\nnothing checks" in probed, probed
    assert "  - ID: `P.9999`\n    Status: `pending`\n    nothing checks" in unbacked_claim(listed, l)[0]
    quoted = "A leaf writes `## Current Frontier` in prose.\n\n" + heading
    probed = unbacked_claim(quoted, pending_leaf(quoted, "heading"))[0]
    assert probed.index("### T.9999") > probed.index("### T.2"), "the heading, not the prose mention"
    wrapped = wrapped_lockstep(listed, l)[0]
    assert "**LOCKSTEP** — the book and the live ledgers,\n      `CHANGELOG.md` among them." in wrapped, wrapped
    for bad, form in ((listed, "heading"), (heading, "list")):
        try:
            pending_leaf(bad, form)
        except ValueError:
            continue
        raise AssertionError(f"a {form} leaf was found in the other form's text")
    print("census_leaf_forms: self-test OK (a pending leaf of each form found and the other form's "
          "text refused; every injection lands inside its leaf, in that form's field shape)")
    return 0


if __name__ == "__main__":
    sys.exit(self_test() if "--self-test" in sys.argv[1:] else census())
