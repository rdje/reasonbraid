#!/usr/bin/env python3
"""Reconcile mailbox login jobs for the host's approved worktrees."""

import argparse
import json
import math
import os
from pathlib import Path
import signal
import stat
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from harness_private_store import ROOT
from mailbox_host_ownership import (open_ownership_store, ownership_fingerprints, require_named_ownership,
                                    volume_identity, worktree_fingerprints)
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, worktree_directory
from reconcile_mailbox_launch_agent import WORKTREE_ID
from supervise_mailboxes import reminder_schedule, report_destination, require_separate_report, unique_fields


PATH_OPTIONS = {
    "report_file": "--report-file",
    "saved_state_dir": "--saved-state-dir",
    "catalog": "--catalog",
    "compliance_state_dir": "--compliance-state-dir",
}
FIELDS = {"worktree_id", "reserve_reminders", "send_reminders"} | PATH_OPTIONS.keys()
DEFAULT_INTERVAL = 30


def load_fleet(path, worktree):
    require_ignored_paths(worktree, path)
    with worktree_directory(path.parent, worktree) as directory:
        catalog = json.loads(directory.read_file(path.name), object_pairs_hook=unique_fields)
    if not isinstance(catalog, dict) or set(catalog) != {"worktrees"} or not isinstance(catalog["worktrees"], list):
        raise ValueError("The fleet catalog requires a worktrees list.")

    approved = {}
    for entry in catalog["worktrees"]:
        if (not isinstance(entry, dict) or not {"worktree_id", "report_file"} <= entry.keys() <= FIELDS
                or not isinstance(entry["worktree_id"], str) or not WORKTREE_ID.fullmatch(entry["worktree_id"])):
            raise ValueError("Each fleet worktree requires an exact fingerprint and report path.")
        fingerprint = entry["worktree_id"]
        if fingerprint in approved:
            raise ValueError("The fleet catalog repeats an approved worktree fingerprint.")
        if "saved_state_dir" in entry and "catalog" in entry:
            raise ValueError("A fleet worktree can select a saved store or a catalog.")
        arguments = []
        for field, option in PATH_OPTIONS.items():
            if field in entry:
                relative = local_path(entry[field]).relative_to(ROOT).as_posix()
                arguments.append(f"{option}={relative}")
        reserve = entry.get("reserve_reminders")
        send = entry.get("send_reminders", False)
        if ("reserve_reminders" in entry and (not isinstance(reserve, list) or len(reserve) != 2
                                             or any(type(value) is not int for value in reserve))):
            raise ValueError("The fleet reminder schedule requires two integer delays.")
        if type(send) is not bool or (send and "catalog" not in entry):
            raise ValueError("A fleet sending job requires an authorized catalog.")
        reminder_schedule(entry.get("compliance_state_dir"), reserve, send)
        if reserve is not None:
            arguments.extend(("--reserve-reminders", *map(str, reserve)))
        if send:
            arguments.append("--send-reminders")
        approved[fingerprint] = arguments
    return approved


def available_worktrees(parents, approved, store):
    matches = {}
    for location in parents:
        parent = Path(location).resolve(strict=True)
        if parent.stat().st_dev != store.root.device:
            raise ValueError("Workspace parents must be on the ReasonBraid checkout volume.")
        with os.scandir(parent) as entries:
            for entry in entries:
                try:
                    info = entry.stat(follow_symlinks=False)
                except FileNotFoundError:
                    continue
                if not stat.S_ISDIR(info.st_mode) or info.st_dev != store.root.device or info.st_uid != os.geteuid():
                    continue
                fingerprint = ownership_fingerprints(store.volume, (info.st_dev, info.st_ino))[0]
                if fingerprint in approved:
                    matches[fingerprint] = Path(entry.path)
    return matches


def register_worktree(worktree, fingerprint, options, store):
    command = [sys.executable, "-B", str(ROOT / "deploy/reconcile_mailbox_launch_agent.py"),
               "--if-worktree", fingerprint, "--ownership-state-dir", store.directory.relative, *options]
    outcome = {"worktree_id": fingerprint}
    try:
        require_named_ownership(store)
        result = subprocess.run(command, cwd=worktree, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=60)
        if result.returncode != 0:
            diagnostic = result.stderr.strip().splitlines()
            return {**outcome, "state": "error", "detail": diagnostic[-1] if diagnostic else "Registration failed."}
        registered = json.loads(result.stdout)
        if (not isinstance(registered, dict) or set(registered) != {"state", "label"}
                or registered["state"] not in ("loaded", "present") or not isinstance(registered["label"], str)):
            raise ValueError("The native registration did not return a job.")
        return {**outcome, **registered}
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        return {**outcome, "state": "error", "detail": str(error)}


def reconcile_pass(args, worktree, stopping=lambda: False):
    approved = load_fleet(local_path(args.fleet_file), worktree)
    with open_ownership_store(args.ownership_state_dir) as store:
        matches = available_worktrees(args.workspace_parent or [ROOT.parent], approved, store)
        outcomes = []
        for fingerprint, options in approved.items():
            if stopping():
                break
            if fingerprint in matches:
                outcome = register_worktree(matches[fingerprint], fingerprint, options, store)
            else:
                outcome = {"worktree_id": fingerprint, "state": "worktree_unavailable"}
            outcomes.append(outcome)
    return {"worktrees": outcomes}


def validate_fleet_report(args, worktree, store):
    catalog, path = local_path(args.fleet_file), local_path(args.report_file)
    with worktree_directory(path.parent, worktree) as directory:
        require_separate_report(catalog, path, directory, worktree, ownership_store=store)
        try:
            descriptor = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                                 dir_fd=directory.fd)
        except FileNotFoundError:
            return
        try:
            require_separate_report(catalog, path, directory, worktree, descriptor, ownership_store=store)
        finally:
            os.close(descriptor)


def publish_frame(args, worktree, frame):
    if args.report_file is None:
        print(json.dumps(frame), flush=True)
        return
    with (open_ownership_store(args.ownership_state_dir, identify_volume=False) as store,
          report_destination(local_path(args.report_file), local_path(args.fleet_file),
                             worktree, ownership_store=store) as report):
        print(json.dumps(frame), file=report, flush=True)


def watch_fleet(args, worktree):
    stopping = False
    previous = None
    interval = DEFAULT_INTERVAL if args.interval is None else args.interval

    def request_stop(_signal, _frame):
        nonlocal stopping
        stopping = True

    signal.signal(signal.SIGINT, request_stop)
    signal.signal(signal.SIGTERM, request_stop)
    while not stopping:
        try:
            frame = reconcile_pass(args, worktree, lambda: stopping)
        except (OSError, ValueError, subprocess.TimeoutExpired) as error:
            frame = {"state": "error", "detail": str(error)}
        if stopping:
            break
        if frame != previous:
            publish_frame(args, worktree, frame)
            previous = frame
        deadline = time.monotonic() + interval
        while not stopping:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            time.sleep(min(remaining, 1))
    return 0


def add_fleet_options(parser, *, report_required=False):
    parser.add_argument("--fleet-file", required=True, help="private checkout-relative catalog of approved worktree fingerprints")
    parser.add_argument("--ownership-state-dir", required=True, help="private checkout-relative ownership registry")
    parser.add_argument("--workspace-parent", action="append", type=Path,
                        help="runtime parent to check for approved worktrees, repeat to select several")
    parser.add_argument("--interval", type=float, help="seconds between fleet watch passes (default 30)")
    parser.add_argument("--report-file", required=report_required, help="append watch results in private checkout-relative storage")


def valid_interval(seconds):
    return seconds is None or (math.isfinite(seconds) and seconds > 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_fleet_options(parser)
    parser.add_argument("--watch", action="store_true", help="reconcile approvals continuously and report changes")
    parser.add_argument("--if-worktree", help="authorized ReasonBraid checkout fingerprint")
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS login account")
    if not valid_interval(args.interval) or (args.interval is not None and not args.watch):
        parser.error("--interval requires --watch and a positive finite number of seconds")
    if args.report_file is not None and not args.watch:
        parser.error("--report-file requires --watch")
    if args.if_worktree is not None and not WORKTREE_ID.fullmatch(args.if_worktree):
        parser.error("--if-worktree requires the exact worktree fingerprint")
    os.umask(0o077)
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Start fleet reconciliation from the ReasonBraid checkout.")
            if args.if_worktree is not None:
                preferred, _ = worktree_fingerprints(worktree, volume_identity(worktree))
                if args.if_worktree != preferred:
                    raise ValueError("The fleet checkout does not match the authorized fingerprint.")
            if args.watch:
                if args.report_file is not None:
                    with open_ownership_store(args.ownership_state_dir, identify_volume=False) as store:
                        validate_fleet_report(args, worktree, store)
                return watch_fleet(args, worktree)
            frame = reconcile_pass(args, worktree)
        print(json.dumps(frame))
        return 0 if all(row["state"] in ("loaded", "present") for row in frame["worktrees"]) else 1
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
