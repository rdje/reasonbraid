#!/usr/bin/env python3
"""Reserve a fresh repository-local demo directory on the repository volume.

Directory handles prevent a substituted final path from redirecting reservation.
The demo still runs on a trusted host; this is not hostile-filesystem confinement.
"""

from __future__ import annotations

import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]


def _has_entry(directory: int, name: str) -> bool:
    try:
        os.stat(name, dir_fd=directory, follow_symlinks=False)
    except FileNotFoundError:
        return False
    return True


def _check_directory(directory: int, device: int) -> None:
    if os.fstat(directory).st_dev != device:
        raise ValueError("demo storage leaves the repository volume")
    if (_has_entry(directory, ".git")
            or (_has_entry(directory, "HEAD") and _has_entry(directory, "objects"))):
        raise ValueError("demo storage crosses a Git metadata boundary")


def reserve_run(root: Path, run_id: str) -> str:
    """Create exactly one new run; an existing run is never reused or removed."""
    if type(run_id) is not str or re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", run_id) is None:
        raise ValueError("run id must be one ASCII name starting with a letter or digit; use letters, digits, '.', '_' or '-'")
    required = ("O_CLOEXEC", "O_DIRECTORY", "O_NOFOLLOW")
    if (not all(hasattr(os, name) for name in required)
            or not {os.open, os.mkdir, os.stat}.issubset(os.supports_dir_fd)):
        raise ValueError("native directory-handle reservation is unavailable")
    flags = os.O_RDONLY | os.O_CLOEXEC | os.O_DIRECTORY | os.O_NOFOLLOW
    with ExitStack() as handles:
        def keep(descriptor: int) -> int:
            handles.callback(os.close, descriptor)
            return descriptor

        directory = keep(os.open(root, flags))
        device = os.fstat(directory).st_dev
        for component in ("target", "demo"):
            try:
                child = os.open(component, flags, dir_fd=directory)
            except FileNotFoundError:
                try:
                    os.mkdir(component, mode=0o700, dir_fd=directory)
                except FileExistsError:
                    pass  # Another owner may create a shared parent; still validate it.
                child = os.open(component, flags, dir_fd=directory)
            directory = keep(child)
            _check_directory(directory, device)
        try:
            os.mkdir(run_id, mode=0o700, dir_fd=directory)
        except FileExistsError:
            raise ValueError("demo run already exists; choose a fresh --run-id") from None
        child = keep(os.open(run_id, flags, dir_fd=directory))
        _check_directory(child, device)
    return f"target/demo/{run_id}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run_id")
    args = parser.parse_args()
    try:
        relative = reserve_run(ROOT, args.run_id)
    except (OSError, ValueError) as error:
        print(f"demo workspace: refused: {error}", file=sys.stderr)
        return 2
    print(relative)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
