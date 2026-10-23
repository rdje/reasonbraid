#!/usr/bin/env python3
"""PLAN-STATES-TARGETS — the frozen plan names no task-tree leaf
(`SIGNOFF-REPAIR.11.43`).

`ROADMAP.md` and `KICKOFF.md` state TARGETS: v0.4.1 is the frozen execution
baseline, and it admits factual errata only. Current progress lives in derived
places: `LIVE_STATUS.md`, the book's qualification review, and
`scripts/census_open_leaves.py`. A plan that names a task-tree leaf is restating
progress, and a restated status goes false as soon as the leaf moves.

That is measured, not supposed. On 2026-09-28 `ROADMAP.md` opened with a
hand-kept narrative of thirteen leaf references, which still said *"bounded HTTP
waits and restart qualification follow"* two days after both had landed and
their tree had closed. The book's own roadmap page had already refused to
restate the frontier for that reason, so the two documents disagreed on the rule
itself. The director's rule (2026-09-28): the book is users' only window, and
the roadmap, the code and the book move together.

    python3 -B scripts/check_plan_states_targets.py              # the gate
    python3 -B scripts/check_plan_states_targets.py --self-test

A leaf reference is a registered tree prefix with a numbered path (`SIGNOFF-REPAIR.3.3`,
`PARTICIPATION.4`, `PHASE-8.5.3`), a relative leaf path (`.11.4.3.1`) after
whitespace, a parenthesis or a backtick, or a one-level path in backticks
(`` `.3` ``, which the status table used for a whole lane). Section numbers (`§20.3`) and versions
(`0.4.1`, `v0.4.1`) do not match, because nothing but a leaf path begins with a
bare dot. The files are read from the INDEX, so the gate judges what the commit
carries rather than the working tree. Tree prefixes come from the staged
Active Task Trees registry in docs/TASK_TREE.md, through its shared row reader;
they are not a second list to maintain here. An absent or unusable registry
is refused. Tree-file links and root-only names remain legal stable pointers.

The same rule holds for `LIVE_STATUS.md`'s *Current status* table
(`SIGNOFF-REPAIR.11.44`). Since `.11.43` the roadmap sends readers there for the
present, and its *Corrective review* row was the roadmap's narrative kept in a
second place: a leaf-by-leaf account that still said *"bounded HTTP waits and
restart qualification follow"*, and its seven rows for Phases 0-6 named repairs as
current work in areas where no blocking leaf was open (2026-09-29: the census listed
blocking leaves under `.11` only). The table states standing facts
and points at the derived sources; the dated entries below it are the log, and
may name leaves. The section runs from its heading to the next `## ` heading, and
a table whose heading is missing is refused rather than read as empty.
The rule is syntactic: a historical leaf reference belongs in the dated log,
not in a standing snapshot. RB-SEED's original census remains cited by its
tree-file path (PEER-COLLAB.4.3.2.2.2.3.32); no historical-fact exemption can
silently admit a moving frontier with the same root.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLANS = ("ROADMAP.md", "KICKOFF.md")
STATUS_TABLES = (("LIVE_STATUS.md", "## Current status"),)
sys.path.insert(0, str(ROOT / "scripts"))
from check_tree_closure import index_rows  # noqa: E402 (canonical registry reader)

RELATIVE_LEAF = r"(^|[\s(`])\.[0-9]+(\.[0-9]+)+|`\.[0-9]+`"


def staged(path: str, *, required: bool = False) -> str:
    """The index's copy; the canonical registry must exist in the index."""
    shown = subprocess.run(
        ["git", "show", f":{path}"], cwd=ROOT, capture_output=True, text=True
    )
    if shown.returncode == 0:
        return shown.stdout
    if required:
        raise ValueError(f"{path}: not available in the staged index")
    return (ROOT / path).read_text(encoding="utf-8")


def leaf_pattern(roots: tuple[str, ...]) -> re.Pattern[str]:
    """Match registered full ids and the existing relative-leaf dialect."""
    prefixes = "|".join(re.escape(root) for root in roots)
    return re.compile(rf"(?<![\w-])(?:{prefixes})\.[0-9]|{RELATIVE_LEAF}")


def breaches(name: str, text: str, roots: tuple[str, ...]) -> list[str]:
    leaf = leaf_pattern(roots)
    return [
        f"{name}:{number}: {line.strip()[:120]}"
        for number, line in enumerate(text.split("\n"), 1)
        if leaf.search(line)
    ]


def section(name: str, text: str, heading: str) -> tuple[int, str] | None:
    """The lines from `heading` to the next `## ` heading, and the line number before them."""
    lines = text.split("\n")
    if heading not in lines:
        return None
    start = lines.index(heading) + 1
    end = next(
        (i for i in range(start, len(lines)) if lines[i].startswith("## ")), len(lines)
    )
    return start, "\n".join(lines[start:end])


def task_roots(index: str) -> tuple[str, ...]:
    found = section("docs/TASK_TREE.md", index, "## Active Task Trees")
    if found is None:
        raise ValueError("docs/TASK_TREE.md: no `## Active Task Trees` registry")
    rows = index_rows(found[1])
    roots = tuple(tree for tree, _, _ in rows)
    if not roots or len(set(roots)) != len(roots):
        raise ValueError("docs/TASK_TREE.md: empty or duplicate task-tree registry")
    if any(file != f"{tree}.md" for tree, file, _ in rows):
        raise ValueError("docs/TASK_TREE.md: a registered tree and its file disagree")
    return roots


def table_breaches(name: str, text: str, heading: str, roots: tuple[str, ...]) -> list[str]:
    found = section(name, text, heading)
    if found is None:
        return [f"{name}: no `{heading}` heading, so the table cannot be judged"]
    offset, body = found
    leaf = leaf_pattern(roots)
    return [
        f"{name}:{offset + number}: {line.strip()[:120]}"
        for number, line in enumerate(body.split("\n"), 1)
        if leaf.search(line)
    ]


def self_test() -> int:
    registry = "## Active Task Trees\n" + "\n".join(
        f"| [`{tree}`](tasks/{tree}.md) | `active` | next | repo-local |"
        for tree in ("SIGNOFF-REPAIR", "PARTICIPATION", "PHASE-8", "PEER-COLLAB", "NEW-TREE")
    )
    roots = task_roots(registry)
    refused = [
        "Tenant guard primitives are qualified under `SIGNOFF-REPAIR.3.3.4.2`;",
        "grant error classification is qualified under `.3.3.4.3.1` with 56 controls",
        "The scheduled pre-push checkpoint .11.4.3.1 now has a census",
        "resumes after `PHASE-8.5.3`",
        "owned by PARTICIPATION.4",
        "(.7.2.6) closed",
        "revocation, fencing, budget and recovery repairs are `.3`–`.4`.",
        "Current work resumes at PEER-COLLAB.4.3.2.2.2.3.30",
        "A newly registered root NEW-TREE.1 is covered too.",
    ]
    admitted = [
        "Roadmap v0.4.1 is the execution baseline.",
        "see §20.3 and §12.9",
        "Document version: 0.4.1",
        "docs/tasks/SIGNOFF-REPAIR.md owns the corrective programme",
        "the G6/G7 Internet gates",
        "a 1.5 s wait",
        "the `.gitignore` and a `0.5` ratio",
        "docs/tasks/PEER-COLLAB.md owns current work",
        "The PEER-COLLAB tree; NOT-PEER-COLLAB.1 is a different name",
    ]
    for line in refused:
        assert breaches("t", line, roots), f"not refused: {line!r}"
    for line in admitted:
        assert not breaches("t", line, roots), f"refused: {line!r}"
    status = "\n".join([
        "# LIVE_STATUS.md",
        "## Current status",
        "| Phase 8 | In Progress | store-and-forward remains (`PHASE-8` holds its leaf) |",
        "| Corrective review | In Progress | `.3.3.4.3.1` passes 56 controls |",
        "## 2026-09-29 — A dated entry (`SIGNOFF-REPAIR.11.57`)",
        "- the log may name `.11.57`",
    ])
    table = table_breaches("t", status, "## Current status", roots)
    assert table == ["t:4: | Corrective review | In Progress | `.3.3.4.3.1` passes 56 controls |"], table
    renamed = table_breaches("t", status.replace("## Current status", "## Status"), "## Current status", roots)
    assert len(renamed) == 1 and "no `## Current status` heading" in renamed[0], renamed
    print(
        f"check_plan_states_targets: self-test OK ({len(refused)} refused, {len(admitted)} admitted; "
        "the status table: a row refused at its own line, the dated log below it admitted, "
        "a renamed heading refused)"
    )
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    try:
        roots = task_roots(staged("docs/TASK_TREE.md", required=True))
    except (OSError, ValueError) as error:
        print(f"PLAN-STATES-TARGETS: {error}", file=sys.stderr)
        return 1
    found = [b for name in PLANS for b in breaches(name, staged(name), roots)]
    if found:
        for breach in found:
            print(f"PLAN-STATES-TARGETS: {breach}", file=sys.stderr)
        print(
            f"PLAN-STATES-TARGETS: {len(found)} task-leaf reference(s) in the frozen plan. It states "
            "targets; progress lives in LIVE_STATUS.md, the book's qualification review and "
            "scripts/census_open_leaves.py.",
            file=sys.stderr,
        )
        return 1
    tables = [
        b for name, heading in STATUS_TABLES for b in table_breaches(name, staged(name), heading, roots)
    ]
    if tables:
        for breach in tables:
            print(f"PLAN-STATES-TARGETS: {breach}", file=sys.stderr)
        print(
            f"PLAN-STATES-TARGETS: {len(tables)} task-leaf reference(s) in a status table. It states "
            "standing facts and points at scripts/census_open_leaves.py, the book's qualification "
            "review and the dated entries below it, which may name leaves.",
            file=sys.stderr,
        )
        return 1
    print(
        f"PLAN-STATES-TARGETS: OK — {', '.join(PLANS)} and the status table in "
        f"{', '.join(name for name, _ in STATUS_TABLES)} name no task-tree leaf"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
