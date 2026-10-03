"""Bounded RFC1952 members over an exact caller-verified compressed extent.

Only trusted callers supply the source/extent and enforce its held-file identity.
Earlier chunks are provisional until complete: later CRC/truncation may refuse.
No read-all, host extraction, unbounded flush or inference/launch qualification.
"""

import hashlib
import math
import struct
import time
import zlib

from harness_private_store import Refused

CHUNK = 65536
MAX_COMPRESSED = 256 * 1024 * 1024
MAX_EXPANDED = 1024 * 1024 * 1024
MAX_HEADER = 8192
MAX_MEMBERS = 64


def integer(value, minimum, maximum):
    return type(value) is int and minimum <= value <= maximum


class Reader:
    """Serial streaming reader; source.read(n) must honor finite n.

    Compressed extent is a trusted input contract, not inferred by peeking beyond
    its boundary. Cooperative deadline/cancel checks surround IO/decoding; a
    blocking source or scheduling delay requires the outer monitored worker.
    At the expansion ceiling, lack of proven deflate EOF refuses conservatively
    without decoding an extra witness byte. No data is refunded on refusal.
    """

    def __init__(self, source, *, compressed_bytes, maximum_expanded_bytes,
                 deadline, cancel, maximum_header_bytes=MAX_HEADER, maximum_members=MAX_MEMBERS):
        if (not callable(getattr(source, "read", None))
                or not integer(compressed_bytes, 1, MAX_COMPRESSED)
                or not integer(maximum_expanded_bytes, 1, MAX_EXPANDED)
                or not integer(maximum_header_bytes, 10, MAX_HEADER)
                or not integer(maximum_members, 1, MAX_MEMBERS)
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)):
            raise Refused("bounded gzip source and limits required")
        self.source, self.extent, self.remaining = source, compressed_bytes, compressed_bytes
        self.maximum, self.header_max, self.member_max = maximum_expanded_bytes, maximum_header_bytes, maximum_members
        self.deadline, self.cancel = deadline, cancel
        self.pending, self.decoder, self.members = b"", None, []
        self.expanded, self.read_calls, self.max_request, self.max_output = 0, 0, 0, 0
        self.complete, self.failed = False, False
        self.member_crc, self.member_size = 0, 0
        self.consumed = 0
        self._guard()

    def _guard(self):
        if self.failed:
            raise Refused("gzip reader already refused")
        if self.cancel():
            raise Refused("gzip decoding cancelled")
        if time.monotonic() >= self.deadline:
            raise Refused("gzip decoding deadline reached")

    def _fill(self):
        self._guard()
        if self.pending or self.remaining == 0:
            return
        requested = min(CHUNK, self.remaining)
        self.read_calls += 1
        self.max_request = max(self.max_request, requested)
        data = self.source.read(requested)
        if not isinstance(data, bytes) or not 0 < len(data) <= requested:
            raise Refused("gzip source extent or bounded read refused")
        self.remaining -= len(data)
        self.pending = data
        self._guard()

    def _take(self, size):
        result = bytearray()
        while len(result) < size:
            self._fill()
            if not self.pending:
                raise Refused("truncated gzip framing")
            count = min(size - len(result), len(self.pending))
            data = self.pending[:count]
            result.extend(data)
            self.member_hash.update(data)
            self.consumed += count
            self.pending = self.pending[count:]
        return bytes(result)

    def _header(self):
        if len(self.members) >= self.member_max:
            raise Refused("gzip member limit reached")
        self.member_start = self.consumed
        self.member_hash, self.body_hash = hashlib.sha256(), hashlib.sha256()
        length, checksum = 0, 0

        def field(size, *, crc=True):
            nonlocal length, checksum
            if length + size > self.header_max:
                raise Refused("gzip header limit reached")
            data = self._take(size)
            length += size
            if crc:
                checksum = zlib.crc32(data, checksum)
            return data

        fixed = field(10)
        if fixed[:3] != b"\x1f\x8b\x08" or fixed[3] & 0xe0:
            raise Refused("gzip magic, method or reserved flags refused")
        flags = fixed[3]
        if flags & 4:
            extra = struct.unpack("<H", field(2))[0]
            field(extra)
        for flag in (8, 16):
            if flags & flag:
                while field(1) != b"\0":
                    self._guard()
        if flags & 2 and struct.unpack("<H", field(2, crc=False))[0] != checksum & 0xffff:
            raise Refused("gzip header checksum refused")
        self.decoder = zlib.decompressobj(-15)
        self.member_crc, self.member_size = 0, 0
        self.header_size = length

    def _trailer(self):
        checksum, size = struct.unpack("<II", self._take(8))
        if checksum != self.member_crc or size != self.member_size % (1 << 32):
            raise Refused("gzip payload checksum or size refused")
        self.members.append({"header_bytes": self.header_size, "expanded_bytes": self.member_size,
                             "crc32": checksum, "compressed_start": self.member_start,
                             "compressed_end": self.consumed,
                             "compressed_bytes": self.consumed - self.member_start,
                             "compressed_sha256": self.member_hash.hexdigest(),
                             "expanded_sha256": self.body_hash.hexdigest()})
        self.decoder = None

    def read(self, size):
        if not integer(size, 0, CHUNK):
            raise Refused("bounded gzip read size required")
        try:
            self._guard()
            if size == 0 or self.complete:
                return b""
            while True:
                self._guard()
                if self.decoder is None:
                    if not self.pending and self.remaining == 0:
                        if self.consumed != self.extent:
                            raise Refused("gzip consumed extent disagreement")
                        self.complete = True
                        return b""
                    self._header()
                capacity = min(size, self.maximum - self.expanded)
                if capacity <= 0:
                    raise Refused("gzip expansion limit without confirmed EOF")
                self._fill()
                incoming = self.pending
                data = self.decoder.decompress(incoming, max_length=capacity)
                self.pending = self.decoder.unused_data if self.decoder.eof else self.decoder.unconsumed_tail
                consumed = len(incoming) - len(self.pending)
                if not 0 <= consumed <= len(incoming):
                    raise Refused("gzip deflate consumption disagreement")
                self.member_hash.update(incoming[:consumed])
                self.consumed += consumed
                self.body_hash.update(data)
                self.member_crc = zlib.crc32(data, self.member_crc)
                self.member_size += len(data)
                self.expanded += len(data)
                self.max_output = max(self.max_output, len(data))
                self._guard()
                if self.decoder.eof:
                    self._trailer()
                elif not data and self.pending == incoming:
                    raise Refused("truncated or stalled gzip deflate")
                if data:
                    return data
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("gzip IO or decode refused") from error

    def receipt(self):
        return {"scope": "bounded-gzip-exact-extent", "compressed_bytes": self.extent,
                "compressed_read_bytes": self.extent - self.remaining,
                "compressed_consumed_bytes": self.consumed,
                "expanded_bytes": self.expanded, "maximum_expanded_bytes": self.maximum,
                "maximum_header_bytes": self.header_max, "maximum_members": self.member_max,
                "source_read_calls": self.read_calls, "maximum_source_request_bytes": self.max_request,
                "maximum_decoded_chunk_bytes": self.max_output, "members": [dict(row) for row in self.members],
                "complete": self.complete and not self.failed, "refused": self.failed,
                "launch_qualified": False}
