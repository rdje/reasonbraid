#!/usr/bin/env python3
"""Read-only protected profile/asset qualification, never workload launch.

The profile is selected by the trusted host operator. It is not a peer request,
provider endpoint/credential or claim that the runtime is ready to launch.
"""

from contextlib import ExitStack
import hashlib
import json
import math
import os
import platform
import stat
import sys
import time

from harness_guest_assets import ASSETS, PROFILE_ID
import harness_private_store as store

MAX_PROFILE_BYTES = 4096
MAX_ASSET_BYTES = 256 * 1024 * 1024
CHUNK_BYTES = 65536


def _preparation_guard(deadline, cancel):
    """Optional cooperative work cut, never a lease on metadata/cleanup."""
    if (deadline is not None and
            (type(deadline) not in (int, float) or not math.isfinite(deadline)
             or time.monotonic() >= deadline)):
        raise store.Refused("profile preparation expired or invalid")
    if cancel is not None and (not callable(cancel) or cancel()):
        raise store.Refused("profile preparation cancelled or invalid")


def supported_host():
    return sys.platform == "darwin" and platform.machine() == "arm64"


def relative_path(value):
    if not isinstance(value, str) or not 0 < len(value) <= 1024:
        raise store.Refused("bounded repository-relative path required")
    parts = value.split("/")
    if len(parts) > 16:
        raise store.Refused("bounded path depth required")
    for part in parts:
        store.component(part)
    return value


def strict_profile(data):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result:
                raise store.Refused("duplicate profile field refused")
            result[key] = value
        return result

    def nonfinite(_):
        raise store.Refused("nonfinite profile value refused")

    try:
        value = json.loads(data.decode("utf-8"), object_pairs_hook=pairs, parse_constant=nonfinite)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise store.Refused("invalid bounded profile refused") from error
    if (not isinstance(value, dict) or set(value) != {"version", "profile", "assets", "attempts"}
            or type(value["version"]) is not int or value["version"] != 1
            or value["profile"] != PROFILE_ID):
        raise store.Refused("fixed qualified profile required")
    assets, attempts = relative_path(value["assets"]), relative_path(value["attempts"])
    if (assets == attempts or assets.startswith(attempts + "/")
            or attempts.startswith(assets + "/")):
        raise store.Refused("separate assets and attempts required")
    return value


def metadata_stamp(metadata):
    return (metadata.st_dev, metadata.st_ino, metadata.st_size,
            metadata.st_mtime_ns, metadata.st_ctime_ns)


class PinnedAsset:
    """Read-only asset descriptor kept open from verification through its consumer."""

    def __init__(self, directory, name, expected, *, deadline=None, cancel=None):
        _preparation_guard(deadline, cancel)
        store.component(name)
        size, digest = expected
        if (type(size) is not int or not 0 < size <= MAX_ASSET_BYTES
                or not isinstance(digest, str) or len(digest) != 64
                or any(character not in "0123456789abcdef" for character in digest)):
            raise store.Refused("finite publisher pin required")
        directory.check()
        self.fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                          dir_fd=directory.fd)
        self.device = directory.device
        self.name, self.size, self.digest = name, size, digest
        try:
            before = store.validate(self.fd, self.device, directory=False, private=False)
            if before.st_size != size:
                raise store.Refused("publisher asset size refused")
            hasher, count = hashlib.sha256(), 0
            while count < size:
                _preparation_guard(deadline, cancel)
                data = os.read(self.fd, min(CHUNK_BYTES, size - count))
                _preparation_guard(deadline, cancel)
                if not data:
                    raise store.Refused("publisher asset truncated")
                count += len(data)
                hasher.update(data)
            _preparation_guard(deadline, cancel)
            if os.read(self.fd, 1):
                raise store.Refused("publisher asset grew")
            after = store.validate(self.fd, self.device, directory=False, private=False)
            if metadata_stamp(before) != metadata_stamp(after):
                raise store.Refused("publisher asset changed during verification")
            if hasher.hexdigest() != digest:
                raise store.Refused("publisher asset digest refused")
            self.stamp = metadata_stamp(after)
            os.lseek(self.fd, 0, os.SEEK_SET)
            _preparation_guard(deadline, cancel)
        except BaseException:
            self.close()
            raise

    def check(self):
        if self.fd < 0:
            raise store.Refused("closed publisher asset")
        current = store.validate(self.fd, self.device, directory=False, private=False)
        if metadata_stamp(current) != self.stamp:
            raise store.Refused("publisher asset changed after verification")

    def close(self):
        fd, self.fd = self.fd, -1
        if fd >= 0:
            os.close(fd)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()


class QualifiedProfile:
    """Original protected profile/asset descriptors, not a VM or spending lease."""

    def __init__(self, profile_path, *, deadline=None, cancel=None):
        self.stack = ExitStack()
        self.closed = False
        self.profile_fd = -1
        try:
            # Refuse unsupported hosts before reading even an operator profile.
            if not supported_host():
                raise store.Refused("host profile unqualified")
            _preparation_guard(deadline, cancel)
            relative_path(profile_path)
            parent, separator, filename = profile_path.rpartition("/")
            if not separator:
                raise store.Refused("protected profile directory required")
            self.root = self.stack.enter_context(store.Directory.root())
            profile_directory = self.stack.enter_context(self.root.walk(parent, private=True))
            self.profile_directory, self.profile_name = profile_directory, filename
            self.profile_fd = os.open(filename, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW
                                      | os.O_CLOEXEC, dir_fd=profile_directory.fd)
            self.stack.callback(self._close_profile)
            before = store.validate(self.profile_fd, profile_directory.device,
                                    directory=False, private=True)
            if not 1 <= before.st_size <= MAX_PROFILE_BYTES:
                raise store.Refused('bounded private runtime profile required')
            self.profile_stamp = metadata_stamp(before)
            data = os.pread(self.profile_fd, MAX_PROFILE_BYTES+1, 0)
            if len(data) != before.st_size:
                raise store.Refused('runtime profile extent changed')
            _preparation_guard(deadline, cancel)
            self._check_profile()
            value = strict_profile(data)
            self.assets_directory = self.stack.enter_context(
                self.root.walk(value["assets"], private=True))
            self.attempts = self.stack.enter_context(self.root.walk(value["attempts"], private=True))
            self.assets = {name: self.stack.enter_context(PinnedAsset(
                               self.assets_directory, name, pin, deadline=deadline, cancel=cancel))
                           for name, pin in ASSETS.items()}
            self.check()
            _preparation_guard(deadline, cancel)
        except BaseException:
            self.close()
            raise

    def check(self):
        if self.closed:
            raise store.Refused("closed runtime profile")
        for directory in (self.profile_directory, self.assets_directory, self.attempts):
            if not directory.still_named_by(self.root):
                raise store.Refused("runtime directory name changed")
        self._check_profile()
        for asset in self.assets.values():
            asset.check()

    def _check_profile(self):
        held = store.validate(self.profile_fd, self.profile_directory.device,
                              directory=False, private=True)
        named = os.stat(self.profile_name, dir_fd=self.profile_directory.fd,
                        follow_symlinks=False)
        if (metadata_stamp(held) != self.profile_stamp
                or metadata_stamp(named) != self.profile_stamp
                or not stat.S_ISREG(named.st_mode)):
            raise store.Refused('held/named runtime profile changed')

    def _close_profile(self):
        fd, self.profile_fd = self.profile_fd, -1
        if fd >= 0:
            os.close(fd)

    def receipt(self):
        self.check()
        return {"version": 1, "profile": PROFILE_ID, "state": "protected-assets-qualified",
                "launch_qualified": False, "runtime_dependencies_qualified": False,
                "vm_starts": 0, "provider_requests": 0,
                "assets": [{"name": a.name, "bytes": a.size, "sha256": a.digest}
                           for a in self.assets.values()]}

    def close(self):
        if not self.closed:
            self.stack.close()
            self.closed = True

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()


def main():
    if len(sys.argv) != 2:
        print("one operator-selected repository-relative profile required", file=sys.stderr)
        return 2
    try:
        with QualifiedProfile(sys.argv[1]) as profile:
            print(json.dumps(profile.receipt(), sort_keys=True))
        return 0
    except (store.Refused, OSError):
        # No paths, file content, credentials or raw OS diagnostics are emitted.
        print("protected runtime profile refused", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
