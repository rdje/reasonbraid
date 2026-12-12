#!/usr/bin/env python3
"""Run the approved worktree watcher from its prepared macOS app."""

import argparse
from contextlib import chdir, contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import pwd
import subprocess
import sys

from coordinate_host_mailbox import mailbox_executable
from harness_private_store import ROOT
from mailbox_host_ownership import open_ownership_store, ownership_store_fingerprint, require_named_ownership, worktree_fingerprints
from mailbox_worktree import current_worktree, local_path, require_named_worktree, worktree_directory
from reconcile_mailbox_fleet import available_worktrees, load_fleet
from reconcile_mailbox_launch_agent import WORKTREE_ID
from render_mailbox_launch_daemon import launch_daemon
from supervise_mailboxes import add_compliance_options


SYSTEM_TOOL_PATHS = ("/opt/homebrew/bin", "/usr/local/bin", os.defpath, "/usr/sbin", "/sbin")
LOGIN_TOOL_PATHS = (".local/bin", ".kimi-code/bin", ".bun/bin")


def add_named_watcher_options(parser):
    parser.add_argument("--watcher-worktree", help="authorized Git worktree fingerprint for the named watcher")
    parser.add_argument("--watcher-fleet-file", help="private checkout-relative approved worktree catalog")
    parser.add_argument("--watcher-ownership-state-dir", help="private checkout-relative watcher ownership registry")
    parser.add_argument("--watcher-workspace-parent", action="append", default=[],
                        help="additional checkout-relative parent of approved worktrees")
    parser.add_argument("--watcher-tool-dir", action="append", default=[],
                        help="additional checkout-relative harness executable directory")


def select_named_watcher(parser, args):
    fields = (args.watcher_worktree, args.watcher_fleet_file, args.watcher_ownership_state_dir)
    if args.watcher_worktree is None:
        if any(fields) or args.watcher_workspace_parent or args.watcher_tool_dir:
            parser.error("named watcher options require --watcher-worktree")
        return False
    if not all(fields) or not WORKTREE_ID.fullmatch(args.watcher_worktree):
        parser.error("the named watcher requires an exact --watcher-worktree, --watcher-fleet-file and "
                     "--watcher-ownership-state-dir")
    return True


def approved_options(arguments):
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--catalog")
    parser.add_argument("--saved-state-dir")
    parser.add_argument("--report-file", required=True)
    add_compliance_options(parser)
    return parser.parse_args(arguments)


def approval_digest(arguments):
    return sha256(json.dumps(arguments).encode()).hexdigest()


@contextmanager
def watcher_scope(args, checkout, *, registry_fingerprint=None, expected_approval=None):
    approved = load_fleet(local_path(args.watcher_fleet_file), checkout)
    fingerprint = args.watcher_worktree
    if fingerprint not in approved:
        raise ValueError("The named watcher worktree is absent from the approval catalog.")
    arguments = approved[fingerprint]
    if expected_approval is not None and approval_digest(arguments) != expected_approval:
        raise ValueError("The named watcher approval changed before its launch.")
    options = approved_options(arguments)
    parents = [ROOT.parent, *(local_path(item) for item in args.watcher_workspace_parent)]
    executable = mailbox_executable("target/debug/rb")
    tool_paths = [str(executable.parent)]
    for path in args.watcher_tool_dir:
        tool_dir = local_path(path, checkout)
        with worktree_directory(tool_dir, checkout):
            tool_paths.append(str(tool_dir))
    account_home = Path(pwd.getpwuid(os.geteuid()).pw_dir)
    tool_paths.extend(str(account_home / path) for path in LOGIN_TOOL_PATHS)
    with open_ownership_store(args.watcher_ownership_state_dir, fingerprint=registry_fingerprint) as store:
        identity = ownership_store_fingerprint(store)
        selected = available_worktrees(parents, {fingerprint: None}, store).get(fingerprint)
        if selected is None:
            raise ValueError("The authorized named watcher worktree is unavailable on the checkout volume.")
        with chdir(selected), current_worktree() as worktree:
            if worktree_fingerprints(worktree, store.volume)[0] != fingerprint:
                raise ValueError("The named watcher worktree does not match the authorized fingerprint.")
            job = launch_daemon(options.catalog, options.report_file, worktree=worktree,
                                saved_state_dir=options.saved_state_dir, ownership_state_dir=store.directory.relative,
                                compliance_state_dir=options.compliance_state_dir, reserve_reminders=options.reserve_reminders,
                                send_reminders=options.send_reminders, executable=executable)
            require_named_worktree(*worktree)
            require_named_ownership(store)
            job["EnvironmentVariables"]["PATH"] = os.pathsep.join((*tool_paths, *SYSTEM_TOOL_PATHS))
            yield job, identity, options


def watcher_options(args, checkout):
    with watcher_scope(args, checkout) as (job, registry_fingerprint, _):
        options = [f"--watcher-worktree={args.watcher_worktree}", f"--watcher-fleet-file={args.watcher_fleet_file}",
                   f"--watcher-ownership-state-dir={args.watcher_ownership_state_dir}",
                   f"--if-registry={registry_fingerprint}",
                   *(f"--watcher-workspace-parent={path}" for path in args.watcher_workspace_parent),
                   *(f"--watcher-tool-dir={path}" for path in args.watcher_tool_dir)]
        return options, job


def watcher_health(command, options, scope, fingerprint, environment):
    selection = []
    if options.catalog is not None:
        selection = ["--catalog", options.catalog]
    elif options.saved_state_dir is not None:
        selection = ["--saved-state-dir", options.saved_state_dir]
    check = subprocess.run([*command, *selection, *scope, "--worktree", "--check-health"],
                           env=environment, stdin=subprocess.DEVNULL, capture_output=True, timeout=30)
    report = json.loads(check.stdout)
    if check.returncode not in (0, 1, 2) or not isinstance(report, dict):
        raise ValueError("The named watcher did not return a health report.")
    return {"worktree_id": fingerprint, "health_exit": check.returncode, "report": report}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument("--watch", action="store_true", help="run the authorized watcher")
    operation.add_argument("--health", action="store_true", help="inspect enrollment health once")
    operation.add_argument("--verify-scope", action="store_true", help="check scope without running the watcher")
    parser.add_argument("--if-registry", required=True, help="authorized watcher registry fingerprint")
    parser.add_argument("--fleet-parent-fd", type=int, help=argparse.SUPPRESS)
    parser.add_argument("--if-approval", help=argparse.SUPPRESS)
    add_named_watcher_options(parser)
    args = parser.parse_args()
    if not select_named_watcher(parser, args) or not WORKTREE_ID.fullmatch(args.if_registry):
        parser.error("select the approved named watcher and its exact registry fingerprint")
    if args.fleet_parent_fd is not None or args.if_approval is not None:
        if not (args.watch and args.fleet_parent_fd is not None and WORKTREE_ID.fullmatch(args.if_approval or "")):
            parser.error("a supervised watcher requires its parent pipe and exact approval")
    os.umask(0o077)
    try:
        with current_worktree() as checkout:
            if checkout[0] != ROOT:
                raise ValueError("Start the named watcher from the ReasonBraid checkout.")
            with watcher_scope(args, checkout, registry_fingerprint=args.if_registry,
                               expected_approval=args.if_approval) as (job, _, approved):
                script, *options = job["ProgramArguments"][2:]
                command = [sys.executable, "-E", "-s", "-B", script]
                scope = ["--if-worktree", args.watcher_worktree, "--if-ownership-state", args.if_registry]
                environment = {**os.environ, **job["EnvironmentVariables"]}
                if args.watch:
                    command.extend((*options, *scope))
                    if args.fleet_parent_fd is not None:
                        command.extend(("--fleet-parent-fd", str(args.fleet_parent_fd)))
                    os.execve(command[0], command, environment)
                if args.health:
                    scope.extend(("--ownership-state-dir", args.watcher_ownership_state_dir))
                    report = watcher_health(command, approved, scope, args.watcher_worktree, environment)
                else:
                    report = {"verified": True}
                print(json.dumps(report, sort_keys=True))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
