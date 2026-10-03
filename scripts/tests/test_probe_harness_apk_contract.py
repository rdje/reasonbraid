import copy
import gzip
import hashlib
import io
from pathlib import Path
import sys
import tarfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_apk_contract as probe
import harness_gzip_stream as framing
from harness_private_store import Refused


def record(name, kind, body=b"", target="", checksum=None):
    entry = tarfile.TarInfo(name)
    entry.type, entry.mode, entry.mtime, entry.linkname = kind, 0o755, 123, target
    entry.size = len(body)
    entry.pax_headers = {"atime": "0", "ctime": "0"}
    if checksum is not None: entry.pax_headers["APK-TOOLS.checksum.SHA1"] = checksum
    return entry.tobuf(format=tarfile.PAX_FORMAT, encoding="ascii", errors="strict") + body + bytes(-len(body) % 512)


def fixture(checksum=None):
    signature = record(".SIGN.RSA.fixture.pub", tarfile.REGTYPE, b"sig")
    info = b"pkgname = e2fsprogs\npkgver = 1.47.4-r0\narch = aarch64\ndatahash = " + b"a" * 64 + b"\n"
    control = record(".PKGINFO", tarfile.REGTYPE, info)
    checksum = hashlib.sha1(b"abc", usedforsecurity=False).hexdigest() if checksum is None else checksum
    payload = (record("usr", tarfile.DIRTYPE) + record("usr/bin", tarfile.DIRTYPE)
               + record("usr/bin/tool", tarfile.REGTYPE, b"abc", checksum=checksum)
               + record("usr/bin/link", tarfile.SYMTYPE, target="tool") + bytes(1024))
    return b"".join(gzip.compress(section) for section in (signature, control, payload))


def reader(data, **options):
    limits = {"compressed_bytes": len(data), "maximum_expanded_bytes": 1024 * 1024,
              "maximum_members": 3, "deadline": time.monotonic() + 5, "cancel": lambda: False}
    limits.update(options)
    return framing.Reader(io.BytesIO(data), **limits)


def censuses(data):
    a, b = io.BytesIO(), io.BytesIO()
    return probe.raw_census(reader(data), a), probe.logical_census(reader(data), b), a.getvalue(), b.getvalue()


def qualified(raw, logical):
    result = {"scope": "native-pinned-apk-public-contract-census", "host_profile": "darwin-27.0-arm64", "packages": {},
              "strict_parser_qualified": False, "signature_verified": False, "image_qualified": False,
              "launch_qualified": False, "vm_children": 0, "provider_calls": 0}
    for name, pin in probe.PACKAGES.items():
        a, b = copy.deepcopy(raw), copy.deepcopy(logical)
        for part in (a, b):
            part["package_info"]["pkgname"] = name[:-4]
            part["gzip"]["compressed_read_bytes"] = pin[0]
        child = {"outcome": "completed", "child_exit": 0, "direct_child_reaped": True, "group_signals_confirmed": True,
                 "output_complete": True, "final_cpu_observed": True, "strength": "monitored",
                 "accounting_scope": "trusted-direct-process", "hard_caps": False, "launch_qualified": False,
                 "cpu_observed_seconds": 0.1, "footprint_max_observed_bytes": 1000000, "sample_count": 2,
                 "cpu_guard_seconds": 10, "footprint_guard_bytes": 128 * 1024 * 1024,
                 "peak_memory_bytes": None, "process_tree_cpu_seconds": None, "process_tree_memory_bytes": None}
        value = {"name": name, "input_bytes": pin[0], "input_sha256": pin[1], "raw": a, "logical": b,
                 "strict_parser_qualified": False, "signature_verified": False, "image_qualified": False, "launch_qualified": False,
                 "storage": {"launch_qualified": False, "reserved_logical_bytes": 2 * probe.DATASET_MAX,
                             "files": [{"name": kind + ".jsonl", "state": "complete", "logical_bytes": 1024}
                                       for kind in ("raw", "logical")]}}
        result["packages"][name] = {"census": value, "child": child, "stderr_empty": True, "private_datasets_byte_equal": True}
    return result


class ApkContractControls(unittest.TestCase):
    def test_raw_public_datasets_and_three_inert_sections_agree(self):
        raw, logical, a, b = censuses(fixture())
        self.assertEqual(a, b)
        for key in ("entries", "body_bytes", "decoded_bytes", "decoded_sha256", "dataset_sha256", "pax_keywords", "package_info"):
            self.assertEqual(raw[key], logical[key])
        self.assertEqual(raw["regular_sha1_fields"], raw["regular_sha1_matches"])
        self.assertEqual([section["kinds"] for section in raw["sections"]], [{"signature": 1}, {"control": 1}, {"data": 4}])
        self.assertEqual(raw["observed_pax_times"], {"atime": ["0"], "ctime": ["0"]})

    def test_bad_regular_checksum_cannot_qualify(self):
        raw, logical, _, _ = censuses(fixture(checksum="0" * 40))
        self.assertEqual(raw["regular_sha1_fields"], 1); self.assertEqual(raw["regular_sha1_matches"], 0)
        self.assertFalse(probe.qualifies(qualified(raw, logical)))

    def test_crc_truncation_extra_member_and_expansion_refuse_provisional_data(self):
        data = fixture()
        corrupt = bytearray(data); corrupt[-8] ^= 1
        for invalid in (bytes(corrupt), data[:-1], data + gzip.compress(b"extra")):
            with self.assertRaises(Refused): probe.raw_census(reader(invalid), io.BytesIO())
        with self.assertRaises(Refused):
            probe.raw_census(reader(data, maximum_expanded_bytes=1024), io.BytesIO())

    def test_bounded_pax_records_refuse_duplicate_overlong_or_bad_framing(self):
        self.assertEqual(probe.pax_rows(b"11 atime=0\n"), {"atime": "0"})
        for invalid in (b"11 atime=0\n11 atime=0\n", b"12 atime=0\n", b"11 atime=0!", b"bad", b"x" * 16385):
            with self.assertRaises(Refused): probe.pax_rows(invalid)

    def test_pkginfo_selects_identity_only_and_refuses_duplicate_and_bounds(self):
        self.assertEqual(probe.package_info(b"# public comment\npkgname = x\nurl = ignored\n"), {"pkgname": "x"})
        for data in (b"\xff", b"bad framing", b"pkgname = x\npkgname = y\n", b"x" * 16385):
            with self.assertRaises(Refused): probe.package_info(data)

    def test_native_judge_consumes_sections_integrity_and_typed_child_results(self):
        raw, logical, _, _ = censuses(fixture()); result = qualified(raw, logical)
        self.assertTrue(probe.qualifies(result))
        for section, key, bad in (("child", "child_exit", False), ("child", "direct_child_reaped", False),
                                  ("child", "cpu_guard_seconds", True), ("child", "peak_memory_bytes", 0),
                                  ("raw", "regular_sha1_matches", True), ("raw", "decoded_bytes", True),
                                  ("raw", "pax_keywords", []), ("logical", "dataset_sha256", "b" * 64),
                                  ("row", "private_datasets_byte_equal", False)):
            forged = copy.deepcopy(result); forged["apk_contract_qualified"] = True
            row = forged["packages"]["e2fsprogs.apk"]
            target = row if section == "row" else row["child"] if section == "child" else row["census"][section]
            target[key] = bad
            self.assertFalse(probe.qualifies(forged), (section, key))
        forged = copy.deepcopy(result); forged["packages"]["e2fsprogs.apk"]["census"]["raw"]["sections"][2]["start"] += 1
        self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({"apk_contract_qualified": True}))


if __name__ == "__main__": unittest.main()
