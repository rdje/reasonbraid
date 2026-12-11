#!/usr/bin/env python3
"""Reconcile the native coordinator jobs for one private queue on macOS."""

import argparse
import json
import os
from pathlib import Path
import pwd
import subprocess
import sys

from coordinate_host import DEFAULT_HOST_USED_PERCENT, STATE_DIRECTORY, coordinator_directory_fingerprint, positive_integer
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store
from mailbox_worktree import current_worktree
from reconcile_mailbox_launch_agent import reconcile
from render_host_coordinator_launch_agent import DISPATCH_LABEL, LABEL, add_dispatcher_options, launch_agent, select_mailbox


def registered_job(args, label, fingerprint, *, mailbox=None):
    job = launch_agent(args.state_dir, args.max_used_percent, label, mailbox=mailbox, for_removal=args.remove)
    job["ProgramArguments"].extend(("--if-queue", fingerprint))
    return job


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", default=STATE_DIRECTORY, help="private coordinator directory relative to the checkout")
    parser.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT)
    parser.add_argument("--label")
    parser.add_argument("--pressure-label", help="matching pressure monitor label for a dispatcher registration")
    parser.add_argument("--remove", action="store_true", help="remove the exact matching login registration")
    add_dispatcher_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS login account")
    if args.pressure_label is not None and not args.dispatcher:
        parser.error("--pressure-label requires --dispatcher")
    mailbox = select_mailbox(parser, args)
    label = args.label if args.label is not None else (DISPATCH_LABEL if args.dispatcher else LABEL)
    os.umask(0o077)
    native_directory = Path(pwd.getpwuid(os.geteuid()).pw_dir) / "Library" / "LaunchAgents"
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Start the coordinator registration from the ReasonBraid checkout.")
            with open_ownership_store(args.state_dir, identify_volume=False) as store:
                fingerprint = coordinator_directory_fingerprint(store.root, store.directory)
                job = registered_job(args, label, fingerprint, mailbox=mailbox)
                required = (registered_job(args, args.pressure_label or LABEL, fingerprint)
                            if args.dispatcher and not args.remove else None)
                state = reconcile(job, native_directory, worktree, store, remove=args.remove, require_job=required)
        print(json.dumps({"state": state, "label": job["Label"]}))
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
