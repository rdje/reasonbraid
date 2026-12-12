#!/usr/bin/env python3
"""Reconcile the approved mailbox fleet service at macOS login."""

import argparse
import json
import os
from pathlib import Path
import pwd
import re
import subprocess
import sys

from reconcile_mailbox_fleet import DEFAULT_INTERVAL, add_fleet_options, load_fleet, valid_interval, validate_fleet_report
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, worktree_fingerprints
from mailbox_worktree import current_worktree, local_path
from reconcile_mailbox_launch_agent import reconcile


LABEL = "org.reasonbraid.mailbox-fleet"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_fleet_options(parser, report_required=True)
    parser.add_argument("--label", default=LABEL)
    parser.add_argument("--remove", action="store_true", help="remove the exact matching login registration")
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS login account")
    if not valid_interval(args.interval):
        parser.error("--interval requires a positive finite number of seconds")
    if not re.fullmatch(re.escape(LABEL) + r"(?:\.[A-Za-z0-9-]+)*", args.label):
        parser.error(f"The fleet launchd label must use the {LABEL} prefix.")
    os.umask(0o077)
    native_directory = Path(pwd.getpwuid(os.geteuid()).pw_dir) / "Library" / "LaunchAgents"
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Start fleet registration from the ReasonBraid checkout.")
            catalog, report = (local_path(path).relative_to(ROOT).as_posix()
                               for path in (args.fleet_file, args.report_file))
            with open_ownership_store(args.ownership_state_dir) as store:
                if not args.remove:
                    load_fleet(local_path(catalog), worktree)
                    validate_fleet_report(args, worktree, store)
                fingerprint, _ = worktree_fingerprints(worktree, store.volume)
                interval = DEFAULT_INTERVAL if args.interval is None else args.interval
                arguments = [sys.executable, "-B", str(ROOT / "deploy/reconcile_mailbox_fleet.py"),
                             "--watch", "--interval", str(interval), "--if-worktree", fingerprint,
                             "--fleet-file", catalog, "--report-file", report,
                             "--ownership-state-dir", store.directory.relative]
                for parent in args.workspace_parent or ():
                    arguments.extend(("--workspace-parent", str(parent.resolve())))
                job = {"Label": args.label, "ProgramArguments": arguments, "WorkingDirectory": str(ROOT),
                       "EnvironmentVariables": {"PATH": os.pathsep.join(str(Path(item).absolute())
                                                                       for item in os.get_exec_path())},
                       "RunAtLoad": True, "KeepAlive": True, "ThrottleInterval": 5}
                state = reconcile(job, native_directory, worktree, store, remove=args.remove)
        print(json.dumps({"state": state, "label": args.label}))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
