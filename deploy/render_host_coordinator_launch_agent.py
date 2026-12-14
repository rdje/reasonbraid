#!/usr/bin/env python3
"""Render a macOS login job for the host pressure monitor or mailbox dispatcher."""

import argparse
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys

from coordinate_host import (DATABASE, DEFAULT_HOST_USED_PERCENT, PRESSURE_WRITER_LOCK, STATE_DIRECTORY,
                             enrolled_role, positive_integer, require_memory_cap)
from coordinate_host_mailbox import (DISPATCH_STATUS, DISPATCH_WRITER_LOCK, add_recipient_scope_options, binding_digest,
                                     pinned_mailbox, pinned_recipient)
from harness_private_store import Directory, ROOT
from mailbox_host_ownership import open_ownership_store
from mailbox_worktree import local_path, require_ignored_paths


LABEL = "org.reasonbraid.host-coordinator"
DISPATCH_LABEL = f"{LABEL}.mailbox"


def dispatcher_paths(mailbox, *, for_removal):
    registry = None
    if for_removal:
        # Removal compares the reconstructed definition with the protected installed plist.
        executable = local_path(mailbox.rb_path).relative_to(ROOT).as_posix()
        if mailbox.ownership_state_dir is not None:
            registry = local_path(mailbox.ownership_state_dir).relative_to(ROOT).as_posix()
        return executable, registry

    with pinned_mailbox(mailbox, "macOS dispatcher configuration") as (executable, coordinator, _, recheck):
        if mailbox.recipient_mailbox is not None:
            with pinned_recipient(mailbox, coordinator, "macOS dispatcher configuration") as (_, _, _, verify):
                verify()
        if mailbox.ownership_state_dir is not None:
            with open_ownership_store(mailbox.ownership_state_dir, identify_volume=False) as store:
                registry = store.directory.relative
        recheck()
        return executable.relative_to(ROOT).as_posix(), registry


def dispatcher_options(mailbox, *, for_removal=False):
    executable, registry = dispatcher_paths(mailbox, for_removal=for_removal)
    options = ["--rb-path", executable, "--mailbox", mailbox.mailbox,
               "--mailbox-state-dir", mailbox.mailbox_state_dir, "--binding", mailbox.binding]
    for role in mailbox.allow_role:
        options.extend(("--allow-role", role))
    if mailbox.recipient_mailbox is not None:
        options.extend((f"--recipient-mailbox={mailbox.recipient_mailbox}",
                        f"--recipient-state-dir={mailbox.recipient_state_dir}",
                        f"--recipient-binding={mailbox.recipient_binding}"))
    if registry is not None:
        options.append(f"--ownership-state-dir={registry}")
    if getattr(mailbox, "automatic_peer_launch", False):
        options.append("--automatic-peer-launch")
    return options


def launch_agent(state_directory, max_used_percent, label, *, mailbox=None, for_removal=False):
    if os.geteuid() == 0:
        raise ValueError("Render the coordinator job as the checkout owner.")
    if not re.fullmatch(re.escape(LABEL) + r"(?:\.[A-Za-z0-9-]+)*", label):
        raise ValueError(f"The coordinator launchd label must use the {LABEL} prefix.")
    require_memory_cap(max_used_percent)
    path = local_path(state_directory)
    state_files = (DATABASE, PRESSURE_WRITER_LOCK) if mailbox is None else (
        DATABASE, DISPATCH_WRITER_LOCK, DISPATCH_STATUS)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path, *(path / name for name in state_files))
        state = path.relative_to(ROOT).as_posix()
        with root.walk(state, private=True) as directory:
            if not directory.still_named_by(root):
                raise ValueError("The coordinator directory changed while rendering its startup job.")
    if mailbox is None:
        command = [str(ROOT / "deploy/coordinate_host.py"), "--state-dir", state, "pressure", "--watch"]
    else:
        command = [str(ROOT / "deploy/coordinate_host_mailbox.py"), "--state-dir", state, "--watch",
                   *dispatcher_options(mailbox, for_removal=for_removal)]
    return {
        "Label": label,
        "ProgramArguments": [str(Path(sys.executable).absolute()), "-B", *command,
                             "--max-used-percent", str(max_used_percent)],
        "WorkingDirectory": str(ROOT),
        "RunAtLoad": True,
        "KeepAlive": True,
        "ThrottleInterval": 5,
    }


def add_dispatcher_options(parser):
    parser.add_argument("--dispatcher", action="store_true", help="select the mailbox dispatcher login job")
    parser.add_argument("--mailbox", help="saved coordinator mailbox name")
    parser.add_argument("--mailbox-state-dir", help="private checkout-relative saved CLI state")
    parser.add_argument("--binding", type=binding_digest, help="exact verified coordinator mailbox binding")
    parser.add_argument("--allow-role", action="append", type=enrolled_role, help="canonical allowed peer role, repeatable")
    parser.add_argument("--rb-path", help="checkout-relative rb executable, default target/debug/rb")
    add_recipient_scope_options(parser)
    parser.add_argument("--ownership-state-dir", help="private host ownership registry relative to the checkout")
    parser.add_argument("--automatic-peer-launch", action="store_true", help="prepare peer launch offers with grants")


def select_mailbox(parser, args):
    fields = (args.mailbox, args.mailbox_state_dir, args.binding, args.allow_role)
    recipient_fields = (args.recipient_mailbox, args.recipient_state_dir, args.recipient_binding)
    has_recipient_options = any(field is not None for field in recipient_fields)
    if args.dispatcher:
        if not all(fields):
            parser.error("--dispatcher requires --mailbox, --mailbox-state-dir, --binding and --allow-role")
        if has_recipient_options and not all(recipient_fields):
            parser.error("wake inspection requires --recipient-mailbox, --recipient-state-dir and --recipient-binding")
        if args.rb_path is None:
            args.rb_path = "target/debug/rb"
    elif any((*fields, args.rb_path, args.automatic_peer_launch)) or has_recipient_options or args.ownership_state_dir is not None:
        parser.error("mailbox options require --dispatcher")
    return args if args.dispatcher else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", default=STATE_DIRECTORY, help="private coordinator directory relative to the checkout")
    parser.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT)
    parser.add_argument("--label")
    add_dispatcher_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The host coordinator login job requires macOS launchd.")
    mailbox = select_mailbox(parser, args)
    label = args.label if args.label is not None else (DISPATCH_LABEL if args.dispatcher else LABEL)
    try:
        plistlib.dump(launch_agent(args.state_dir, args.max_used_percent, label, mailbox=mailbox), sys.stdout.buffer)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
