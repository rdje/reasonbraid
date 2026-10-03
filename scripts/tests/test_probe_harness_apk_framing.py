import copy
import gzip
import hashlib
import io
from pathlib import Path
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_gzip_stream as framing
from harness_private_store import Refused
import probe_harness_apk_contract as census
import probe_harness_apk_framing as probe
from test_harness_gzip_stream import ShortSource, optional_member
from test_probe_harness_apk_contract import censuses, fixture, qualified


def native_fixture():
    raw, logical, _, _ = censuses(fixture())
    original = qualified(raw, logical)
    result = {"scope": "native-pinned-apk-member-framing", "host_profile": "darwin-27.0-arm64", "packages": {},
              "signature_verified": False, "image_qualified": False, "launch_qualified": False,
              "vm_children": 0, "provider_calls": 0}
    for name, pin in census.PACKAGES.items():
        row = original["packages"][name]; value = row["census"]
        stream = value["raw"]["gzip"]
        stream["compressed_bytes"] = pin[0]
        stream["compressed_consumed_bytes"] = pin[0]
        stream["maximum_expanded_bytes"] = census.MAX_EXPANDED
        start = 0
        for index, member in enumerate(stream["members"]):
            length = 100 if index < 2 else pin[0] - start
            member.update(compressed_start=start, compressed_end=start + length, compressed_bytes=length,
                          compressed_sha256="a" * 64, expanded_sha256="b" * 64)
            start += length
        result["packages"][name] = {"framing": {
            "name": name, "input_bytes": pin[0], "input_sha256": pin[1], "census": value["raw"],
            "reference_members": [{key: member[key] for key in probe.FIELDS} for member in stream["members"]],
            "source_slice_sha256": ["a" * 64] * 3,
            "storage": {"launch_qualified": False, "reserved_logical_bytes": census.DATASET_MAX,
                        "files": [{"name": "entries.jsonl", "state": "complete", "logical_bytes": 1024}]},
            "signature_verified": False, "image_qualified": False, "launch_qualified": False},
            "child": row["child"], "stderr_empty": True, "private_dataset_sha_matches": True}
    return result


class ApkFramingControls(unittest.TestCase):
    def test_public_gzip_member_extent_and_hash_agree_under_short_reads(self):
        bodies = (b"first" * 30000, b"", b"last" * 200)
        parts = (optional_member(bodies[0]), gzip.compress(bodies[1], mtime=0), gzip.compress(bodies[2], mtime=1))
        data = b"".join(parts)
        for size in (1, 7, framing.CHUNK):
            members = probe.reference_members(ShortSource(data, size), len(data), time.monotonic() + 5, lambda: False)
            start = 0
            for member, part, body in zip(members, parts, bodies):
                self.assertEqual((member["compressed_start"], member["compressed_end"], member["compressed_bytes"]),
                                 (start, start + len(part), len(part)))
                self.assertEqual(member["compressed_sha256"], hashlib.sha256(part).hexdigest())
                self.assertEqual(member["expanded_sha256"], hashlib.sha256(body).hexdigest())
                self.assertEqual(member["expanded_bytes"], len(body))
                start += len(part)

    def test_public_reference_refuses_crc_truncation_member_count_and_expansion(self):
        data = b"".join(gzip.compress(body, mtime=0) for body in (b"a", b"b", b"c"))
        bad = bytearray(data); bad[-8] ^= 1
        for invalid in (bytes(bad), data[:-1], data + gzip.compress(b"extra"), data[:21]):
            with self.assertRaises(Refused):
                probe.reference_members(io.BytesIO(invalid), len(invalid), time.monotonic() + 5, lambda: False)
        with mock.patch.object(census, "MAX_EXPANDED", 2), self.assertRaises(Refused):
            probe.reference_members(io.BytesIO(data), len(data), time.monotonic() + 5, lambda: False)

    def test_invalid_limits_and_precancel_refuse_before_source_read(self):
        source = mock.Mock()
        for extent in (True, 0, -1, framing.MAX_COMPRESSED + 1):
            with self.assertRaises(Refused):
                probe.reference_members(source, extent, time.monotonic() + 5, lambda: False)
        for deadline in (True, float("nan"), float("inf"), 0):
            with self.assertRaises(Refused): probe.reference_members(source, 30, deadline, lambda: False)
        with self.assertRaises(Refused): probe.reference_members(source, 30, time.monotonic() + 5, lambda: True)
        source.read.assert_not_called()

    def test_judge_derives_datahash_boundaries_reference_and_cleanup(self):
        result = native_fixture(); self.assertTrue(probe.qualifies(result))
        mutations = [
            lambda v: v["census"]["package_info"].update(datahash="b" * 64),
            lambda v: v["census"]["gzip"].update(compressed_consumed_bytes=True),
            lambda v: v["census"]["gzip"].update(maximum_expanded_bytes=True),
            lambda v: v["census"]["gzip"]["members"][1].update(compressed_start=0),
            lambda v: v["census"]["gzip"]["members"][0].update(compressed_end=True),
            lambda v: v["reference_members"][2].update(expanded_sha256="c" * 64),
            lambda v: v["reference_members"][0].update(compressed_start=False),
            lambda v: v["source_slice_sha256"].__setitem__(2, "c" * 64),
            lambda v: v["census"]["sections"][2].update(entry_bodies_within_section=False),
            lambda v: v["census"]["sections"][0].update(entries=True),
            lambda v: v["storage"]["files"][0].update(state="retained-incomplete"),
            lambda v: v.update(signature_verified=True),
        ]
        for mutate in mutations:
            forged = copy.deepcopy(result); forged["apk_framing_qualified"] = True
            mutate(forged["packages"]["e2fsprogs.apk"]["framing"])
            self.assertFalse(probe.qualifies(forged))
        for key, invalid in (("child_exit", False), ("direct_child_reaped", False), ("final_cpu_observed", False),
                             ("cpu_guard_seconds", True), ("peak_memory_bytes", 0)):
            forged = copy.deepcopy(result); forged["packages"]["e2fsprogs.apk"]["child"][key] = invalid
            self.assertFalse(probe.qualifies(forged))


if __name__ == "__main__": unittest.main()
