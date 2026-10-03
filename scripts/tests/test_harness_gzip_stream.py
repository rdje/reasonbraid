import copy
import gzip
import hashlib
import io
from pathlib import Path
import struct
import sys
import time
import unittest
from unittest import mock
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_gzip_stream as framing
import probe_harness_gzip_stream as probe
from harness_private_store import Refused


class ShortSource(io.BytesIO):
    def __init__(self, data, maximum=7):
        super().__init__(data)
        self.maximum, self.requests = maximum, []

    def read(self, size):
        self.requests.append(size)
        return super().read(min(size, self.maximum))


def optional_member(body):
    header = b"\x1f\x8b\x08\x1f" + b"\0" * 4 + b"\0\xff"
    extra = b"RB\x03\0xyz"
    header += struct.pack("<H", len(extra)) + extra + b"name\0comment\0"
    header += struct.pack("<H", zlib.crc32(header) & 0xffff)
    raw = zlib.compressobj(wbits=-15)
    return header + raw.compress(body) + raw.flush() + struct.pack("<II", zlib.crc32(body), len(body))


class GzipStreamControls(unittest.TestCase):
    def test_member_extents_hash_exact_source_slices_under_short_and_long_reads(self):
        bodies = (b"first" * 30000, b"", b"last" * 77)
        parts = (optional_member(bodies[0]), gzip.compress(bodies[1], mtime=0), gzip.compress(bodies[2], mtime=1))
        encoded = b"".join(parts)
        for source_chunk in (1, 7, framing.CHUNK):
            source = ShortSource(encoded, source_chunk)
            reader = framing.Reader(source, compressed_bytes=len(encoded), maximum_expanded_bytes=1024 * 1024,
                                    deadline=time.monotonic() + 5, cancel=lambda: False)
            self.assertEqual(self.drain(reader, 31), b"".join(bodies))
            start = 0
            for member, part, body in zip(reader.receipt()["members"], parts, bodies):
                self.assertEqual((member["compressed_start"], member["compressed_end"], member["compressed_bytes"]),
                                 (start, start + len(part), len(part)))
                self.assertEqual(member["compressed_sha256"], hashlib.sha256(part).hexdigest())
                self.assertEqual(member["expanded_sha256"], hashlib.sha256(body).hexdigest())
                start += len(part)
            self.assertEqual(reader.receipt()["compressed_consumed_bytes"], len(encoded))

    def test_read_ahead_is_separate_from_consumed_and_member_proof(self):
        encoded = gzip.compress(b"x" * 100000, mtime=0) + gzip.compress(b"next", mtime=0)
        reader = framing.Reader(ShortSource(encoded, framing.CHUNK), compressed_bytes=len(encoded),
                                maximum_expanded_bytes=1024 * 1024, deadline=time.monotonic() + 5, cancel=lambda: False)
        self.assertEqual(reader.read(1), b"x")
        receipt = reader.receipt()
        self.assertEqual(receipt["compressed_read_bytes"], len(encoded))
        self.assertLess(receipt["compressed_consumed_bytes"], len(encoded))
        self.assertEqual(receipt["members"], [])
        self.assertFalse(receipt["complete"])
        self.drain(reader)
        self.assertEqual(reader.receipt()["compressed_consumed_bytes"], len(encoded))

    def test_header_changes_compressed_hash_without_changing_expanded_hash(self):
        a, b = gzip.compress(b"same", mtime=0), gzip.compress(b"same", mtime=1)
        readers = (self.reader(a), self.reader(b))
        for reader in readers: self.drain(reader)
        first, second = (reader.receipt()["members"][0] for reader in readers)
        self.assertNotEqual(first["compressed_sha256"], second["compressed_sha256"])
        self.assertEqual(first["expanded_sha256"], second["expanded_sha256"])

    def test_late_crc_keeps_only_previous_member_proof_and_poisoned_total(self):
        first = gzip.compress(b"first", mtime=0)
        second = bytearray(gzip.compress(b"later" * 100, mtime=0)); second[-8] ^= 1
        reader = self.refuses(first + bytes(second))
        self.assertEqual(len(reader.members), 1)
        self.assertEqual(reader.members[0]["compressed_end"], len(first))
        self.assertEqual(reader.members[0]["compressed_sha256"], hashlib.sha256(first).hexdigest())
        self.assertGreater(reader.receipt()["compressed_consumed_bytes"], len(first))
        self.assertFalse(reader.receipt()["complete"])

    def reader(self, data, **limits):
        options = {"compressed_bytes": len(data), "maximum_expanded_bytes": 1024 * 1024,
                   "deadline": time.monotonic() + 5, "cancel": lambda: False}
        options.update(limits)
        return framing.Reader(ShortSource(data), **options)

    def drain(self, reader, size=31):
        result = bytearray()
        while True:
            data = reader.read(size)
            if not data:
                return bytes(result)
            self.assertLessEqual(len(data), size)
            result.extend(data)

    def refuses(self, data, **limits):
        reader = self.reader(data, **limits)
        with self.assertRaises(Refused):
            self.drain(reader)
        self.assertTrue(reader.receipt()["refused"])
        self.assertFalse(reader.receipt()["complete"])
        with self.assertRaises(Refused):
            reader.read(1)
        return reader

    def test_concatenation_empty_members_and_exact_maximum(self):
        body = b"first" * 20 + b"last" * 30
        data = gzip.compress(body[:100], mtime=0) + gzip.compress(b"", mtime=0) + gzip.compress(body[100:], mtime=0)
        reader = self.reader(data, maximum_expanded_bytes=len(body))
        self.assertEqual(reader.read(0), b"")
        self.assertFalse(reader.receipt()["complete"])
        self.assertEqual(self.drain(reader), body)
        self.assertEqual(self.drain(reader), b"")
        receipt = reader.receipt()
        self.assertTrue(receipt["complete"])
        self.assertEqual([member["expanded_bytes"] for member in receipt["members"]], [100, 0, 120])
        self.assertEqual(receipt["compressed_read_bytes"], len(data))
        self.assertFalse(receipt["launch_qualified"])

    def test_all_optional_header_fields_and_fhcrc(self):
        data = optional_member(b"payload" * 10)
        reader = self.reader(data)
        self.assertEqual(self.drain(reader), b"payload" * 10)
        self.assertEqual(reader.receipt()["members"][0]["header_bytes"], 34)
        bad = bytearray(data); bad[32] ^= 1
        self.refuses(bytes(bad))

    def test_magic_method_reserved_flags_invalid_deflate_and_trailing_data(self):
        data = gzip.compress(b"valid", mtime=0)
        for offset, value in ((0, 0), (1, 0), (2, 7), (3, 0x20), (3, 0x40), (3, 0x80), (10, 0xff)):
            with self.subTest(offset=offset, value=value):
                bad = bytearray(data); bad[offset] = value
                self.refuses(bytes(bad))
        for suffix in (b"trailing", b"\0" * 10, b"\x1f\x8b"):
            self.refuses(data + suffix)

    def test_crc_size_and_every_truncation_boundary(self):
        data = optional_member(b"payload" * 8)
        for length in range(1, len(data)):
            with self.subTest(length=length):
                self.refuses(data[:length])
        for offset in (-8, -4):
            bad = bytearray(data); bad[offset] ^= 1
            self.refuses(bytes(bad))

    def test_source_extent_short_and_oversized_read_no_unbounded_request(self):
        data = gzip.compress(b"bounded", mtime=0)
        self.refuses(data, compressed_bytes=len(data) + 1)
        self.refuses(data, compressed_bytes=len(data) - 1)
        source = ShortSource(data)
        reader = framing.Reader(source, compressed_bytes=len(data), maximum_expanded_bytes=100,
                                deadline=time.monotonic() + 2, cancel=lambda: False)
        self.assertEqual(self.drain(reader), b"bounded")
        self.assertTrue(all(0 < size <= framing.CHUNK for size in source.requests))
        for returned in (b"x" * (len(data) + 1), "text", None):
            reader = framing.Reader(mock.Mock(read=mock.Mock(return_value=returned)), compressed_bytes=len(data),
                                    maximum_expanded_bytes=100, deadline=time.monotonic() + 2, cancel=lambda: False)
            with self.assertRaises(Refused):
                reader.read(10)
            self.assertTrue(reader.failed)
        # A trusted extent identifies this member, not unrelated suffix bytes.
        reader = self.reader(data + b"outside", compressed_bytes=len(data))
        self.assertEqual(self.drain(reader), b"bounded")
        self.assertEqual(reader.receipt()["compressed_read_bytes"], len(data))

    def test_expansion_ceiling_never_decodes_witness_above_bound(self):
        data = gzip.compress(b"x" * 10000, mtime=0)
        reader = self.refuses(data, maximum_expanded_bytes=113)
        self.assertEqual(reader.receipt()["expanded_bytes"], 113)
        self.assertLessEqual(reader.max_output, 31)
        self.refuses(gzip.compress(b"x", mtime=0) + gzip.compress(b"y", mtime=0), maximum_expanded_bytes=1)

    def test_header_member_limits_before_unbounded_metadata_or_decoder(self):
        data = optional_member(b"body")
        self.refuses(data, maximum_header_bytes=33)
        name = b"\x1f\x8b\x08\x08" + b"\0" * 6 + b"x" * 100 + b"\0"
        self.refuses(name, maximum_header_bytes=20)
        extra = b"\x1f\x8b\x08\x04" + b"\0" * 6 + struct.pack("<H", 65535)
        self.refuses(extra)
        one = gzip.compress(b"one", mtime=0)
        reader = self.refuses(one + one, maximum_members=1)
        self.assertEqual(len(reader.members), 1)

    def test_deadline_and_cancel_before_source_and_after_source(self):
        data = gzip.compress(b"body", mtime=0)
        cancel = mock.Mock(return_value=False)
        reader = self.reader(data, cancel=cancel)
        cancel.return_value = True
        with mock.patch.object(reader.source, "read") as read:
            with self.assertRaises(Refused):
                reader.read(1)
            read.assert_not_called()
        reader = self.reader(data)
        reader.deadline = time.monotonic() - 1
        with mock.patch.object(reader.source, "read") as read:
            with self.assertRaises(Refused):
                reader.read(1)
            read.assert_not_called()
        stopped = [False]
        source = ShortSource(data)
        original = source.read
        def read_then_cancel(size):
            returned = original(size); stopped[0] = True
            return returned
        source.read = read_then_cancel
        reader = framing.Reader(source, compressed_bytes=len(data), maximum_expanded_bytes=100,
                                deadline=time.monotonic() + 2, cancel=lambda: stopped[0])
        with self.assertRaises(Refused):
            reader.read(1)
        self.assertEqual(reader.expanded, 0)
        self.assertEqual(reader.receipt()["compressed_read_bytes"], 7)
        self.assertTrue(reader.failed)

    def test_io_error_and_cancel_after_decode_keep_known_accounting(self):
        data = gzip.compress(b"x" * 100, mtime=0)
        reader = self.reader(data)
        with mock.patch.object(reader.source, "read", side_effect=OSError("synthetic")):
            with self.assertRaises(Refused):
                reader.read(1)
        self.assertTrue(reader.failed)
        stopped = [False]
        native_decoder = zlib.decompressobj(-15)
        class CancelDecoder:
            def decompress(self, incoming, max_length):
                decoded = native_decoder.decompress(incoming, max_length=max_length)
                if decoded:
                    stopped[0] = True
                return decoded
            def __getattr__(self, name):
                return getattr(native_decoder, name)
        reader = self.reader(data, cancel=lambda: stopped[0])
        with mock.patch.object(framing.zlib, "decompressobj", return_value=CancelDecoder()):
            with self.assertRaises(Refused):
                reader.read(10)
        self.assertGreater(reader.expanded, 0)
        self.assertFalse(reader.receipt()["complete"])
        self.assertTrue(reader.failed)

    def test_invalid_admission_and_readall_refused_before_source(self):
        data = gzip.compress(b"body", mtime=0)
        invalid = {"compressed_bytes": [True, 0, framing.MAX_COMPRESSED + 1],
                   "maximum_expanded_bytes": [False, 0, framing.MAX_EXPANDED + 1],
                   "maximum_header_bytes": [True, 9, framing.MAX_HEADER + 1],
                   "maximum_members": [True, 0, 65], "deadline": [True, float("nan"), float("inf"), 0],
                   "cancel": [None, False]}
        for key, values in invalid.items():
            for value in values:
                with self.subTest(key=key, value=value), self.assertRaises(Refused):
                    self.reader(data, **{key: value})
        reader = self.reader(data)
        with mock.patch.object(reader.source, "read") as read:
            for size in (-1, True, None, framing.CHUNK + 1):
                with self.assertRaises(Refused):
                    reader.read(size)
            read.assert_not_called()

    def test_large_incompressible_stream_uses_finite_buffers(self):
        # Deterministic fixture > source/output chunk, independent stdlib oracle.
        body = b"".join(__import__("hashlib").sha256(str(i).encode()).digest() for i in range(6000))
        encoded = gzip.compress(body, mtime=0)
        source = ShortSource(encoded, framing.CHUNK)
        reader = framing.Reader(source, compressed_bytes=len(encoded), maximum_expanded_bytes=len(body),
                                deadline=time.monotonic() + 5, cancel=lambda: False)
        self.assertEqual(self.drain(reader, framing.CHUNK), gzip.decompress(encoded))
        self.assertEqual(reader.max_request, framing.CHUNK)
        self.assertLessEqual(reader.max_output, framing.CHUNK)
        self.assertGreater(reader.max_output, framing.CHUNK // 2)
        self.assertLessEqual(len(reader.pending), framing.CHUNK)

    def test_late_crc_refusal_preserves_provisional_bytes_but_cannot_complete(self):
        data = bytearray(gzip.compress(b"x" * 200, mtime=0)); data[-8] ^= 1
        reader = self.reader(bytes(data))
        provisional = reader.read(10)
        self.assertGreater(len(provisional), 0)
        self.assertLessEqual(len(provisional), 10)
        self.assertEqual(provisional, b"x" * len(provisional))
        with self.assertRaises(Refused):
            self.drain(reader)
        self.assertFalse(reader.receipt()["complete"])
        self.assertGreater(reader.expanded, 10)
        self.assertEqual(reader.members, [])

    def test_native_judge_ignores_summary_and_rejects_missing_typed_evidence(self):
        result = {"scope": "native-pinned-gzip-streams", "host_profile": "darwin-27.0-arm64",
                  "launch_qualified": False, "vm_children": 0, "provider_calls": 0, "assets": {},
                  "gzip_streams_qualified": False}
        for name in probe.NAMES:
            result["assets"][name] = {}
            for kind in probe.KINDS:
                child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True,
                         "group_signals_confirmed": True, "output_complete": True, "strength": "monitored",
                         "accounting_scope": "trusted-direct-process", "hard_caps": False, "launch_qualified": False,
                         "final_cpu_observed": True, "sample_count": 2, "cpu_guard_seconds": 30,
                         "footprint_guard_bytes": 256 * 1024 * 1024, "cpu_observed_seconds": 0.1,
                         "footprint_max_observed_bytes": 1000000, "peak_memory_bytes": None,
                         "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
                frame = {"scope": "bounded-gzip-exact-extent", "complete": True, "refused": False,
                         "launch_qualified": False, "compressed_bytes": probe.ASSETS[name][0],
                         "compressed_read_bytes": probe.ASSETS[name][0], "expanded_bytes": 100,
                         "maximum_expanded_bytes": 512 * 1024 * 1024, "maximum_header_bytes": 8192,
                         "maximum_members": 64, "maximum_source_request_bytes": 65536,
                         "maximum_decoded_chunk_bytes": 100, "source_read_calls": 10,
                         "members": [{"header_bytes": 10, "expanded_bytes": 100, "crc32": 123}]}
                result["assets"][name][kind] = {"stream": {"kind": kind, "name": name,
                    "input_bytes": probe.ASSETS[name][0], "input_sha256": probe.ASSETS[name][1],
                    "expanded_bytes": 100, "expanded_sha256": "a" * 64,
                    "framing": frame if kind == "bounded" else None}, "child": child, "stderr_empty": True}
        self.assertTrue(probe.qualifies(result))
        for field, value in (("child_exit", False), ("sample_count", True), ("direct_child_reaped", False),
                             ("final_cpu_observed", False), ("hard_caps", True), ("peak_memory_bytes", 1)):
            forged = copy.deepcopy(result)
            forged["gzip_streams_qualified"] = True
            forged["assets"][probe.NAMES[0]]["bounded"]["child"][field] = value
            self.assertFalse(probe.qualifies(forged))
        for field, value in (("complete", False), ("compressed_read_bytes", 1),
                             ("expanded_bytes", True), ("members", []), ("maximum_source_request_bytes", 65537)):
            forged = copy.deepcopy(result)
            forged["assets"][probe.NAMES[0]]["bounded"]["stream"]["framing"][field] = value
            self.assertFalse(probe.qualifies(forged))
        forged = copy.deepcopy(result)
        forged["assets"][probe.NAMES[0]]["reference"]["stream"]["expanded_sha256"] = "b" * 64
        self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({"gzip_streams_qualified": True}))
        with self.assertRaises(Refused):
            probe.worker("unknown", probe.NAMES[0])
        with self.assertRaises(Refused):
            probe.worker("bounded", "unowned")


if __name__ == "__main__":
    unittest.main()
