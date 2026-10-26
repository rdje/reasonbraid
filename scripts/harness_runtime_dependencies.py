#!/usr/bin/env python3
"""Bounded public runtime queries for the fixed operator guest profile.

Installed OS/toolchain binaries and libraries are necessary read-only external
inputs. This assumes the operator trusts their OS/toolchain administrators; it
never certifies a VM workload, private image, inference endpoint or adapter.
"""

import json
import math
import os
from pathlib import Path
import selectors
import shutil
import stat
import subprocess
import sys
import time
import uuid

import harness_private_store as store
from harness_runtime_profile import QualifiedProfile, metadata_stamp
from harness_owned_child import available, kill_and_reap

MAX_OUTPUT = 16384
QEMU_VERSION = "11.1.1"
CURL_VERSION = "8.7.1"
PROVIDER_CURL_VERSION = "8.22.0"


def admitted(deadline, cancel):
    if (type(deadline) not in (int, float) or not math.isfinite(deadline)
            or time.monotonic() >= deadline):
        raise store.Refused("public command deadline refused")
    if cancel is not None:
        if not callable(getattr(cancel, "is_set", None)):
            raise store.Refused("public command cancellation signal refused")
        if cancel.is_set():
            raise store.Refused("public command cancelled")


class PublicCommandCleanupPending(RuntimeError):
    """Retain exact child/work/pipes until the caller consumes owned cleanup.

    Catch inside the work scope. Retrying cleanup never retries the command.
    This is no success receipt or guarantee against escaped descendants.
    """

    def __init__(self, child, work):
        super().__init__("public command cleanup remains owned")
        self.child, self.work = child, work
        self._finished = False

    def _close_pipes(self):
        self.child.stdout.close()
        self.child.stderr.close()

    def finish_cleanup(self):
        """Exclusive original-child cleanup, idempotent after confirmed success.

        Never signal after reaping. Unreaped failure/interruption raises this
        same owner again; reaped group uncertainty closes pipes and refuses.
        The caller keeps work alive until this operation has resolved.
        """
        if self._finished:
            return
        if self.child.returncode is not None:
            self._close_pipes()
            raise store.Refused("public cleanup cannot retry after unconfirmed reaping")
        try:
            kill_and_reap(self.child)
        except BaseException:
            if self.child.returncode is None:
                raise self from None
            self._close_pipes()
            raise
        if self.child.returncode is None:
            raise self
        self._close_pipes()
        self._finished = True

    def finish_before_unwind(self):
        """Keep the caller's live scopes through cleanup failure/interruption.

        Return only after confirmed cleanup; reaped uncertainty still refuses.
        This synchronous operation never retries a command or infers a refund.
        """
        while True:
            try:
                self.finish_cleanup()
            except BaseException:
                if self.child.returncode is not None:
                    raise
                try:
                    time.sleep(0.05)
                except BaseException:
                    pass
            else:
                return


def bounded_command(arguments, work, *, deadline, cancel=None, maximum=MAX_OUTPUT):
    """Trusted public commands only; cap combined pipes before retaining bytes.

    PublicCommandCleanupPending retains an unreaped child and open pipes. Catch
    it inside the work context and finish cleanup before closing that context.
    """
    if (not isinstance(arguments, list) or not arguments
            or any(not isinstance(arg, str) or "\0" in arg for arg in arguments)
            or type(maximum) is not int or not 0 < maximum <= MAX_OUTPUT):
        raise store.Refused("bounded public command required")
    admitted(deadline, cancel)
    available()
    work.check()
    if not work.private:
        raise store.Refused("private command home required")
    path = store.ROOT / work.relative
    environment = {"PATH": os.defpath, "LANG": "C", "HOME": str(path), "TMPDIR": str(path)}
    try:
        child = subprocess.Popen(arguments, cwd=path, env=environment, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 start_new_session=True)
    except OSError as error:
        raise store.Refused("public command unavailable") from error
    output, total = {"stdout": bytearray(), "stderr": bytearray()}, 0
    try:
        with selectors.DefaultSelector() as selector:
            for name in output:
                pipe = getattr(child, name)
                os.set_blocking(pipe.fileno(), False)
                selector.register(pipe, selectors.EVENT_READ, name)
            while selector.get_map():
                admitted(deadline, cancel)
                events = selector.select(min(0.05, max(0, deadline - time.monotonic())))
                for key, _ in events:
                    data = os.read(key.fd, min(4096, maximum - total + 1))
                    if not data:
                        selector.unregister(key.fileobj)
                        continue
                    if total + len(data) > maximum:
                        raise store.Refused("public command output refused")
                    output[key.data].extend(data)
                    total += len(data)
            admitted(deadline, cancel)
    finally:
        try:
            kill_and_reap(child)
        except BaseException:
            if child.returncode is None:
                raise PublicCommandCleanupPending(child, work) from None
            raise
        finally:
            if child.returncode is not None:
                child.stdout.close()
                child.stderr.close()
    if child.returncode != 0:
        raise store.Refused("public command failed")
    return bytes(output["stdout"]), bytes(output["stderr"])


def diagnostic_command(arguments, work, *, deadline, cancel=None, maximum=MAX_OUTPUT):
    """Keep diagnostic work alive through cleanup, without retrying a command.

    Cleanup uncertainty always refuses qualification, even after late cleanup
    succeeds. While unreaped, interruption cannot unwind the caller's work scope.
    Responsive workers can use bounded_command and retain its explicit pending
    owner themselves; this wrapper is for synchronous public diagnostics.
    """
    try:
        return bounded_command(arguments, work, deadline=deadline, cancel=cancel, maximum=maximum)
    except PublicCommandCleanupPending as pending:
        pending.finish_before_unwind()
        raise store.Refused("public diagnostic had uncertain cleanup") from None


class Executable:
    """Held metadata snapshot of an operator-trusted installed public tool."""

    def __init__(self, name):
        if name not in ("qemu-system-aarch64", "curl", "provider-curl", "worker-python"):
            raise store.Refused("fixed public runtime required")
        # The earlier OS query role remains fixed. Provider TLS uses a distinct
        # operator-trusted PATH curl role and measures its exact version/backend.
        # Worker compatibility queries use only the current interpreter, whose
        # installed binary/libraries are read-only trusted toolchain inputs.
        candidate = (sys.executable if name == "worker-python" else
                     shutil.which("curl" if name == "provider-curl" else name,
                                  path=os.defpath if name == "curl" else None))
        if not candidate:
            raise store.Refused("required public runtime missing")
        self.path = Path(candidate).resolve(strict=True)
        # Public installed binaries may live beneath Homebrew's Git-backed
        # installation prefix. Query their public interface from private local
        # cwd/HOME/TMP; never inspect source/build or mutate that installation.
        self.fd = os.open(self.path, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC)
        try:
            metadata = os.fstat(self.fd)
            if (not stat.S_ISREG(metadata.st_mode) or metadata.st_uid not in (0, os.geteuid())
                    or metadata.st_mode & 0o022 or not metadata.st_mode & 0o111
                    or not 0 < metadata.st_size <= 128 * 1024 * 1024):
                raise store.Refused("owned non-writable public executable required")
            store.no_extended_acl(self.fd)
            self.stamp = metadata_stamp(metadata)
            self.check()
        except BaseException:
            self.close()
            raise

    def check(self):
        if self.fd < 0:
            raise store.Refused("closed public executable")
        held, named = os.fstat(self.fd), os.stat(self.path, follow_symlinks=False)
        if (metadata_stamp(held) != self.stamp or metadata_stamp(named) != self.stamp
                or not stat.S_ISREG(named.st_mode)):
            raise store.Refused("public executable changed")
        store.no_extended_acl(self.fd)

    def query(self, arguments, work, *, deadline, cancel=None):
        self.check()
        stdout, stderr = diagnostic_command([str(self.path), *arguments], work,
                                         deadline=deadline, cancel=cancel)
        self.check()
        # Raw public output stays bounded in memory and is never emitted as a
        # host diagnostic. Callers publish only typed observations/hashes.
        if stderr:
            raise store.Refused("unexpected public runtime diagnostic")
        return stdout

    def close(self):
        if self.fd >= 0:
            os.close(self.fd)
            self.fd = -1

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()


def qualify(profile, *, deadline, cancel=None):
    admitted(deadline, cancel)
    profile.check()
    name = "dependency-" + uuid.uuid4().hex
    with profile.attempts.walk(name, create=True, private=True) as work:
        with Executable("qemu-system-aarch64") as qemu, Executable("curl") as curl:
            qemu_version = qemu.query(["-no-user-config", "--version"], work,
                                      deadline=deadline, cancel=cancel)
            curl_version = curl.query(["-q", "--version"], work, deadline=deadline, cancel=cancel)
            if (qemu_version.split(b"\n", 1)[0] != b"QEMU emulator version " + QEMU_VERSION.encode()
                    or not curl_version.startswith(b"curl " + CURL_VERSION.encode() + b" ")):
                raise store.Refused("fixed public runtime version required")
            accelerators = qemu.query(["-no-user-config", "-accel", "help"], work,
                                      deadline=deadline, cancel=cancel)
            backends = qemu.query(["-no-user-config", "-machine", "virt", "-chardev", "help"], work,
                                  deadline=deadline, cancel=cancel)
            machine = qemu.query(["-no-user-config", "-machine", "virt,help"], work,
                                 deadline=deadline, cancel=cancel)
            if (b"hvf" not in [line.strip() for line in accelerators.splitlines()]
                    or b"pipe" not in [line.strip() for line in backends.splitlines()]
                    or b"secure" not in machine or b"virtualization" not in machine):
                raise store.Refused("fixed public runtime capability required")
            profile.check()
            receipt = {"version": 1, "profile": profile.receipt()["profile"],
                       "state": "public-runtime-queries-qualified", "launch_qualified": False,
                       "qemu_version": QEMU_VERSION, "curl_version": CURL_VERSION,
                       "hvf_advertised": True, "pipe_advertised": True, "public_queries": 5,
                       "vm_workload_starts": 0, "provider_requests": 0,
                       "external_input_scope": "read-only installed OS/toolchain binaries and libraries",
                       "evidence": work.relative}
            work.create_file("receipt.json", json.dumps(receipt, sort_keys=True).encode())
            return receipt


def main():
    if len(sys.argv) != 2:
        print("one operator-selected repository-relative profile required", file=sys.stderr)
        return 2
    try:
        with QualifiedProfile(sys.argv[1]) as profile:
            receipt = qualify(profile, deadline=time.monotonic() + 10)
        print(json.dumps(receipt, sort_keys=True))
        return 0
    except (store.Refused, OSError):
        print("public runtime dependency qualification refused", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
