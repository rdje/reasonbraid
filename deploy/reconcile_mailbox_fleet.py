#!/usr/bin/env python3
"""Reconcile mailbox login jobs for the host's approved worktrees."""

import argparse
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, ownership_fingerprints, require_named_ownership
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, worktree_directory
from reconcile_mailbox_launch_agent import WORKTREE_ID
from supervise_mailboxes import reminder_schedule, unique_fields


PATH_OPTIONS = {
    "report_file": "--report-file",
    "saved_state_dir": "--saved-state-dir",
    "catalog": "--catalog",
    "compliance_state_dir": "--compliance-state-dir",
}
FIELDS = {"worktree_id", "reserve_reminders", "send_reminders"} | PATH_OPTIONS.keys()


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fleet-file", required=True, help="private checkout-relative catalog of approved worktree fingerprints")
    parser.add_argument("--ownership-state-dir", required=True, help="private checkout-relative ownership registry")
    parser.add_argument("--workspace-parent", action="append", type=Path,
                        help="runtime parent to check for approved worktrees, repeat to select several")
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS login account")
    os.umask(0o077)
    try:
        with current_worktree() as worktree:
            if worktree[0] != ROOT:
                raise ValueError("Start fleet reconciliation from the ReasonBraid checkout.")
            approved = load_fleet(local_path(args.fleet_file), worktree)
            with open_ownership_store(args.ownership_state_dir) as store:
                matches = available_worktrees(args.workspace_parent or [ROOT.parent], approved, store)
                outcomes = [
                    register_worktree(matches[fingerprint], fingerprint, options, store)
                    if fingerprint in matches else {"worktree_id": fingerprint, "state": "worktree_unavailable"}
                    for fingerprint, options in approved.items()
                ]
        print(json.dumps({"worktrees": outcomes}))
        return 0 if all(row["state"] in ("loaded", "present") for row in outcomes) else 1
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
