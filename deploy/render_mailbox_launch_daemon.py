#!/usr/bin/env python3
"""Render the macOS system startup job for the local mailbox supervisor."""

import argparse
import os
from pathlib import Path
import plistlib
import pwd
import shutil
import subprocess
import sys

from supervise_mailboxes import ROOT, add_compliance_options, load_catalog, local_path, reminder_schedule
from harness_private_store import Directory
from mailbox_compliance_state import verify_storage_paths
from project_env import local_directory


def launch_daemon(catalog, report_file, *, compliance_state_dir=None, reserve_reminders=None, send_reminders=False):
    account = os.geteuid()
    if account == 0:
        raise ValueError("render the job as the checkout owner so the supervisor runs unprivileged")
    reminder_schedule(compliance_state_dir, reserve_reminders, send_reminders)
    catalog_path = local_path(catalog)
    _, _, senders = load_catalog(catalog_path)
    if send_reminders and not senders:
        raise ValueError("--send-reminders requires a configured reminder sender")
    path = os.pathsep.join(str(Path(directory).absolute()) for directory in os.get_exec_path())
    executable = shutil.which("rb", path=path)
    if executable is None:
        raise ValueError("put the prepared rb on PATH before rendering the job")
    commands = ["saved-roles"]
    if compliance_state_dir is not None:
        commands.append("health")
    if send_reminders:
        commands.extend(("reminder-target", "send-reminder"))
    for command in commands:
        check = subprocess.run([executable, "mailbox", "listener", command, "--help"],
                               cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
        if check.returncode != 0:
            raise ValueError(f"the selected rb does not support mailbox listener {command}")

    report_path = local_path(report_file)
    local_directory(ROOT, str(report_path.parent.relative_to(ROOT)))
    arguments = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                 "--catalog", catalog, "--report-file", report_file]
    if compliance_state_dir is not None:
        state_path = local_path(compliance_state_dir)
        with Directory.root() as root, root.walk(state_path.relative_to(ROOT).as_posix(), private=True):
            verify_storage_paths(state_path, catalog_path, report_path)
        arguments.extend(("--compliance-state-dir", compliance_state_dir))
    if reserve_reminders is not None:
        arguments.extend(("--reserve-reminders", *map(str, reserve_reminders)))
    if send_reminders:
        arguments.append("--send-reminders")
    return {
        "Label": "org.reasonbraid.mailbox-host",
        "UserName": pwd.getpwuid(account).pw_name,
        "ProgramArguments": arguments,
        "WorkingDirectory": str(ROOT),
        "EnvironmentVariables": {"PATH": path},
        "RunAtLoad": True,
        "KeepAlive": True,
        "ThrottleInterval": 15,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", required=True, help="private mailbox catalog relative to this repository")
    parser.add_argument("--report-file", default=".project-data/mailboxes/launchd/supervisor.log",
                        help="private supervisor report relative to this repository")
    add_compliance_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("this startup definition is for macOS launchd")
    os.umask(0o077)
    try:
        job = launch_daemon(args.catalog, args.report_file, compliance_state_dir=args.compliance_state_dir,
                            reserve_reminders=args.reserve_reminders, send_reminders=args.send_reminders)
        plistlib.dump(job, sys.stdout.buffer)
    except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
