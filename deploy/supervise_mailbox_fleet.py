#!/usr/bin/env python3
"""Run one foreground watcher controller for approved mailbox worktrees."""

import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, ownership_store_fingerprint
from mailbox_worktree import current_worktree, local_path
from reconcile_mailbox_fleet import (DEFAULT_INTERVAL, add_fleet_options, available_worktrees, load_fleet,
                                     valid_interval, validate_fleet_report)
from reconcile_mailbox_launch_agent import locked_registration
from run_named_mailbox_watcher import approval_digest
from supervise_mailboxes import report_destination


RETIRE_SECONDS = 20
POLL_SECONDS = 0.2


@dataclass
class WorktreeWatcher:
    scope: tuple
    process: subprocess.Popen
    pipe: int
    retire_by: float | None = None

    def retire(self):
        if self.retire_by is None:
            os.close(self.pipe)
            self.retire_by = time.monotonic() + RETIRE_SECONDS

    def poll(self):
        code = self.process.poll()
        if code is None and self.retire_by is not None and time.monotonic() >= self.retire_by:
            self.process.kill()
            code = self.process.wait(timeout=5)
        if code is not None:
            self.retire()
        return code


def start_watcher(fingerprint, scope, command):
    reader, writer = os.pipe()
    try:
        approval = approval_digest(scope[1])
        process = subprocess.Popen([*command, f"--watcher-worktree={fingerprint}", f"--fleet-parent-fd={reader}",
                                    f"--if-approval={approval}"],
                                   cwd=ROOT, stdin=subprocess.DEVNULL, pass_fds=(reader,))
    except BaseException:
        os.close(writer)
        raise
    finally:
        os.close(reader)
    return WorktreeWatcher(scope, process, writer)


def report_alias(report, worktree, options):
    if report is None:
        return False
    name = next(option.removeprefix("--report-file=") for option in options if option.startswith("--report-file="))
    watcher_report = worktree / name
    if watcher_report == report:
        return True
    try:
        return os.path.samestat(watcher_report.stat(), report.stat())
    except FileNotFoundError:
        return False


def reconcile_watchers(approved, matches, watchers, command, report):
    conflicts = {}
    for fingerprint, path in matches.items():
        try:
            if report_alias(report, path, approved[fingerprint]):
                conflicts[fingerprint] = "The fleet report and worktree report must use different files."
        except OSError as error:
            conflicts[fingerprint] = str(error)
    wanted = {fingerprint: (matches[fingerprint], tuple(options)) for fingerprint, options in approved.items()
              if fingerprint in matches and fingerprint not in conflicts}
    exits = {}
    for fingerprint, watcher in list(watchers.items()):
        if wanted.get(fingerprint) != watcher.scope:
            watcher.retire()
        code = watcher.poll()
        if code is not None:
            exits[fingerprint] = code
            del watchers[fingerprint]

    outcomes = []
    for fingerprint in approved:
        outcome = {"worktree_id": fingerprint}
        watcher = watchers.get(fingerprint)
        if watcher is not None:
            state = "watching" if watcher.retire_by is None else "retiring"
            outcome.update(state=state, pid=watcher.process.pid)
        elif fingerprint in conflicts:
            outcome.update(state="error", detail=conflicts[fingerprint])
        elif fingerprint not in wanted:
            outcome["state"] = "worktree_unavailable"
        else:
            try:
                watcher = start_watcher(fingerprint, wanted[fingerprint], command)
            except OSError as error:
                outcome.update(state="error", detail=str(error))
            else:
                watchers[fingerprint] = watcher
                outcome.update(state="watching", pid=watcher.process.pid)
        if fingerprint in exits:
            outcome["previous_exit"] = exits[fingerprint]
        outcomes.append(outcome)
    retiring = [{"worktree_id": fingerprint, "pid": watcher.process.pid}
                for fingerprint, watcher in watchers.items() if fingerprint not in approved]
    return {"worktrees": outcomes, "retiring": retiring}


def run_fleet(args, checkout, store, check_lease):
    catalog = local_path(args.fleet_file)
    report = local_path(args.report_file) if args.report_file is not None else None
    relatives = [str(path) for path in args.workspace_parent or ()]
    parents = [ROOT.parent, *(local_path(path) for path in relatives)]
    for path in args.tool_dir:
        local_path(path)
    registry = ownership_store_fingerprint(store)
    command = [sys.executable, "-E", "-s", "-B", str(ROOT / "deploy/run_named_mailbox_watcher.py"), "--watch",
               f"--watcher-fleet-file={args.fleet_file}", f"--if-registry={registry}",
               f"--watcher-ownership-state-dir={store.directory.relative}",
               *(f"--watcher-workspace-parent={path}" for path in relatives),
               *(f"--watcher-tool-dir={path}" for path in args.tool_dir)]
    interval = DEFAULT_INTERVAL if args.interval is None else args.interval
    watchers = {}
    previous = None
    stopping = False

    def request_stop(_signal, _frame):
        nonlocal stopping
        stopping = True

    signal.signal(signal.SIGINT, request_stop)
    signal.signal(signal.SIGTERM, request_stop)
    try:
        while not stopping:
            check_lease()
            try:
                approved = load_fleet(catalog, checkout)
                matches = available_worktrees(parents, approved, store)
            except (OSError, ValueError) as error:
                frame = {"state": "error", "detail": str(error)}
            else:
                frame = reconcile_watchers(approved, matches, watchers, command, report)
            if stopping:
                break
            if frame != previous:
                with report_destination(report, catalog, checkout, ownership_store=store) as output:
                    print(json.dumps(frame), file=output, flush=True)
                previous = frame
            deadline = time.monotonic() + interval
            while not stopping and (remaining := deadline - time.monotonic()) > 0:
                time.sleep(min(POLL_SECONDS, remaining))
    finally:
        for watcher in watchers.values():
            watcher.retire()
        while watchers:
            watchers = {fingerprint: watcher for fingerprint, watcher in watchers.items() if watcher.poll() is None}
            if watchers:
                time.sleep(POLL_SECONDS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_fleet_options(parser)
    parser.add_argument("--tool-dir", action="append", default=[], help="checkout-relative harness executable directory")
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS account")
    if not valid_interval(args.interval):
        parser.error("--interval requires a positive finite number of seconds")
    os.umask(0o077)
    try:
        with current_worktree() as checkout, open_ownership_store(args.ownership_state_dir) as store:
            if checkout[0] != ROOT:
                raise ValueError("Start the fleet controller from the ReasonBraid checkout.")
            if args.report_file is not None:
                validate_fleet_report(args, checkout, store)
            with locked_registration(store, "org.reasonbraid.mailbox-fleet.supervision") as check_lease:
                run_fleet(args, checkout, store, check_lease)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
