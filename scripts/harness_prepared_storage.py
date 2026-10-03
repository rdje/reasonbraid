"""Bounded private streaming files for trusted image preparation.

A serial trusted producer reserves each file's maximum logical length before
creation. Physical blocks/filesystem metadata are observed separately, never a
claimed physical volume ceiling. Failures retain exclusive partial evidence.
"""

from contextlib import contextmanager
import os

import harness_private_store as store
from harness_runtime_profile import metadata_stamp

MAX_FILE = 1024 * 1024 * 1024
MAX_TOTAL = 2 * MAX_FILE
MAX_FILES = 16
MAX_CHUNK = 256 * 1024


def positive_integer(value, maximum):
    return type(value) is int and 0 < value <= maximum


class PreparedFiles:
    """Serial reservations owned by one trusted preparation worker.

    No reservation is refunded, including failed/existing-name creation. This
    deliberately keeps admitted partial/unknown state within the same envelope.
    The caller owns the held directory lifetime; no path is unlinked/replaced.
    """

    def __init__(self, directory, *, maximum_logical_bytes, maximum_files):
        if (not isinstance(directory, store.Directory) or not directory.private
                or not positive_integer(maximum_logical_bytes, MAX_TOTAL)
                or not positive_integer(maximum_files, MAX_FILES)):
            raise store.Refused("bounded private prepared storage required")
        directory.check()
        self.directory = directory
        self.maximum_logical_bytes, self.maximum_files = maximum_logical_bytes, maximum_files
        self.reserved, self.entries = 0, {}

    @contextmanager
    def file(self, name, *, maximum):
        store.component(name)
        if (not positive_integer(maximum, MAX_FILE) or name in self.entries
                or len(self.entries) >= self.maximum_files
                or self.reserved + maximum > self.maximum_logical_bytes):
            raise store.Refused("prepared output reservation refused")
        self.directory.check()
        entry = {"name": name, "maximum_logical_bytes": maximum, "known_written_bytes": 0,
                 "logical_bytes": None, "allocated_file_blocks_bytes": None, "state": "reserved"}
        self.entries[name] = entry
        self.reserved += maximum
        fd, writer = None, None
        try:
            fd = os.open(name, os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC,
                         0o600, dir_fd=self.directory.fd)
            os.fchmod(fd, 0o600)
            metadata = store.validate(fd, self.directory.device, directory=False, private=True)
            if metadata.st_size != 0:
                raise store.Refused("new empty prepared output required")
            writer = Writer(self.directory, fd, maximum, entry, metadata_stamp(metadata))
            entry["state"] = "open"
            yield writer
            writer.finish()
            entry["state"] = "complete"
        except BaseException:
            entry["state"] = "creation-unconfirmed" if fd is None else "retained-incomplete"
            raise
        finally:
            if fd is not None:
                os.close(fd)
            if writer is not None:
                writer.fd = -1

    def receipt(self):
        self.directory.check()
        return {"scope": "serial-trusted-prepared-file-output", "maximum_files": self.maximum_files,
                "maximum_logical_bytes": self.maximum_logical_bytes,
                "reserved_logical_bytes": self.reserved, "physical_volume_limit": None,
                "filesystem_metadata_bytes": None, "files": [dict(entry) for entry in self.entries.values()],
                "launch_qualified": False}


class Writer:
    """Private checked descriptor; bounded chunks or one empty sparse length."""

    def __init__(self, directory, fd, maximum, entry, stamp):
        self.directory, self.fd, self.maximum, self.entry = directory, fd, maximum, entry
        self.stamp, self.count, self.sparse = stamp, 0, False
        self.finished = False

    @property
    def closed(self):
        return self.fd < 0

    def check(self):
        if self.fd < 0 or self.finished:
            raise store.Refused("closed or finished prepared output")
        self.directory.check()
        metadata = store.validate(self.fd, self.directory.device, directory=False, private=True)
        if metadata_stamp(metadata) != self.stamp or metadata.st_size != self.count:
            raise store.Refused("prepared output changed")
        if os.lseek(self.fd, 0, os.SEEK_CUR) != self.count:
            raise store.Refused("prepared output cursor changed")
        return metadata

    def tell(self):
        self.check()
        return self.count

    def write(self, data):
        if (not isinstance(data, bytes) or len(data) > MAX_CHUNK or self.sparse
                or self.count + len(data) > self.maximum):
            raise store.Refused("bounded prepared output chunk required")
        self.check()
        remaining = memoryview(data)
        while remaining:
            written = os.write(self.fd, remaining)
            if type(written) is not int or not 0 < written <= len(remaining):
                raise store.Refused("prepared output write stalled")
            self.count += written
            self.entry["known_written_bytes"] = self.count
            # Each successful partial write advances the known descriptor state.
            metadata = store.validate(self.fd, self.directory.device, directory=False, private=True)
            self.stamp = metadata_stamp(metadata)
            if metadata.st_size != self.count:
                raise store.Refused("prepared output write changed")
            remaining = remaining[written:]
        return len(data)

    def truncate_sparse(self, length):
        if (not positive_integer(length, self.maximum) or self.count != 0 or self.sparse):
            raise store.Refused("empty bounded sparse prepared output required")
        self.check()
        os.ftruncate(self.fd, length)
        self.count, self.sparse = length, True
        os.lseek(self.fd, length, os.SEEK_SET)
        metadata = store.validate(self.fd, self.directory.device, directory=False, private=True)
        self.stamp = metadata_stamp(metadata)
        if metadata.st_size != length:
            raise store.Refused("prepared sparse length changed")
        # Sparse zero length is logical allocation, not bytes actually written.
        return length

    def flush(self):
        self.check()
        os.fsync(self.fd)

    def finish(self):
        self.flush()
        metadata = self.check()
        os.fsync(self.directory.fd)
        self.entry["logical_bytes"] = metadata.st_size
        self.entry["allocated_file_blocks_bytes"] = metadata.st_blocks * 512
        self.finished = True
