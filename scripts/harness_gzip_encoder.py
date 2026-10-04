"""Finite single-member gzip encoding into a held private reservation.

Caller owns source authority and final verification before the gzip footer.
Counters distinguish received input, complete output chunks and partial OS writes.
"""

import hashlib
import math
import struct
import time
import zlib

from harness_prepared_storage import Writer
from harness_private_store import Refused
from harness_gzip_stream import CHUNK, MAX_COMPRESSED, MAX_EXPANDED, integer

HEADER = b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff"
MAX_RETURNED = 2 * CHUNK


class Encoder:
    def __init__(self, output, *, expanded_bytes, maximum_compressed_bytes, verify_input, deadline, cancel):
        if (not isinstance(output, Writer) or not integer(expanded_bytes, 0, MAX_EXPANDED - 1)
                or not integer(maximum_compressed_bytes, 20, MAX_COMPRESSED)
                or output.maximum != maximum_compressed_bytes or not callable(verify_input)
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)):
            raise Refused("bounded reserved gzip output and input checkpoint required")
        output.check()
        if output.count or output.sparse: raise Refused("empty nonsparse gzip reservation required")
        self.output, self.extent, self.maximum = output, expanded_bytes, maximum_compressed_bytes
        self.verify_input, self.deadline, self.cancel = verify_input, deadline, cancel
        self.input_bytes, self.encoded_bytes, self.input_crc = 0, 0, 0
        self.input_hash, self.encoded_hash = hashlib.sha256(), hashlib.sha256()
        self.maximum_input_chunk, self.maximum_returned_block = 0, 0
        self.complete, self.failed, self.checkpoint_passed = False, False, False
        self.compressor = zlib.compressobj(level=6, method=zlib.DEFLATED, wbits=-15, memLevel=8)
        try: self._put(HEADER)
        except Exception as error: self._refuse(error)

    def _guard(self):
        if self.failed or self.complete or self.cancel() or time.monotonic() >= self.deadline:
            raise Refused("gzip encoder refused, finished, cancelled or expired")

    def _refuse(self, error):
        self.failed = True
        if isinstance(error, Refused): raise error
        raise Refused("gzip encoding or private IO refused") from error

    def _put(self, data):
        self._guard()
        if not isinstance(data, bytes) or len(data) > MAX_RETURNED or self.encoded_bytes + len(data) > self.maximum:
            raise Refused("gzip returned block or compressed ceiling refused")
        self.maximum_returned_block = max(self.maximum_returned_block, len(data))
        for offset in range(0, len(data), CHUNK):
            self._guard()
            chunk = data[offset:offset + CHUNK]
            self.output.write(chunk)
            self.encoded_bytes += len(chunk); self.encoded_hash.update(chunk)
            self._guard()

    def write(self, data):
        try:
            self._guard()
            if not isinstance(data, bytes) or not 0 < len(data) <= CHUNK or self.input_bytes + len(data) > self.extent:
                raise Refused("gzip exact input count or chunk refused")
            self.input_bytes += len(data); self.input_hash.update(data)
            self.input_crc = zlib.crc32(data, self.input_crc)
            self.maximum_input_chunk = max(self.maximum_input_chunk, len(data))
            self._put(self.compressor.compress(data))
            return len(data)
        except Exception as error: self._refuse(error)

    def finish(self):
        try:
            self._guard()
            if self.input_bytes != self.extent: raise Refused("gzip input incomplete")
            if self.verify_input() is not None:
                raise Refused("input checkpoint must return None after verification")
            self._guard(); self.output.check(); self.checkpoint_passed = True
            self._put(self.compressor.flush(zlib.Z_FINISH))
            self._put(struct.pack("<II", self.input_crc, self.input_bytes % (1 << 32)))
            self.output.flush()
            self._guard(); self.complete = True
        except Exception as error: self._refuse(error)

    def receipt(self):
        return {"scope": "bounded-private-single-member-gzip-encoding", "expanded_bytes_expected": self.extent,
                "expanded_bytes_received": self.input_bytes, "expanded_sha256_received": self.input_hash.hexdigest(),
                "expanded_crc32_received": self.input_crc, "encoded_bytes_complete_chunks": self.encoded_bytes,
                "encoded_bytes_known_written": self.output.entry["known_written_bytes"],
                "encoded_sha256_complete_chunks": self.encoded_hash.hexdigest(),
                "maximum_compressed_bytes": self.maximum, "maximum_input_chunk_bytes": self.maximum_input_chunk,
                "maximum_returned_block_bytes": self.maximum_returned_block, "returned_block_ceiling_bytes": MAX_RETURNED,
                "input_checkpoint_passed": self.checkpoint_passed, "gzip_members": 1,
                "compression_level": 6, "window_bits": -15, "memory_level": 8, "gzip_mtime": 0, "gzip_os": 255,
                "zlib_runtime_version": zlib.ZLIB_RUNTIME_VERSION, "complete": self.complete and not self.failed,
                "refused": self.failed, "source_identity_qualified": False, "artifact_qualified": False,
                "image_qualified": False, "launch_qualified": False}
