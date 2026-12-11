#!/usr/bin/env python3
"""Render the macOS login job for one checkout's host pressure monitor."""

import argparse
import os
from pathlib import Path
import plistlib
import re
import sys

from coordinate_host import (DATABASE, DEFAULT_HOST_USED_PERCENT, PRESSURE_WRITER_LOCK, STATE_DIRECTORY,
                             positive_integer, require_memory_cap)
from harness_private_store import Directory, ROOT
from mailbox_worktree import local_path, require_ignored_paths


LABEL = "org.reasonbraid.host-coordinator"


def launch_agent(state_directory, max_used_percent, label):
    if os.geteuid() == 0:
        raise ValueError("Render the coordinator job as the checkout owner.")
    if not re.fullmatch(re.escape(LABEL) + r"(?:\.[A-Za-z0-9-]+)*", label):
        raise ValueError(f"The coordinator launchd label must use the {LABEL} prefix.")
    require_memory_cap(max_used_percent)
    path = local_path(state_directory)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path, path / DATABASE, path / PRESSURE_WRITER_LOCK)
        state = path.relative_to(ROOT).as_posix()
        with root.walk(state, private=True) as directory:
            if not directory.still_named_by(root):
                raise ValueError("The coordinator directory changed while rendering its startup job.")
    return {
        "Label": label,
        "ProgramArguments": [str(Path(sys.executable).absolute()), "-B", str(ROOT / "deploy/coordinate_host.py"),
                             "--state-dir", state, "pressure", "--watch", "--max-used-percent", str(max_used_percent)],
        "WorkingDirectory": str(ROOT),
        "RunAtLoad": True,
        "KeepAlive": True,
        "ThrottleInterval": 5,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", default=STATE_DIRECTORY, help="private coordinator directory relative to the checkout")
    parser.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT)
    parser.add_argument("--label", default=LABEL)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The host coordinator login job requires macOS launchd.")
    try:
        plistlib.dump(launch_agent(args.state_dir, args.max_used_percent, args.label), sys.stdout.buffer)
    except (OSError, ValueError, RuntimeError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
