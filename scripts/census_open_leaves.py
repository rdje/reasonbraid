#!/usr/bin/env python3
"""scripts/census_open_leaves.py — the open-leaf count the corrective exit bar is
(`SIGNOFF-REPAIR.12.2`).

`docs/decisions/2026-09-25_the-corrective-tree-ends-at-a-bug-bar.md` ends the
corrective tree when every leaf in a blocking class is closed. That makes the
exit a COUNT, and nothing derived it: a count reading only `- Status:` lines
reported 50 open leaves where 65 were open, because a leaf may record its state
in any of three forms and `TASK-STATUS` requires none of them.

    python3 -B scripts/census_open_leaves.py              # the census
    python3 -B scripts/census_open_leaves.py --check      # the gate
    python3 -B scripts/census_open_leaves.py --json
    python3 -B scripts/census_open_leaves.py --self-test

A leaf is a heading `## … ###### <TREE>.<n>… — <title>`; its section runs to the
next heading of any level OUTSIDE a fenced code block. ⚠️ A shell comment inside
a fence (`# over the last 200 commits …`) is not a heading: the first version of
this census ended three leaves' sections at one, lost the `done` Status line
written after the fence, and reported all three open. Its state is read from the FIRST of:

    - Status: `<state>` …          the state named
    - Opened and closed …           closed, inline
    - Opened: `<state>` …           the state named

and `done` is the only closed state. Its class comes from its `- ⚖️ Bar` line:
**blocking** with its class numbers, **deferred** (with or without "with a
trigger"), or **structural**.

⭐ THE OTHER TREES ARE LISTED TOO (`SIGNOFF-REPAIR.11.70.8`). `LIVE_STATUS.md`
sends a reader here for the project's OPEN WORK, and this read the corrective
tree alone, where the engine's work lives in the `PHASE-*` trees. Those carry no
bug bar, so after the corrective tree's classes the report lists every other
tree's open leaves, read through `scripts/leaf_reader.py` in either leaf form.
The gate is unchanged: the bar, and so `--check`, is the corrective tree's.

⛔ The gate refuses two things, and only two: an OPEN leaf with no bar line (the
exit bar cannot count what nobody classified), and a leaf whose state cannot be
read (it would be counted as whatever a reader guessed). It does not judge
whether a class is right; that is the bar's decision, made in the leaf.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_TREE = ROOT / "docs" / "tasks" / "SIGNOFF-REPAIR.md"
sys.path.insert(0, str(Path(__file__).resolve().parent))
import leaf_reader  # noqa: E402  (one reading of a leaf, both forms)

HEADING = re.compile(r"^(#{2,6}) ([A-Z][A-Z0-9-]*(?:\.\d+)+) — ")
ANY_HEADING = re.compile(r"^#{1,6} ")
STATUS = re.compile(r"^- Status: `([^`]+)`")
OPENED = re.compile(r"^- Opened: `([^`]+)`")
OPENED_AND_CLOSED = re.compile(r"^- Opened and closed\b")
BAR = re.compile(r"^- ⚖️ Bar\b")
BLOCKING = re.compile(r"\*\*blocking\*\*,?\s*class(?:es)?\s+([0-9](?:\s*(?:,|and|/)\s*[0-9])*)")
CLOSED_STATES = {"done"}


def leaves(text: str) -> list[dict]:
    """Every leaf with its line, state, openness and bar."""
    found: list[dict] = []
    current: dict | None = None
    fenced = False
    for number, line in enumerate(text.split("\n"), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        if fenced or line.lstrip().startswith("```"):
            if current is not None:
                current["body"].append(line)
            continue
        match = HEADING.match(line)
        if match:
            current = {"id": match.group(2), "line": number, "body": []}
            found.append(current)
            continue
        if ANY_HEADING.match(line):
            current = None
            continue
        if current is not None:
            current["body"].append(line)
    for leaf in found:
        state, form = None, None
        for line in leaf["body"]:
            if (m := STATUS.match(line)):
                state, form = m.group(1), "status"
                break
        if state is None:
            for line in leaf["body"]:
                if OPENED_AND_CLOSED.match(line):
                    state, form = "done", "opened-and-closed"
                    break
                if (m := OPENED.match(line)):
                    state, form = m.group(1), "opened"
                    break
        leaf["state"], leaf["form"] = state, form
        leaf["open"] = state is not None and state not in CLOSED_STATES
        bar = next((line for line in leaf["body"] if BAR.match(line)), None)
        leaf["bar"] = classify(bar)
        del leaf["body"]
    return found


def classify(bar: str | None) -> dict | None:
    if bar is None:
        return None
    if (m := BLOCKING.search(bar)):
        return {"kind": "blocking", "classes": sorted({int(c) for c in re.findall(r"[0-9]", m.group(1))})}
    if "**deferred" in bar:
        return {"kind": "deferred"}
    if "**structural**" in bar:
        return {"kind": "structural"}
    return {"kind": "unrecognised"}


def census(text: str) -> dict:
    all_leaves = leaves(text)
    open_leaves = [leaf for leaf in all_leaves if leaf["open"]]
    unreadable = [leaf for leaf in all_leaves if leaf["state"] is None]
    unbarred = [leaf for leaf in open_leaves if leaf["bar"] is None]
    by_kind: dict[str, list[dict]] = {}
    for leaf in open_leaves:
        kind = leaf["bar"]["kind"] if leaf["bar"] else "no bar"
        by_kind.setdefault(kind, []).append(leaf)
    by_class: dict[int, list[str]] = {}
    for leaf in by_kind.get("blocking", []):
        by_class.setdefault(min(leaf["bar"]["classes"]), []).append(leaf["id"])
    # SIGNOFF-REPAIR.11.58: a structural node "closes when its children do", and
    # four sat open for days with nothing open under them, because nothing said
    # so. Reported, not refused: closing one is a verification of its own
    # acceptance, which the commit closing its last child may not be the place for.
    open_ids = [leaf["id"] for leaf in open_leaves]
    idle_structural = [
        leaf["id"] for leaf in by_kind.get("structural", [])
        if not any(other.startswith(leaf["id"] + ".") for other in open_ids)
    ]
    return {
        "leaves": len(all_leaves),
        "open": len(open_leaves),
        "status_only_open": sum(1 for leaf in open_leaves if leaf["form"] == "status"),
        "by_kind": {kind: [leaf["id"] for leaf in items] for kind, items in sorted(by_kind.items())},
        "blocking_by_lowest_class": {str(k): v for k, v in sorted(by_class.items())},
        "unbarred_open": [f"{leaf['id']} (line {leaf['line']}, {leaf['state']})" for leaf in unbarred],
        "unreadable": [f"{leaf['id']} (line {leaf['line']})" for leaf in unreadable],
        "structural_with_nothing_open": idle_structural,
    }


def open_elsewhere(texts: dict[str, str]) -> dict[str, list[str]]:
    """Every OTHER tree's open leaves, by tree: a leaf whose own state is not
    `done`, in either leaf form, each with its LITERAL state. ⚠️ Those trees'
    vocabulary is wider than `done` (`complete`, `in_progress` occur), and which
    words are closed is a decision this census does not make silently: the
    state is printed, and `SIGNOFF-REPAIR.11.71` owns the reconciliation."""
    found: dict[str, list[str]] = {}
    for name, text in sorted(texts.items()):
        open_ids = [f"{leaf.id} ({leaf.status or 'state unread'})"
                    for leaf in leaf_reader.leaves(text) if leaf.status not in CLOSED_STATES]
        if open_ids:
            found[name] = open_ids
    return found


def other_trees() -> dict[str, str]:
    """The tracked trees other than the corrective one, by name."""
    return {path.stem: path.read_text(encoding="utf-8")
            for path in sorted((ROOT / "docs" / "tasks").glob("*.md"))
            if path.name not in {DEFAULT_TREE.name, "TEMPLATE.md"}}


def breaches(result: dict) -> list[tuple[str, str]]:
    """What the gate refuses, as (why, leaf) pairs; the self-test holds it too."""
    failures = [("an open leaf with no bar line", item) for item in result["unbarred_open"]]
    failures += [("a leaf whose state cannot be read", item) for item in result["unreadable"]]
    return failures


def report(result: dict) -> None:
    print(f"open leaves: {result['open']} of {result['leaves']} "
          f"({result['status_only_open']} of them visible to a Status-only count)")
    for kind, ids in result["by_kind"].items():
        print(f"  {kind}: {len(ids)}")
    for klass, ids in result["blocking_by_lowest_class"].items():
        print(f"  blocking, class {klass}: {len(ids)} — {', '.join(ids)}")
    idle = result["structural_with_nothing_open"]
    if idle:
        print(f"  structural with nothing open under it: {len(idle)} — {', '.join(idle)} "
              "(verify its own acceptance and close it, or re-bar it)")
    elsewhere = result.get("other_trees", {})
    print(f"open leaves in the other trees (they carry no bug bar): "
          f"{sum(len(ids) for ids in elsewhere.values())}")
    for name, ids in elsewhere.items():
        print(f"  {name}: {len(ids)} — {', '.join(ids)}")


def self_test() -> int:
    tree = "\n".join([
        "## T.1 — a status leaf", "- Status: `pending`", "- ⚖️ Bar (`X`): **blocking**, class 2 and 3, why.",
        "### T.1.1 — an opened leaf", "- Opened: `pending` by T.1.", "- ⚖️ Bar (`X`): **deferred**, trigger: t.",
        "### T.1.2 — opened and closed", "- Opened and closed by T.1; REPAIR-1.",
        "### T.1.3 — opened done", "- Opened: `done`; REPAIR-2.",
        "### T.1.4 — Status wins over Opened", "- Opened: `pending`.", "- Status: `done` — REPAIR-3.",
        "### T.1.5 — open and unclassified", "- Status: `active`.",
        "### T.1.6 — no state at all", "- Owns: something.",
        "### T.1.7 — structural", "- Status: `active`.", "- ⚖️ Bar (`X`): **structural**: closes with its children.",
        "#### Commit acceptance — not a leaf", "- Status: `pending` is not T.1.7's second line",
        "### T.1.8 — class four", "- Status: `blocked`.", "- ⚖️ Bar (`X`): **blocking**, class 4, a gate.",
        "### T.1.9 — a fence holds a shell comment", "- Opened: `pending` by T.1.", "```bash",
        "# over the last 200 commits, a comment and not a heading", "```", "- Status: `done`.",
        "### T.1.10 — structural with an open child", "- Status: `active`.", "- ⚖️ Bar (`X`): **structural**: closes with its children.",
        "#### T.1.10.1 — the open child", "- Status: `pending`.", "- ⚖️ Bar (`X`): **deferred**, trigger: t.",
        "### T.1.11 — structural whose child is done", "- Status: `active`.", "- ⚖️ Bar (`X`): **structural**: closes with its children.",
        "#### T.1.11.1 — the done child", "- Status: `done`.",
    ])
    result = census(tree)
    assert result["leaves"] == 14, result
    assert result["open"] == 8, result  # T.1, T.1.1, T.1.5, T.1.7, T.1.8, T.1.10, T.1.10.1, T.1.11
    assert result["status_only_open"] == 7, result  # T.1.1 is visible only through Opened
    assert result["by_kind"] == {"blocking": ["T.1", "T.1.8"], "deferred": ["T.1.1", "T.1.10.1"],
                                 "no bar": ["T.1.5"],
                                 "structural": ["T.1.7", "T.1.10", "T.1.11"]}, result["by_kind"]
    assert result["structural_with_nothing_open"] == ["T.1.7", "T.1.11"], result
    assert result["blocking_by_lowest_class"] == {"2": ["T.1"], "4": ["T.1.8"]}, result
    assert result["unbarred_open"] == ["T.1.5 (line 14, active)"], result
    assert result["unreadable"] == ["T.1.6 (line 16)"], result
    assert breaches(result) == [("an open leaf with no bar line", "T.1.5 (line 14, active)"),
                                ("a leaf whose state cannot be read", "T.1.6 (line 16)")], breaches(result)
    assert classify("- ⚖️ Bar: **blocking**, class 4 and 3, a lying test.") == {"kind": "blocking", "classes": [3, 4]}
    listed = "\n".join(["## Task Tree", "", "- ID: `P`", "  Status: `active`", "",
                        "  - ID: `P.1`", "    Status: `done`", "", "  - ID: `P.2`", "    Status: `pending`"])
    assert open_elsewhere({"P": listed, "Q": "- ID: `Q.1`\n  Status: `done`\n"}) == {"P": ["P (active)", "P.2 (pending)"]}, \
        "the other trees' open leaves, in the list form; a tree with none is left out"
    assert classify("- ⚖️ Bar: **deferred with a trigger**, below the bar.") == {"kind": "deferred"}
    print("census_open_leaves: self-test OK (14 leaves, 3 state forms, a non-leaf heading, a fenced comment, 4 bar kinds, "
          "a structural node with nothing open under it reported and one with an open child not; and the other "
          "trees' open leaves read in the list form)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    tree = DEFAULT_TREE
    if "--tree" in argv:
        tree = Path(argv[argv.index("--tree") + 1])
    result = census(tree.read_text(encoding="utf-8"))
    if tree == DEFAULT_TREE:
        result["other_trees"] = open_elsewhere(other_trees())
    if "--json" in argv:
        print(json.dumps(result, indent=2))
        return 0
    if "--check" in argv:
        failures = breaches(result)
        for why, item in failures:
            print(f"OPEN-LEAF-CENSUS: {why} — {item}", file=sys.stderr)
        if failures:
            print(f"OPEN-LEAF-CENSUS: {len(failures)} breach(es). Give each open leaf its ⚖️ Bar "
                  "line and each leaf a readable state (docs/decisions/2026-09-25_the-corrective-"
                  "tree-ends-at-a-bug-bar.md).", file=sys.stderr)
            return 1
        print(f"OPEN-LEAF-CENSUS: OK — {result['open']} open of {result['leaves']}, every open leaf classified")
        return 0
    report(result)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
