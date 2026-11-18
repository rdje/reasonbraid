#!/usr/bin/env python3
"""Reject generated outputs in the complete index, including forced additions."""

from pathlib import Path, PurePosixPath
import subprocess
import sys


VIEWS = frozenset({
    "KNOWLEDGE_MAP.md", "docs/book/src/contents.md",
    "docs/book/src/book-index.md", "docs/book/src/recent-changes.md",
})
OUTPUT_ROOTS = ("target/", ".project-data/", "generated/", "docs/book/book/")
OUTPUT_PARTS = frozenset({"__pycache__", "node_modules", ".pytest_cache", ".mypy_cache"})
OUTPUT_SUFFIXES = (".pyc", ".pyo", ".log", ".pack", ".idx", ".rmeta", ".rlib")


def git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args])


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
        if (name in VIEWS or name.startswith(OUTPUT_ROOTS)
                or OUTPUT_PARTS.intersection(PurePosixPath(name).parts)
                or name.endswith(OUTPUT_SUFFIXES)):
            rejected.add(name)
        if mode == "100644" or mode == "100755":
            if name.endswith(".md"):
                prefix = git(root, "cat-file", "blob", oid)[:512].lower()
                if (b"<!-- derived by scripts/build_" in prefix
                        or b"<!-- derived \xe2\x80\x94 do not edit" in prefix):
                    rejected.add(name)
    return sorted(rejected)


def main() -> int:
    try:
        root = Path(subprocess.check_output(
            ["git", "rev-parse", "--show-toplevel"], text=True).strip())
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
