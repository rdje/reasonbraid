"""Bounded Linux newc encoding into held private prepared output.

Trusted producers supply a complete finite metadata plan and matching streamed
bodies. This validates representation, not source identity or image readiness.
No host extraction; partial output is retained by PreparedFiles on any failure.
"""

from dataclasses import dataclass
import math
import time

from harness_guest_paths import archive_name, link_target
from harness_prepared_storage import Writer
from harness_private_store import Refused
from harness_tar_stream import Entry, UINT32, MAX_BODY, MAX_ENTRIES, integer

CHUNK = 65536
MAX_OUTPUT = 1024 * 1024 * 1024
TRAILER = "TRAILER!!!"
FILE_MODES = {"file": 0o100000, "hardlink": 0o100000, "directory": 0o040000, "symlink": 0o120000}


def record_length(name, body_size):
    header_name = 110 + len(name.encode("ascii")) + 1
    return header_name + (-header_name % 4) + body_size + (-body_size % 4)


@dataclass(frozen=True)
class Record:
    entry: Entry
    inode: int
    links: int
    body_size: int
    seconds: int


class Plan:
    """Fully validate known inode groups/time precision before output bytes."""

    def __init__(self, entries, *, maximum_entries, maximum_output_bytes, timestamp_precision):
        if (not isinstance(entries, (tuple, list)) or not integer(maximum_entries, 1, MAX_ENTRIES)
                or len(entries) > maximum_entries or not integer(maximum_output_bytes, record_length(TRAILER, 0), MAX_OUTPUT)
                or timestamp_precision not in ("exact-seconds", "seconds-floor")):
            raise Refused("bounded explicit newc plan required")
        seen, parents, groups, counts = {}, set(), {}, {}
        rounded = 0
        for index, entry in enumerate(entries, start=1):
            if (not isinstance(entry, Entry) or type(entry.kind) is not str or entry.kind not in FILE_MODES
                    or archive_name(entry.name) != entry.name or entry.name == TRAILER
                    or (entry.name == "." and entry.kind != "directory")
                    or not integer(entry.mode, 0, 0o7777) or not integer(entry.uid, 0, UINT32)
                    or not integer(entry.gid, 0, UINT32) or not integer(entry.size, 0, MAX_BODY)
                    or not integer(entry.mtime_ns, 0, UINT32 * 1000000000 + 999999999)
                    or type(entry.target) is not str):
                raise Refused("newc entry representation refused")
            fraction = entry.mtime_ns % 1000000000
            if fraction and timestamp_precision == "exact-seconds":
                raise Refused("newc cannot preserve fractional seconds")
            rounded += int(bool(fraction))
            prefixes = ["/".join(entry.name.split("/")[:i]) for i in range(1, len(entry.name.split("/")))]
            if (entry.name in seen or any(prefix in seen and seen[prefix].kind != "directory" for prefix in prefixes)
                    or (entry.kind != "directory" and entry.name in parents)):
                raise Refused("newc duplicate/non-directory ancestor refused")
            if entry.kind != "file" and entry.size:
                raise Refused("newc non-file tar body unsupported")
            if entry.kind in ("directory", "file") and entry.target:
                raise Refused("newc unexpected target refused")
            if entry.kind == "symlink":
                link_target(entry.name, entry.target)
            if entry.kind == "hardlink":
                target = seen.get(entry.target)
                if (archive_name(entry.target) != entry.target or target is None or target.kind != "file"
                        or (entry.mode, entry.uid, entry.gid, entry.mtime_ns) != (target.mode, target.uid, target.gid, target.mtime_ns)):
                    raise Refused("newc known consistent regular hardlink required")
                inode = groups[entry.target]
            else:
                inode = index
            seen[entry.name], groups[entry.name] = entry, inode
            counts[inode] = counts.get(inode, 0) + 1
            parents.update(prefixes)
        records, total = [], record_length(TRAILER, 0)
        for entry in entries:
            body_size = entry.size if entry.kind == "file" else (len(entry.target.encode("ascii")) if entry.kind == "symlink" else 0)
            inode = groups[entry.name]
            records.append(Record(entry, inode, 2 if entry.kind == "directory" else counts[inode],
                                  body_size, entry.mtime_ns // 1000000000))
            total += record_length(entry.name, body_size)
            if total > maximum_output_bytes:
                raise Refused("newc output reservation refused")
        if total > maximum_output_bytes:
            raise Refused("newc trailer reservation refused")
        self.records, self.encoded_bytes = tuple(records), total
        self.maximum_output_bytes, self.maximum_entries = maximum_output_bytes, maximum_entries
        self.timestamp_precision, self.rounded_timestamps = timestamp_precision, rounded


class Emitter:
    def __init__(self, plan, output, *, deadline, cancel):
        if (not isinstance(plan, Plan) or not isinstance(output, Writer)
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)):
            raise Refused("private bounded newc emitter required")
        output.check()
        if output.tell() != 0 or plan.encoded_bytes > output.maximum:
            raise Refused("new empty reserved newc output required")
        self.plan, self.output, self.deadline, self.cancel = plan, output, deadline, cancel
        self.index, self.written, self.remaining = 0, 0, 0
        self.current = None
        self.complete, self.failed = False, False
        self.max_body_chunk = 0
        self._guard()

    def _guard(self):
        if self.failed or self.complete:
            raise Refused("closed newc encoding state")
        if self.cancel() or time.monotonic() >= self.deadline:
            raise Refused("newc encoding cancelled or expired")

    def _emit(self, data):
        self._guard()
        if len(data) > CHUNK or self.written + len(data) > self.plan.encoded_bytes:
            raise Refused("newc encoded chunk or extent refused")
        self.output.write(data)
        self.written += len(data)
        self._guard()

    def _header(self, name, fields):
        encoded = name.encode("ascii") + b"\0"
        self._emit(b"070701" + b"".join(f"{value:08x}".encode("ascii") for value in fields))
        self._emit(encoded)
        self._emit(b"\0" * (-self.written % 4))

    def _finish_current(self):
        if self.remaining:
            raise Refused("newc body incomplete")
        if self.current is not None:
            self._emit(b"\0" * (-self.written % 4))
            self.current = None

    def next_entry(self):
        try:
            self._guard(); self._finish_current()
            if self.index == len(self.plan.records):
                return None
            record = self.plan.records[self.index]
            entry = record.entry
            fields = (record.inode, FILE_MODES[entry.kind] | entry.mode, entry.uid, entry.gid,
                      record.links, record.seconds, record.body_size, 0, 0, 0, 0,
                      len(entry.name.encode("ascii")) + 1, 0)
            self._header(entry.name, fields)
            self.current, self.remaining = record, record.body_size
            self.index += 1
            if entry.kind == "symlink":
                data = entry.target.encode("ascii")
                self._emit(data); self.remaining = 0
            return entry
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("newc header/output refused") from error

    def write_body(self, data):
        try:
            self._guard()
            if (not isinstance(data, bytes) or len(data) > CHUNK or self.current is None
                    or self.current.entry.kind != "file" or len(data) > self.remaining):
                raise Refused("bounded matching newc file body required")
            self._emit(data)
            self.remaining -= len(data)
            self.max_body_chunk = max(self.max_body_chunk, len(data))
            return len(data)
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("newc body/output refused") from error

    def finish(self):
        try:
            self._guard(); self._finish_current()
            if self.index != len(self.plan.records):
                raise Refused("newc plan incomplete")
            fields = (len(self.plan.records) + 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, len(TRAILER.encode("ascii")) + 1, 0)
            self._header(TRAILER, fields)
            if self.written != self.plan.encoded_bytes:
                raise Refused("newc planned extent disagreement")
            self.complete = True
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("newc completion/output refused") from error

    def receipt(self):
        return {"scope": "bounded-newc-representation", "entries_started": self.index,
                "entries_planned": len(self.plan.records), "encoded_bytes_known_written": self.output.entry["known_written_bytes"],
                "encoded_bytes_complete_chunks": self.written,
                "encoded_bytes_planned": self.plan.encoded_bytes, "maximum_output_bytes": self.plan.maximum_output_bytes,
                "maximum_body_chunk_bytes": self.max_body_chunk, "timestamp_precision": self.plan.timestamp_precision,
                "fractional_timestamps_floored": self.plan.rounded_timestamps,
                "complete": self.complete and not self.failed, "refused": self.failed,
                "source_identity_qualified": False, "image_qualified": False, "launch_qualified": False}
