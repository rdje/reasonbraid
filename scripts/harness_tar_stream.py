"""Strict bounded byte-format tar reader for the measured guest distributions.

Independent of TarInfo/tarfile. Provisional entries/bodies are never Ready before
complete validated EOF; no host extraction/lookup. Trusted caller owns source
identity and its bounded-read contract, plus outer monitored resource guards.
"""

from dataclasses import dataclass
import math
import re
import time

from harness_guest_paths import archive_name, link_target
from harness_private_store import Refused

CHUNK = 65536
MAX_ARCHIVE = 512 * 1024 * 1024
MAX_BODY = 256 * 1024 * 1024
MAX_ENTRIES = 8192
MAX_HEADERS = 2 * MAX_ENTRIES
MAX_METADATA = 16384
UINT32 = (1 << 32) - 1
KINDS = {b"0": "file", b"\0": "file", b"1": "hardlink", b"2": "symlink", b"5": "directory", b"x": "metadata"}
MTIME = re.compile(rb"([0-9]{1,10})(?:\.([0-9]{1,9}))?")


def integer(value, minimum, maximum):
    return type(value) is int and minimum <= value <= maximum


def octal(field, maximum, *, blank=True):
    if field[0] & 128:
        raise Refused("binary tar numeric format unsupported")
    value = field.strip(b"\0 ")
    if not value:
        if blank:
            return 0
        raise Refused("required tar numeric field absent")
    if any(byte < 48 or byte > 55 for byte in value):
        raise Refused("non-octal tar numeric field refused")
    result = int(value, 8)
    if result > maximum:
        raise Refused("tar numeric field bound reached")
    return result


def text(field):
    value, separator, tail = field.partition(b"\0")
    if separator and any(tail):
        raise Refused("nonzero tar string suffix refused")
    try:
        result = value.decode("ascii")
    except UnicodeError as error:
        raise Refused("tar text encoding refused") from error
    if any(ord(c) < 32 or ord(c) > 126 for c in result):
        raise Refused("tar text alphabet refused")
    return result


def mtime_ns(value):
    match = MTIME.fullmatch(value)
    if match is None or int(match[1]) > UINT32:
        raise Refused("bounded nonnegative PAX mtime required")
    fraction = (match[2] or b"").ljust(9, b"0")
    return int(match[1]) * 1000000000 + int(fraction)


def local_mtime(data):
    """Only one measured local mtime record; all other effects refuse."""
    separator = data.find(b" ", 0, 10)
    if separator < 0 or not data[:separator].isdigit() or int(data[:separator]) != len(data):
        raise Refused("PAX record extent refused")
    record = data[separator + 1:]
    if not record.startswith(b"mtime=") or record[-1:] != b"\n":
        raise Refused("unqualified PAX keyword refused")
    return mtime_ns(record[6:-1])


@dataclass(frozen=True)
class Entry:
    name: str
    kind: str
    mode: int
    uid: int
    gid: int
    size: int
    mtime_ns: int
    target: str


def header_entry(header):
    if not isinstance(header, bytes) or len(header) != 512:
        raise Refused("exact tar header required")
    checksum = octal(header[148:156], 512 * 255, blank=False)
    if checksum != sum(header[:148]) + 8 * 32 + sum(header[156:]):
        raise Refused("tar header checksum refused")
    marker = header[257:265]
    if marker not in (b"ustar\00000", b"ustar  \0"):
        raise Refused("unqualified tar header dialect refused")
    if marker == b"ustar  \0" and any(header[345:]):
        raise Refused("older GNU extension fields unsupported")
    if marker == b"ustar\00000" and any(header[500:]):
        raise Refused("nonzero POSIX reserved bytes refused")
    kind = KINDS.get(header[156:157])
    if kind is None:
        raise Refused("unqualified tar entry type refused")
    raw_name = text(header[:100])
    if marker == b"ustar\00000":
        prefix = text(header[345:500])
        if prefix:
            raw_name = prefix + "/" + raw_name
    name = archive_name(raw_name)
    if (name == "." and kind != "directory") or (raw_name.endswith("/") and kind not in ("directory", "metadata")):
        raise Refused("tar root/trailing directory semantics refused")
    mode = octal(header[100:108], 0o7777)
    uid, gid = octal(header[108:116], UINT32), octal(header[116:124], UINT32)
    size, stamp = octal(header[124:136], MAX_ARCHIVE), octal(header[136:148], UINT32)
    # User/group strings are informational; numeric ownership is preserved.
    text(header[265:297]); text(header[297:329])
    if octal(header[329:337], UINT32) or octal(header[337:345], UINT32):
        raise Refused("device-number metadata unsupported")
    target = text(header[157:257])
    if kind in ("hardlink", "symlink"):
        if size != 0:
            raise Refused("link body size unsupported")
        if kind == "symlink":
            link_target(name, target)
        else:
            target = archive_name(target)
            if target == ".":
                raise Refused("hardlink root target unsupported")
    elif target or (kind == "directory" and size):
        raise Refused("unexpected tar link/directory body refused")
    if kind == "metadata" and marker != b"ustar\00000":
        raise Refused("unqualified older GNU metadata refused")
    return Entry(name, kind, mode, uid, gid, size, stamp * 1000000000, target)


class Reader:
    def __init__(self, source, *, maximum_archive_bytes, maximum_body_bytes,
                 maximum_entries, maximum_headers, maximum_metadata_bytes, deadline, cancel):
        if (not callable(getattr(source, "read", None))
                or not integer(maximum_archive_bytes, 1024, MAX_ARCHIVE)
                or not integer(maximum_body_bytes, 1, MAX_BODY)
                or not integer(maximum_entries, 1, MAX_ENTRIES)
                or not integer(maximum_headers, 1, MAX_HEADERS)
                or not integer(maximum_metadata_bytes, 1, MAX_METADATA)
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)):
            raise Refused("bounded tar source and limits required")
        self.source, self.archive_max, self.body_max = source, maximum_archive_bytes, maximum_body_bytes
        self.entry_max, self.header_max, self.metadata_max = maximum_entries, maximum_headers, maximum_metadata_bytes
        self.deadline, self.cancel = deadline, cancel
        self.count, self.headers, self.body_bytes, self.body_remaining = 0, 0, 0, 0
        self.nonzero_headers_observed = 0
        self.entries, self.parents = {}, set()
        self.current, self.pending_metadata, self.pending_start = None, None, None
        self.current_start = None
        self.complete, self.failed = False, False
        self.max_request, self.max_body_chunk = 0, 0
        self._guard()

    def _guard(self):
        if self.failed:
            raise Refused("tar reader already refused")
        if self.cancel() or time.monotonic() >= self.deadline:
            raise Refused("tar reader cancelled or expired")

    def _read(self, size):
        self._guard()
        capacity = min(size, self.archive_max - self.count)
        if capacity <= 0:
            raise Refused("tar archive bound without confirmed EOF")
        self.max_request = max(self.max_request, capacity)
        data = self.source.read(capacity)
        if not isinstance(data, bytes) or len(data) > capacity:
            raise Refused("tar source bounded-read contract refused")
        self.count += len(data)
        self._guard()
        return data

    def _exact(self, size):
        if not integer(size, 0, CHUNK) or size > self.archive_max - self.count:
            raise Refused("tar field extent refused")
        data = bytearray()
        while len(data) < size:
            chunk = self._read(size - len(data))
            if not chunk:
                raise Refused("truncated tar field")
            data.extend(chunk)
        return bytes(data)

    def _padding(self, size):
        if any(self._exact(size)):
            raise Refused("nonzero tar padding refused")

    def entry_header(self, header):
        """Measured header policy; trusted sibling codecs may narrow it."""
        return header_entry(header)

    def metadata(self, data):
        """Default policy admits only the qualified local mtime record."""
        return local_mtime(data)

    def apply_metadata(self, entry, metadata):
        if metadata is None:
            return entry
        return Entry(entry.name, entry.kind, entry.mode, entry.uid, entry.gid, entry.size,
                     metadata, entry.target)

    def observe_body(self, data):
        """Trusted sibling codecs may verify a declared streamed body digest."""

    def settle_body(self):
        """Called only after a complete body, before admitting the next entry."""

    def _admit(self, entry):
        if len(self.entries) >= self.entry_max or entry.name in self.entries:
            raise Refused("tar entry count or duplicate refused")
        parts = entry.name.split("/")
        prefixes = ["/".join(parts[:i]) for i in range(1, len(parts))]
        if (any(prefix in self.entries and self.entries[prefix].kind != "directory" for prefix in prefixes)
                or (entry.kind != "directory" and entry.name in self.parents)):
            raise Refused("tar entry ancestor is not a directory")
        if entry.kind == "hardlink":
            target = self.entries.get(entry.target)
            if (target is None or target.kind != "file" or entry.target == entry.name
                    or (entry.mode, entry.uid, entry.gid, entry.mtime_ns) != (target.mode, target.uid, target.gid, target.mtime_ns)):
                raise Refused("forward/nonregular/inconsistent hardlink refused")
        if (entry.size > self.body_max or self.body_bytes + entry.size > self.archive_max
                or entry.size + (-entry.size % 512) > self.archive_max - self.count):
            raise Refused("tar body bound reached")
        self.entries[entry.name] = entry
        self.parents.update(prefixes)
        self.body_bytes += entry.size
        self.current, self.body_remaining = entry, entry.size
        return entry

    def next_entry(self):
        try:
            self._guard()
            if self.complete:
                return None
            if self.body_remaining:
                raise Refused("consume bounded tar body before next entry")
            if self.current is not None:
                self.settle_body()
                self._padding(-self.current.size % 512)
                self.current = None
            while True:
                start = self.count
                header = self._exact(512)
                if header == b"\0" * 512:
                    if self.pending_metadata is not None:
                        raise Refused("orphaned PAX metadata refused")
                    self._padding(512)
                    while True:
                        tail = self._read(CHUNK)
                        if not tail:
                            break
                        if any(tail):
                            raise Refused("nonzero trailing tar content refused")
                    if self.count % 512:
                        raise Refused("unaligned tar end padding refused")
                    self.complete = True
                    return None
                self.nonzero_headers_observed += 1
                if self.headers >= self.header_max:
                    raise Refused("tar header limit reached")
                self.headers += 1
                entry = self.entry_header(header)
                if entry.kind == "metadata":
                    if self.pending_metadata is not None or not 0 < entry.size <= self.metadata_max:
                        raise Refused("tar metadata bound or sequence refused")
                    self.pending_metadata = self.metadata(self._exact(entry.size))
                    self.pending_start = start
                    self._padding(-entry.size % 512)
                    continue
                entry = self.apply_metadata(entry, self.pending_metadata)
                self.current_start = self.pending_start if self.pending_metadata is not None else start
                self.pending_metadata, self.pending_start = None, None
                return self._admit(entry)
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("tar IO or metadata refused") from error

    def read_body(self, size):
        if not integer(size, 0, CHUNK):
            raise Refused("bounded tar body read required")
        try:
            self._guard()
            if self.current is None:
                raise Refused("active tar body required")
            if size == 0 or self.body_remaining == 0:
                return b""
            data = self._read(min(size, self.body_remaining))
            if not data:
                raise Refused("truncated tar body")
            self.body_remaining -= len(data)
            self.observe_body(data)
            self.max_body_chunk = max(self.max_body_chunk, len(data))
            return data
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("tar body IO refused") from error

    def receipt(self):
        return {"scope": "bounded-tar-measured-subset", "archive_bytes_read": self.count,
                "header_count": self.headers, "nonzero_header_blocks_observed": self.nonzero_headers_observed,
                "entry_count": len(self.entries), "declared_body_bytes": self.body_bytes,
                "maximum_source_request_bytes": self.max_request, "maximum_body_chunk_bytes": self.max_body_chunk,
                "maximum_archive_bytes": self.archive_max, "maximum_body_bytes": self.body_max,
                "maximum_entries": self.entry_max, "maximum_headers": self.header_max,
                "maximum_metadata_bytes": self.metadata_max, "complete": self.complete and not self.failed,
                "refused": self.failed, "launch_qualified": False}
