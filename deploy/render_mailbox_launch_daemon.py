#!/usr/bin/env python3
"""Render the macOS system startup job for the local mailbox supervisor."""

import argparse
from contextlib import nullcontext
from hashlib import sha256
import os
from pathlib import Path
import plistlib
import pwd
import shutil
import subprocess
import sys

from supervise_mailboxes import (
    SavedRoleStore, add_compliance_options, add_enrollment_options, binding_key, load_catalog, ownership_configuration,
    reminder_schedule, require_separate_report, select_catalog,
)
from harness_private_store import ROOT
from mailbox_compliance_state import LEDGER, LOCK, verify_storage_paths
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, worktree_directory
from project_env import local_directory


def launch_daemon(catalog, report_file, *, compliance_state_dir=None, reserve_reminders=None, send_reminders=False,
                  worktree=None, saved_state_dir=None, ownership_state_dir=None, executable=None):
    account = os.geteuid()
    if account == 0:
        raise ValueError("render the job as the checkout owner so the supervisor runs unprivileged")
    reminder_schedule(compliance_state_dir, reserve_reminders, send_reminders)
    root = ROOT if worktree is None else worktree[0]
    source = select_catalog(catalog, saved_state_dir, worktree)
    enrollments, settings, senders = load_catalog(source, worktree)
    if send_reminders and not senders:
        raise ValueError("--send-reminders requires a configured reminder sender")
    if executable is None:
        path = os.pathsep.join(str(Path(directory).absolute()) for directory in os.get_exec_path())
        executable = shutil.which("rb", path=path)
    else:
        path = os.pathsep.join((str(executable.parent), os.defpath))
    if executable is None:
        raise ValueError("put the prepared rb on PATH before rendering the job")
    commands = ["saved-roles"]
    if compliance_state_dir is not None and ownership_state_dir is None:
        commands.append("health")
    needs_enrolled_health = isinstance(source, SavedRoleStore) or any(
        "role" not in entry or "native_session" not in settings.get(binding_key(entry, entry["role"]), {})
        for entry in enrollments
    )
    if send_reminders:
        commands.extend(("reminder-target", "send-reminder"))
    for command in commands:
        check = subprocess.run([executable, "mailbox", "listener", command, "--help"],
                               cwd=root, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
        if check.returncode != 0:
            raise ValueError(f"the selected rb does not support mailbox listener {command}")
        if (command == "health" and needs_enrolled_health
                and b"--expect-enrolled-session" not in check.stdout.split()):
            raise ValueError("the selected rb does not support saved enrollment health")

    report_path = local_path(report_file, worktree)
    if worktree is None:
        local_directory(root, report_path.parent.relative_to(root).as_posix())
    with (ownership_configuration(ownership_state_dir, worktree, executable) as ownership_store,
          worktree_directory(report_path.parent, worktree) as reports):
        require_separate_report(source, report_path, reports, worktree, ownership_store=ownership_store)
        try:
            existing = os.open(report_path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                               dir_fd=reports.fd)
        except FileNotFoundError:
            pass
        else:
            try:
                require_separate_report(source, report_path, reports, worktree, existing, ownership_store=ownership_store)
            finally:
                os.close(existing)
    label = "org.reasonbraid.mailbox-host"
    selection = ()
    if catalog is not None:
        selection = ("--catalog", catalog)
    elif saved_state_dir is not None:
        selection = ("--saved-state-dir", saved_state_dir)
    arguments = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                 *selection, "--report-file", report_file]
    if worktree is not None:
        label += "." + sha256(os.fsencode(root)).hexdigest()[:20]
        arguments.append("--worktree")
    if ownership_state_dir is not None:
        arguments.extend(("--ownership-state-dir", ownership_state_dir))
    if compliance_state_dir is not None:
        state_path = local_path(compliance_state_dir, worktree)
        with worktree_directory(state_path, worktree, private=True):
            verify_storage_paths(state_path, source if isinstance(source, Path) else None, report_path,
                                 worktree=worktree)
            require_ignored_paths(worktree, state_path, state_path / LEDGER, state_path / LOCK)
        arguments.extend(("--compliance-state-dir", compliance_state_dir))
    if reserve_reminders is not None:
        arguments.extend(("--reserve-reminders", *map(str, reserve_reminders)))
    if send_reminders:
        arguments.append("--send-reminders")
    return {
        "Label": label,
        "UserName": pwd.getpwuid(account).pw_name,
        "ProgramArguments": arguments,
        "WorkingDirectory": str(root),
        "EnvironmentVariables": {"PATH": path},
        "RunAtLoad": True,
        "KeepAlive": True,
        "ThrottleInterval": 15,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_enrollment_options(parser)
    parser.add_argument("--report-file", default=".project-data/mailboxes/launchd/supervisor.log",
                        help="private supervisor report relative to the selected root")
    add_compliance_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("this startup definition is for macOS launchd")
    os.umask(0o077)
    try:
        with (current_worktree() if args.worktree else nullcontext()) as worktree:
            job = launch_daemon(args.catalog, args.report_file, compliance_state_dir=args.compliance_state_dir,
                                reserve_reminders=args.reserve_reminders, send_reminders=args.send_reminders,
                                worktree=worktree, saved_state_dir=args.saved_state_dir,
                                ownership_state_dir=args.ownership_state_dir)
        plistlib.dump(job, sys.stdout.buffer)
    except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
