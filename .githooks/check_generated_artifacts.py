#!/usr/bin/env python3
"""Reject generated outputs in the complete index and outgoing Git history."""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


VIEWS = frozenset({
    "KNOWLEDGE_MAP.md", "docs/book/src/contents.md",
    "docs/book/src/book-index.md", "docs/book/src/recent-changes.md",
})
OUTPUT_ROOTS = ("target/", ".project-data/", "generated/", "docs/book/book/")
OUTPUT_PARTS = frozenset({"__pycache__", "node_modules", ".pytest_cache", ".mypy_cache"})
OUTPUT_SUFFIXES = (".pyc", ".pyo", ".log", ".pack", ".idx", ".rmeta", ".rlib")
OBJECT_ID = re.compile(r"[0-9a-f]{40}(?:[0-9a-f]{24})?")
LEGACY_BASE = "521c9c304361e6f41244dfff5d8ac851a9cfba0b"
LEGACY_TIP = "9d54c9553db410a01204a5bff715e9ebea01153f"
LEGACY_SCOPE = (515, "0c2a4c7c8a1d5b151bf292fac265cab505dd33b4ba9babb1e8f2c336fb21cd9b")


def git(root: Path, *args: str, data: bytes | None = None) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args], input=data)


def generated_path(name: str) -> bool:
    return (name in VIEWS or name.startswith(OUTPUT_ROOTS)
            or bool(OUTPUT_PARTS.intersection(PurePosixPath(name).parts))
            or name.endswith(OUTPUT_SUFFIXES))


def generated_markdown(prefix: bytes) -> bool:
    prefix = prefix.lower()
    return (b"<!-- derived by scripts/build_" in prefix
            or b"<!-- derived \xe2\x80\x94 do not edit" in prefix)


def check(root: Path) -> list[str]:
    # Git's ignore evaluator reads working files. Refuse mismatched tracked
    # ignore inputs rather than trusting a different rule set from the commit.
    dirty = git(root, "diff", "--name-only", "-z", "--", ".gitignore", "**/.gitignore")
    if dirty:
        raise ValueError("stage ignore-rule edits before checking the index")
    ignored = set(git(root, "ls-files", "-z", "--cached", "--ignored",
                      "--exclude-standard").decode().split("\0")) - {""}
    rejected = set(ignored)
    for entry in git(root, "ls-files", "--stage", "-z").decode().split("\0"):
        if not entry:
            continue
        metadata, name = entry.split("\t", 1)
        mode, oid, stage = metadata.split()
        if stage != "0":
            raise ValueError("resolve index conflicts before checking artifacts")
        if generated_path(name):
            rejected.add(name)
        if mode in {"100644", "100755"} and name.endswith(".md"):
            if generated_markdown(git(root, "cat-file", "blob", oid)[:512]):
                rejected.add(name)
    return sorted(rejected)


def history_entries(root: Path, tip: str, bases: list[str]) -> set[tuple[str, str, str]]:
    commits = git(root, "rev-list", tip, "--not", *bases)
    if not commits:
        return set()
    raw = git(root, "diff-tree", "--stdin", "--root", "-r", "-m", "--raw", "--no-commit-id",
              "--no-abbrev", "--no-renames", "-z", data=commits)
    fields = raw.decode().split("\0")[:-1]
    if len(fields) % 2:
        raise ValueError("could not read outgoing Git paths")
    entries = set()
    for metadata, name in zip(fields[::2], fields[1::2]):
        _, mode, _, oid, _ = metadata.split()
        if mode in {"100644", "100755", "120000"}:
            entries.add((name, oid, mode))
    return entries


def project_ignored(root: Path, names: set[str]) -> set[str]:
    if not names:
        return set()
    result = subprocess.run(
        ["git", "-C", str(root), "check-ignore", "--no-index", "-v", "-z", "--stdin"],
        input=("\0".join(sorted(names)) + "\0").encode(), capture_output=True,
    )
    if result.returncode not in (0, 1):
        raise ValueError("could not evaluate project ignore rules for outgoing paths")
    fields = result.stdout.decode().split("\0")[:-1]
    if len(fields) % 4:
        raise ValueError("could not read outgoing ignore-rule matches")
    return {
        name for source, _, rule, name in zip(fields[::4], fields[1::4], fields[2::4], fields[3::4])
        if PurePosixPath(source).name == ".gitignore"
        and not PurePosixPath(source).is_absolute() and not rule.startswith("!")
    }


def derived_markdown_versions(root: Path, versions: set[str]) -> set[str]:
    if not versions:
        return set()
    marked = set()
    with subprocess.Popen(["git", "-C", str(root), "cat-file", "--batch"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        assert process.stdin is not None and process.stdout is not None
        for oid in sorted(versions):
            process.stdin.write((oid + "\n").encode("ascii"))
            process.stdin.flush()
            saved, kind, size = process.stdout.readline().decode().split()
            if saved != oid or kind != "blob":
                raise ValueError("could not read an outgoing Markdown blob")
            size = int(size)
            prefix = process.stdout.read(min(size, 512))
            remaining = size - len(prefix)
            while remaining:
                chunk = process.stdout.read(min(remaining, 65536))
                if not chunk:
                    raise ValueError("truncated outgoing Markdown blob")
                remaining -= len(chunk)
            if process.stdout.read(1) != b"\n":
                raise ValueError("truncated outgoing Markdown blob")
            if generated_markdown(prefix):
                marked.add(oid)
        process.stdin.close()
        if process.wait() != 0:
            raise ValueError("could not finish the outgoing Markdown inspection")
    return marked


def outgoing_artifacts(root: Path, tip: str, bases: list[str]) -> set[tuple[str, str]]:
    entries = history_entries(root, tip, bases)
    names = {name for name, _, _ in entries}
    generated = {name for name in names if generated_path(name)} | project_ignored(root, names)
    markdown = {(name, oid) for name, oid, mode in entries
                if mode != "120000" and name not in generated and name.endswith(".md")}
    marked = derived_markdown_versions(root, {oid for _, oid in markdown})
    return ({(name, oid) for name, oid, _ in entries if name in generated}
            | {(name, oid) for name, oid in markdown if oid in marked})


def check_outgoing(root: Path, remote: str, updates: str, allow_legacy: bool) -> tuple[list[str], bool]:
    rejected = set()
    used_legacy = False
    for line in updates.splitlines():
        _, local_oid, remote_ref, remote_oid = line.split()
        if not OBJECT_ID.fullmatch(local_oid) or not OBJECT_ID.fullmatch(remote_oid):
            raise ValueError("could not read outgoing ref identities")
        if not local_oid.strip("0"):
            continue
        if git(root, "diff", "--name-only", "-z", local_oid, "--", ".gitignore", ":(glob)**/.gitignore"):
            raise ValueError("outgoing revision and working tree use different ignore rules")

        if remote_oid.strip("0"):
            bases = [remote_oid]
        else:
            # A new ref can share history already observed on this remote.
            bases = git(root, "for-each-ref", "--format=%(objectname)",
                        f"refs/remotes/{remote}").decode().splitlines()
        if allow_legacy and (remote, remote_ref, remote_oid) == ("origin", "refs/heads/main", LEGACY_BASE):
            git(root, "merge-base", "--is-ancestor", LEGACY_TIP, local_oid)
            legacy = outgoing_artifacts(root, LEGACY_TIP, [LEGACY_BASE])
            encoded = json.dumps(sorted(legacy), ensure_ascii=True, separators=(",", ":")).encode("ascii")
            if (len(legacy), hashlib.sha256(encoded).hexdigest()) != LEGACY_SCOPE:
                raise ValueError("the outgoing legacy artifacts differ from the approved scope")
            bases = [LEGACY_TIP]
            used_legacy = True
        rejected.update(name for name, _ in outgoing_artifacts(root, local_oid, bases))
    return sorted(rejected), used_legacy


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--outgoing", metavar="REMOTE", help="read Git pre-push ref updates on stdin")
    args = parser.parse_args()
    try:
        root = Path(subprocess.check_output(
            ["git", "rev-parse", "--show-toplevel"], text=True).strip())
        if args.outgoing is not None:
            rejected, legacy = check_outgoing(root, args.outgoing, sys.stdin.read(),
                                             os.environ.get("REASONBRAID_LEGACY_ARTIFACT_PUSH") == "2026-12-04")
            if rejected:
                for name in rejected:
                    print(f"GENERATED-ARTIFACTS: outgoing generated path: {name!r}", file=sys.stderr)
                return 1
            if legacy:
                print("GENERATED-ARTIFACTS: approved legacy scope matches exactly")
            print("GENERATED-ARTIFACTS: OK — outgoing history checked")
            return 0
        rejected = check(root)
        if rejected:
            for name in rejected:
                print(f"GENERATED-ARTIFACTS: untrack output: {name}", file=sys.stderr)
            return 1
        print("GENERATED-ARTIFACTS: OK — complete index; forced additions included")
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"GENERATED-ARTIFACTS: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
