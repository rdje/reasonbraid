#!/usr/bin/env python3
"""Reconcile the mailbox supervisor in the authorized macOS login domain."""

import argparse
from contextlib import contextmanager, nullcontext
import ctypes
import fcntl
import json
import os
from pathlib import Path
import plistlib
import pwd
import re
import stat
import subprocess
import sys
import time
from uuid import uuid4

from render_mailbox_launch_daemon import launch_daemon
from harness_private_store import Directory, ROOT, validate
from mailbox_host_ownership import open_ownership_store, require_named_ownership, worktree_fingerprints
from mailbox_worktree import current_worktree, require_ignored_paths, require_named_worktree
from supervise_mailboxes import add_compliance_options


WORKTREE_ID = re.compile(r"[0-9a-f]{64}")
NATIVE_NO_SERVICE = 113
RENAME_EXCL = 0x00000004


def registration_lock_name(store, label):
    name = f"login-{label}.lock"
    require_ignored_paths((ROOT, store.root), ROOT / store.directory.relative / name)
    require_named_ownership(store)
    return name


def registration_lock_active(store, label):
    name = registration_lock_name(store, label)
    try:
        fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=store.directory.fd)
    except FileNotFoundError:
        require_named_ownership(store)
        return False
    try:
        identity = validate(fd, store.directory.device, directory=False, private=True)
        try:
            fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            active = True
        else:
            active = False
        require_named_ownership(store)
        current = os.stat(name, dir_fd=store.directory.fd, follow_symlinks=False)
        if not os.path.samestat(identity, current):
            raise ValueError("The mailbox login registration lock changed.")
        return active
    finally:
        os.close(fd)


@contextmanager
def locked_registration(store, label):
    name = registration_lock_name(store, label)
    fd = os.open(name, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                 0o600, dir_fd=store.directory.fd)
    try:
        identity = validate(fd, store.directory.device, directory=False, private=True)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

        def recheck():
            require_named_ownership(store)
            current = os.stat(name, dir_fd=store.directory.fd, follow_symlinks=False)
            if not os.path.samestat(identity, current):
                raise ValueError("The mailbox login registration lock changed.")

        recheck()
        yield recheck
    finally:
        os.close(fd)


def rename_exclusive(directory, pending, name):
    rename = ctypes.CDLL(None, use_errno=True).renameatx_np
    rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(directory.fd, os.fsencode(pending), directory.fd, os.fsencode(name), RENAME_EXCL):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), name)


def publish_definition(directory, name, data, recheck):
    pending = f".{name}.{uuid4().hex}.pending"
    fd = os.open(pending, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                 0o600, dir_fd=directory.fd)
    original = None
    try:
        with os.fdopen(fd, "wb") as file:
            original = os.fstat(file.fileno())
            validate(file.fileno(), directory.device, directory=False, private=True)
            file.write(data)
            file.flush()
            os.fsync(file.fileno())
        recheck()
        if not os.path.samestat(original, os.stat(pending, dir_fd=directory.fd, follow_symlinks=False)):
            raise ValueError("The temporary mailbox login definition changed.")
        rename_exclusive(directory, pending, name)
        os.fsync(directory.fd)
    finally:
        try:
            current = os.stat(pending, dir_fd=directory.fd, follow_symlinks=False)
        except FileNotFoundError:
            pass
        else:
            if original is not None and os.path.samestat(original, current):
                os.unlink(pending, dir_fd=directory.fd)


def launchctl(*arguments):
    return subprocess.run(["/bin/launchctl", *arguments], stdin=subprocess.DEVNULL,
                          capture_output=True, text=True, timeout=15)


def registration_path(target):
    result = launchctl("print", target)
    if result.returncode == NATIVE_NO_SERVICE:
        return None
    if result.returncode != 0:
        raise ValueError(f"macOS could not inspect the login job (launchctl exit {result.returncode}).")
    paths = re.findall(r"^\tpath = (.+)$", result.stdout, re.MULTILINE)
    if len(paths) != 1 or not Path(paths[0]).is_absolute():
        raise ValueError("macOS did not report the login job's exact registration path.")
    return Path(paths[0])


def reconcile(job, native_directory, worktree, store, *, remove=False, require_job=None):
    label = job["Label"]
    name = f"{label}.plist"
    domain = f"gui/{os.geteuid()}"
    target = f"{domain}/{label}"
    registration = native_directory / name
    definition = plistlib.dumps(job)
    required_label = require_job["Label"] if require_job is not None else None
    if required_label == label:
        raise ValueError("The dispatcher and pressure monitor must use different labels.")
    prerequisite = locked_registration(store, required_label) if required_label is not None else nullcontext()
    if len(definition) > 65536:
        raise ValueError("The mailbox login definition exceeds its bounded registration size.")
    if launchctl("print", domain).returncode != 0:
        raise ValueError("The current login account's macOS launchd domain is unavailable.")
    if native_directory.resolve() != native_directory:
        raise ValueError("The native LaunchAgents directory must be its exact non-symlink path.")
    if not remove:
        parent = native_directory.parent.stat(follow_symlinks=False)
        if (not stat.S_ISDIR(parent.st_mode) or parent.st_uid != os.geteuid() or parent.st_mode & 0o022):
            raise ValueError("The native Library directory is not owned and protected.")
        native_directory.mkdir(mode=0o700, exist_ok=True)
    try:
        native_metadata = native_directory.stat(follow_symlinks=False)
    except FileNotFoundError:
        if remove and registration_path(target) is None:
            return "absent"
        raise
    fd = os.open(native_directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    with (Directory(fd, native_metadata.st_dev, "", private=False) as directory,
          prerequisite as check_required,
          locked_registration(store, label) as check_lock):

        def recheck():
            check_lock()
            require_named_worktree(*worktree)
            if not os.path.samestat(directory.check(), native_directory.stat(follow_symlinks=False)):
                raise ValueError("The native LaunchAgents directory changed during reconciliation.")
            if check_required is not None:
                check_required()
                required_name = f"{required_label}.plist"
                try:
                    same_definition = directory.read_file(required_name) == plistlib.dumps(require_job)
                except FileNotFoundError:
                    same_definition = False
                if (not same_definition
                        or registration_path(f"{domain}/{required_label}") != native_directory / required_name):
                    raise ValueError("The dispatcher requires its matching registered pressure monitor.")

        def require_definition():
            if directory.read_file(name) != definition:
                raise ValueError("A different login definition already uses this worktree's label.")

        recheck()
        try:
            require_definition()
            registered = True
        except FileNotFoundError:
            registered = False
        loaded = registration_path(target)
        if loaded is not None and (loaded != registration or not registered):
            raise ValueError("A different native registration already uses this worktree's label.")

        if remove:
            if not registered:
                return "absent"
            recheck()
            require_definition()
            if loaded is not None:
                result = launchctl("bootout", target)
                deadline = time.monotonic() + 15
                while registration_path(target) is not None:
                    if time.monotonic() >= deadline:
                        raise ValueError(f"macOS retained the login job (launchctl exit {result.returncode}).")
                    time.sleep(0.1)
            recheck()
            require_definition()
            os.unlink(name, dir_fd=directory.fd)
            os.fsync(directory.fd)
            return "removed"
        if loaded is not None:
            return "present"
        if not registered:
            publish_definition(directory, name, definition, recheck)
        recheck()
        require_definition()
        result = launchctl("bootstrap", domain, str(registration))
        if registration_path(target) != registration:
            raise ValueError(f"macOS did not load the saved login definition (launchctl exit {result.returncode}).")
        return "loaded"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--catalog", help="existing worktree-relative mailbox catalog")
    source.add_argument("--saved-state-dir", help="private worktree-relative CLI store")
    parser.add_argument("--report-file", required=True, help="private worktree-relative host report")
    parser.add_argument("--ownership-state-dir", required=True, help="private ReasonBraid host registry")
    parser.add_argument("--if-worktree", required=True, help="authorized worktree fingerprint")
    parser.add_argument("--remove", action="store_true", help="remove the exact matching login registration")
    add_compliance_options(parser)
    args = parser.parse_args()
    if sys.platform != "darwin" or os.geteuid() == 0:
        parser.error("run in the authorized non-root macOS login account")
    if not WORKTREE_ID.fullmatch(args.if_worktree):
        parser.error("--if-worktree requires the exact worktree fingerprint")
    os.umask(0o077)
    native_directory = Path(pwd.getpwuid(os.geteuid()).pw_dir) / "Library" / "LaunchAgents"
    try:
        with (current_worktree() as worktree,
              open_ownership_store(args.ownership_state_dir) as store):
            if worktree_fingerprints(worktree, store.volume)[0] != args.if_worktree:
                raise ValueError("The current worktree does not match the authorized fingerprint.")
            job = launch_daemon(args.catalog, args.report_file, worktree=worktree,
                                saved_state_dir=args.saved_state_dir, ownership_state_dir=args.ownership_state_dir,
                                compliance_state_dir=args.compliance_state_dir, reserve_reminders=args.reserve_reminders,
                                send_reminders=args.send_reminders)
            job.pop("UserName")
            job["ProgramArguments"].extend(("--if-worktree", args.if_worktree))
            state = reconcile(job, native_directory, worktree, store, remove=args.remove)
            print(json.dumps({"state": state, "label": job["Label"]}))
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
