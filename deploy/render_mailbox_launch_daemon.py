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

from supervise_mailboxes import ROOT, load_catalog, local_path
from project_env import local_directory


def launch_daemon(catalog, report_file):
    account = os.geteuid()
    if account == 0:
        raise ValueError("render the job as the checkout owner so the supervisor runs unprivileged")
    load_catalog(local_path(catalog))
    path = os.pathsep.join(str(Path(directory).absolute()) for directory in os.get_exec_path())
    executable = shutil.which("rb", path=path)
    if executable is None:
        raise ValueError("put the prepared rb on PATH before rendering the job")
    check = subprocess.run([executable, "mailbox", "listener", "saved-roles", "--help"],
                           cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
    if check.returncode != 0:
        raise ValueError("the selected rb does not support registered mailbox discovery")

    report_path = local_path(report_file)
    local_directory(ROOT, str(report_path.parent.relative_to(ROOT)))
    return {
        "Label": "org.reasonbraid.mailbox-host",
        "UserName": pwd.getpwuid(account).pw_name,
        "ProgramArguments": [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                             "--catalog", catalog, "--report-file", report_file],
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
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("this startup definition is for macOS launchd")
    os.umask(0o077)
    try:
        plistlib.dump(launch_daemon(args.catalog, args.report_file), sys.stdout.buffer)
    except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
