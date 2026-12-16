"""Descriptor-held private storage for the trusted host harness sidecar.

This is not a launcher or a guarantee against privileged/authorized host writers.
Paths derive from this repository at runtime; guest content never chooses them.
"""

from contextlib import contextmanager
import ctypes
import errno
from functools import cache
import os
from pathlib import Path
import re
import stat
import sys

ROOT = Path(__file__).resolve().parents[1]
NAME = re.compile(r"[A-Za-z0-9_.-]{1,255}")
MAX_BYTES = 2 * 1024 * 1024


class Refused(ValueError):
    """Fixed storage refusal without file content or OS diagnostic disclosure."""


def component(name):
    if (not isinstance(name, str) or not NAME.fullmatch(name)
            or name in (".", "..", ".git")):
        raise Refused("safe single path component required")
    return name


def size_limit(value):
    if type(value) is not int or not 0 < value <= MAX_BYTES:
        raise Refused("finite bounded private file required")
    return value


@cache
def _darwin_acl_library():
    """Resolve native functions once; each check still reads the current ACL."""
    library = ctypes.CDLL(None, use_errno=True)
    library.acl_get_fd.argtypes = [ctypes.c_int]
    library.acl_get_fd.restype = ctypes.c_void_p
    library.acl_free.argtypes = [ctypes.c_void_p]
    library.acl_free.restype = ctypes.c_int
    return library


def no_extended_acl(fd):
    if sys.platform == "linux":
        # Linux POSIX ACL named-user/group grants are bounded by the mask in
        # the group mode bits; private objects require that entire class zero.
        return
    if sys.platform != "darwin":
        raise Refused("private storage platform unqualified")
    try:
        library = _darwin_acl_library()
        ctypes.set_errno(0)
        acl = library.acl_get_fd(fd)
        error = ctypes.get_errno()
        if not acl:
            if error == errno.ENOENT:
                return
            raise Refused("native ACL check unavailable")
        if library.acl_free(acl) != 0:
            raise Refused("native ACL release failed")
        raise Refused("extended ACL refused")
    except (AttributeError, OSError) as error:
        raise Refused("native ACL check unavailable") from error


def validate(fd, device, *, directory, private):
    metadata = os.fstat(fd)
    expected = stat.S_ISDIR if directory else stat.S_ISREG
    if (not expected(metadata.st_mode) or metadata.st_dev != device
            or metadata.st_uid != os.geteuid()):
        raise Refused("owned same-volume object required")
    if metadata.st_mode & (0o077 if private else 0o022):
        raise Refused("private or non-writable permission class required")
    if not directory and metadata.st_nlink != 1:
        raise Refused("single-link regular file required")
    no_extended_acl(fd)
    return metadata


def no_nested_git(fd, relative):
    if relative:
        try:
            os.stat(".git", dir_fd=fd, follow_symlinks=False)
        except FileNotFoundError:
            pass
        else:
            raise Refused("nested Git repository is read-only")


class Directory:
    """An owned directory descriptor; subsequent operations never re-open its path."""

    def __init__(self, fd, device, relative, *, private):
        self.fd = fd
        self.device = device
        self.relative = relative
        self.private = private
        try:
            validate(fd, device, directory=True, private=private)
            no_nested_git(fd, relative)
        except BaseException:
            os.close(fd)
            self.fd = -1
            raise

    @classmethod
    def root(cls, root=None):
        if sys.platform not in ("darwin", "linux"):
            raise Refused("private storage platform unqualified")
        root = ROOT if root is None else Path(root)
        if root != ROOT:
            try:
                relative = root.relative_to(ROOT)
            except ValueError as error:
                raise Refused("repository-local root required") from error
            with cls.root() as anchor:
                return anchor.walk(relative.as_posix())
        fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
        return cls(fd, os.fstat(fd).st_dev, "", private=False)

    def close(self):
        fd, self.fd = self.fd, -1
        if fd >= 0:
            os.close(fd)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

    def check(self):
        if self.fd < 0:
            raise Refused("closed private store")
        metadata = validate(self.fd, self.device, directory=True, private=self.private)
        no_nested_git(self.fd, self.relative)
        return metadata

    def walk(self, relative, *, create=False, private=False):
        if not isinstance(relative, str) or not relative:
            raise Refused("repository-relative components required")
        parts = [component(part) for part in relative.split("/")]
        current = self
        owned = None
        try:
            for index, name in enumerate(parts):
                current.check()
                if create:
                    try:
                        os.mkdir(name, mode=0o700, dir_fd=current.fd)
                    except FileExistsError:
                        pass  # never chmod or repair an existing operator object
                fd = os.open(name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC,
                             dir_fd=current.fd)
                child = Directory(fd, self.device,
                                  "/".join(filter(None, (current.relative, name))),
                                  private=private if index == len(parts) - 1 else False)
                if owned is not None:
                    owned.close()
                current = owned = child
            owned = None  # transfer the final descriptor to the caller
            return current
        finally:
            if owned is not None:
                owned.close()

    def still_named_by(self, root):
        self.check()
        prefix = root.relative + "/" if root.relative else ""
        if not self.relative.startswith(prefix):
            return False
        relative = self.relative[len(prefix):]
        if not relative:
            return (os.fstat(root.fd).st_dev, os.fstat(root.fd).st_ino) == (
                os.fstat(self.fd).st_dev, os.fstat(self.fd).st_ino)
        try:
            with root.walk(relative, private=self.private) as named:
                original, current = os.fstat(self.fd), os.fstat(named.fd)
                return (original.st_dev, original.st_ino) == (current.st_dev, current.st_ino)
        except (Refused, OSError):
            return False

    def create_file(self, name, data, *, maximum=65536):
        component(name)
        size_limit(maximum)
        if not isinstance(data, bytes) or len(data) > maximum:
            raise Refused("bounded private bytes required")
        if not self.private:
            raise Refused("private directory required before bytes")
        self.check()
        fd = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                     0o600, dir_fd=self.fd)
        try:
            # Restore owner bits even with a restrictive umask, using the
            # exclusively created descriptor, and refuse inherited ACLs first.
            os.fchmod(fd, 0o600)
            validate(fd, self.device, directory=False, private=True)
            with os.fdopen(fd, "wb", closefd=False) as file:
                file.write(data)
                file.flush()
                os.fsync(fd)
            os.fsync(self.fd)
        finally:
            os.close(fd)
        # On failure an exclusively created empty/partial artifact is retained;
        # no replaceable pathname is deleted and no unsafe ACL is silently edited.

    @contextmanager
    def _reader(self, name, *, maximum=65536, private=True):
        """Internal descriptor scope; callers must bound every read themselves."""
        component(name)
        size_limit(maximum)
        self.check()
        fd = os.open(name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC,
                     dir_fd=self.fd)
        try:
            metadata = validate(fd, self.device, directory=False, private=private)
            if metadata.st_size > maximum:
                raise Refused("private file size refused")
            with os.fdopen(fd, "rb", closefd=False) as file:
                yield file
            after = validate(fd, self.device, directory=False, private=private)
            if ((metadata.st_size, metadata.st_mtime_ns, metadata.st_ctime_ns)
                    != (after.st_size, after.st_mtime_ns, after.st_ctime_ns)):
                raise Refused("private file changed during read")
        finally:
            os.close(fd)

    def read_file(self, name, *, maximum=65536):
        with self._reader(name, maximum=maximum) as file:
            data = file.read(maximum + 1)
            if len(data) > maximum:
                raise Refused("private file size refused")
            return data
