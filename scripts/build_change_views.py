#!/usr/bin/env python3
"""Derive recent book changes from change records in their owning task leaves.

No second evidence ledger: the ordinary acceptance bullets are rendered with the
record. Older records stay addressable in their task tree and Git. --complete
also refuses pending prose, for the full pre-push checkpoint.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from datetime import date
from pathlib import Path
import re
import subprocess
import sys

from leaf_reader import attached, bullets, leaves

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = Path("docs/book/src/recent-changes.md")
RECENT = 20
MAX_PENDING = 5  # A workflow batch limit, not a measured quality threshold.
MARKER = re.compile(r"^- Change record: (\d{4}-\d{2}-\d{2}) \| ([A-Z][A-Z0-9-]+) \| (.+)$")
FIELD = re.compile(r"^- (Behavior|Limits|Documentation): (.+)$")
CHECKBOX = re.compile(r"^- \[[xX]\] ")
OWNER = re.compile(r"pending ([A-Z][A-Z0-9-]*(?:\.\d+)+)$")


@dataclass(frozen=True)
class Record:
    day: str
    unit: str
    title: str
    leaf: str
    source: str
    fields: dict[str, str]
    checks: tuple[str, ...]


def collect(trees: dict[str, str]) -> list[Record]:
    """Use the shared reader for both heading/list leaves and attached sections."""
    states: dict[str, str | None] = {}
    records = []
    for path, text in sorted(trees.items()):
        own = leaves(text)
        parts = own + attached(text)
        for leaf in own:
            if leaf.id in states:
                raise ValueError(f"duplicate leaf {leaf.id}")
            states[leaf.id] = leaf.status
            lines = [b for p in parts if p.id == leaf.id for _, _, b in bullets(text, p)]
            markers = [line for line in lines if line.startswith("- Change record:")]
            if not markers or leaf.status != "done":
                continue
            if len(markers) != 1 or not (marker := MARKER.fullmatch(markers[0])):
                raise ValueError(f"{leaf.id}: expected one dated change record")
            day, unit, title = marker.groups()
            date.fromisoformat(day)
            fields: dict[str, str] = {}
            for line in lines:
                if found := FIELD.fullmatch(line):
                    key, value = found.groups()
                    if key in fields:
                        raise ValueError(f"{leaf.id}: duplicate {key}")
                    fields[key] = value
            if set(fields) != {"Behavior", "Limits", "Documentation"}:
                raise ValueError(f"{leaf.id}: Behavior, Limits and Documentation required")
            checks = tuple(line for line in lines if CHECKBOX.match(line))
            if not checks:
                raise ValueError(f"{leaf.id}: no completed acceptance evidence")
            records.append(Record(day, unit, title, leaf.id, path, fields, checks))
    units: set[str] = set()
    pending = 0
    for record in records:
        if record.unit in units:
            raise ValueError(f"duplicate change unit {record.unit}")
        units.add(record.unit)
        value = record.fields["Documentation"]
        if value == "current":
            continue
        owner = OWNER.fullmatch(value)
        if not owner or states.get(owner.group(1)) not in {"pending", "active", "in_progress"}:
            raise ValueError(f"{record.leaf}: pending prose needs a live documentation leaf")
        pending += 1
    if pending > MAX_PENDING:
        raise ValueError(f"finish the documentation batch: {pending} pending records (limit {MAX_PENDING})")
    return sorted(records, key=lambda r: (r.day, r.unit), reverse=True)


def render(records: list[Record]) -> str:
    lines = [
        "# Recent changes and documentation", "", "## In short", "",
        "Recent implementation changes, their actual checks and their remaining",
        "limits appear here directly from the work records. Extended explanation",
        "may follow in a named documentation task; existing behavior descriptions",
        "must already be accurate. Product qualification is reported separately in",
        "[Roadmap and progress](roadmap.md) and the",
        "[qualification review](qualification-review.md).", "",
        "<!-- derived by scripts/build_change_views.py; edit the owning task leaf -->", "",
        "Twenty recent dated records and every pending documentation record are",
        "shown. Earlier records remain in their named task trees and Git history.", "",
    ]
    shown = set()
    for record in records[:RECENT] + [r for r in records if r.fields["Documentation"] != "current"]:
        if record.unit in shown:
            continue
        shown.add(record.unit)
        lines.extend([
            f"## {record.day} — {record.title}", "",
            f"`{record.unit}` · `{record.leaf}` · source: `{record.source}`", "",
            record.fields["Behavior"], "",
            f"**Limits:** {record.fields['Limits']}", "",
            f"**Documentation:** {record.fields['Documentation']}", "",
            *record.checks, "",
        ])
    return "\n".join(lines).rstrip() + "\n"


def check_staged(root: Path, records: list[Record], expected: str) -> None:
    """Newly closed deepest leaves need their own staged record and book view.

    Historical closed leaves are never backfilled. Compare statuses through the
    same leaf reader used by acceptance, and use index blobs, not working text.
    """
    def git(*args: str) -> str:
        return subprocess.run(["git", *args], cwd=root, capture_output=True,
                              text=True, check=True).stdout

    changed = git("diff", "--cached", "--name-only", "--no-renames", "--diff-filter=d").splitlines()
    trees = [p for p in changed if re.fullmatch(r"docs/tasks/[^/]+\.md", p)
             and p != "docs/tasks/TEMPLATE.md"]
    if not trees:
        return
    old_paths = set(git("ls-tree", "-r", "--name-only", "HEAD", "--", "docs/tasks").splitlines())
    closed = []
    for path in trees:
        text = git("show", f":{path}")
        if (root / path).read_text() != text:
            raise ValueError(f"{path}: task record differs from staged version")
        old = {p.id: p.status for p in leaves(git("show", f"HEAD:{path}"))} if path in old_paths else {}
        closed.extend((path, p.id) for p in leaves(text)
                      if "." in p.id and p.status == "done" and old.get(p.id) != "done")
    if not closed:
        return
    deepest = max(leaf.count(".") for _, leaf in closed)
    recorded = {(r.source, r.leaf) for r in records}
    for path, leaf in closed:
        if leaf.count(".") == deepest and (path, leaf) not in recorded:
            raise ValueError(f"{leaf}: newly closed leaf needs its own change record")
    if git("show", f":{OUTPUT}") != expected:
        raise ValueError(f"{OUTPUT}: stage the generated change view with its record")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--complete", action="store_true")
    parser.add_argument("--staged", action="store_true")
    args = parser.parse_args(argv)
    try:
        trees = {str(p.relative_to(ROOT)): p.read_text() for p in
                 sorted((ROOT / "docs/tasks").glob("*.md")) if p.name != "TEMPLATE.md"}
        records = collect(trees)
        if args.complete and any(r.fields["Documentation"] != "current" for r in records):
            raise ValueError("finish pending documentation before qualification or push")
        expected = render(records)
        if args.staged:
            check_staged(ROOT, records, expected)
        output = ROOT / OUTPUT
        if args.check or args.complete or args.staged:
            if not output.is_file() or output.read_text() != expected:
                raise ValueError(f"{OUTPUT}: stale; run scripts/build_change_views.py")
        else:
            output.write_text(expected)
        print(f"CHANGE-VIEWS: OK ({len(records)} records; {'checked' if args.check or args.complete or args.staged else 'written'})")
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"CHANGE-VIEWS: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
