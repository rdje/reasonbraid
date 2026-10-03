import gzip
import hashlib
import io
from pathlib import Path
import sys
import tarfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_apk_stream as apk
import harness_gzip_stream as gzip_stream
import harness_tar_stream as tar
from harness_private_store import Refused
from test_harness_gzip_stream import ShortSource


def record(name, kind=tarfile.REGTYPE, body=b"", target="", pax=None):
    entry = tarfile.TarInfo(name)
    entry.type, entry.mode, entry.uid, entry.gid = kind, 0o755, 17, 23
    entry.mtime, entry.size, entry.linkname = 123, len(body), target
    entry.pax_headers = {"atime": "0", "ctime": "0"} if pax is None else pax
    return entry.tobuf(format=tarfile.PAX_FORMAT, encoding="ascii", errors="strict") + body + bytes(-len(body) % 512)


def payload(*, checksum=None, pax=None, name="usr/bin/tool", target="tool", link_checksum=None):
    fields = {"atime": "0", "ctime": "0", apk.CHECKSUM: hashlib.sha1(b"abc", usedforsecurity=False).hexdigest()}
    if checksum is not None: fields[apk.CHECKSUM] = checksum
    if pax is not None: fields = pax
    link_fields = {"atime": "0", "ctime": "0", apk.CHECKSUM:
                   hashlib.sha1(target.encode("ascii"), usedforsecurity=False).hexdigest() if link_checksum is None else link_checksum}
    return (record("usr", tarfile.DIRTYPE) + record("usr/bin", tarfile.DIRTYPE)
            + record(name, body=b"abc", pax=fields)
            + record("usr/bin/link", tarfile.SYMTYPE, target=target, pax=link_fields) + bytes(1024))


def package(data=None, *, info=None, signature=apk.SIGNATURE, control=".PKGINFO", boundary_shift=False):
    body = payload() if data is None else data
    compressed = gzip.compress(body, mtime=0)
    selected = {"pkgname": "e2fsprogs", "pkgver": "1.47.4-r0", "arch": "aarch64", "datahash": hashlib.sha256(compressed).hexdigest()}
    if info: selected.update(info)
    text = "".join(f"{key} = {value}\n" for key, value in selected.items()).encode()
    first, second = record(signature, body=b"sig"), record(control, body=text)
    if boundary_shift: first, second = first + second[:512], second[512:]
    return gzip.compress(first, mtime=0) + gzip.compress(second, mtime=0) + compressed


def reader(encoded, **options):
    source = gzip_stream.Reader(ShortSource(encoded), compressed_bytes=len(encoded), maximum_expanded_bytes=apk.MAX_EXPANDED,
                               maximum_members=3, deadline=time.monotonic() + 5, cancel=lambda: False)
    settings = {"package_name": "e2fsprogs", "deadline": time.monotonic() + 5, "cancel": lambda: False}
    settings.update(options)
    return apk.Reader(source, **settings)


def drain(source):
    entries, digests = [], []
    while True:
        entry = source.next_entry()
        if entry is None: return entries, digests
        digest = hashlib.sha256()
        while True:
            chunk = source.read_body(2)
            if not chunk: break
            digest.update(chunk)
        entries.append(entry); digests.append(digest.hexdigest())


class ApkStreamControls(unittest.TestCase):
    def refuses(self, encoded):
        source = reader(encoded)
        with self.assertRaises(Refused): drain(source)
        self.assertTrue(source.receipt()["refused"])
        self.assertFalse(source.receipt()["complete"])
        with self.assertRaises(Refused): source.next_entry()
        return source

    def test_selects_guest_data_preserves_fields_and_settles_full_source(self):
        source = reader(package()); entries, digests = drain(source)
        self.assertEqual([e.name for e in entries], ["usr", "usr/bin", "usr/bin/tool", "usr/bin/link"])
        self.assertTrue(all((e.mode, e.uid, e.gid, e.mtime_ns) == (0o755, 17, 23, 123000000000) for e in entries))
        self.assertEqual(entries[-1].target, "tool")
        self.assertEqual(digests[2], hashlib.sha256(b"abc").hexdigest())
        self.assertTrue(source.receipt()["complete"])
        self.assertEqual((source.receipt()["regular_body_sha1_fields"], source.receipt()["regular_body_sha1_verified"]), (1, 1))
        self.assertEqual((source.receipt()["symlink_target_sha1_fields"], source.receipt()["symlink_target_sha1_verified"]), (1, 1))
        for flag in ("signature_verified", "source_identity_qualified", "image_qualified", "launch_qualified"):
            self.assertFalse(source.receipt()[flag])
        self.assertIsNone(source.next_entry())

    def test_default_tar_policy_still_refuses_apk_pax(self):
        data = record("usr", tarfile.DIRTYPE) + bytes(1024)
        source = tar.Reader(io.BytesIO(data), maximum_archive_bytes=65536, maximum_body_bytes=65536,
                            maximum_entries=32, maximum_headers=64, maximum_metadata_bytes=16384,
                            deadline=time.monotonic() + 5, cancel=lambda: False)
        with self.assertRaises(Refused): source.next_entry()

    def test_symlink_checksum_is_literal_target_not_regular_referent_or_empty_body(self):
        source = reader(package()); entries, _ = drain(source)
        self.assertEqual(entries[-1].size, 0)
        self.assertTrue(source.receipt()["complete"])
        for invalid in (hashlib.sha1(b"abc", usedforsecurity=False).hexdigest(),
                        hashlib.sha1(b"", usedforsecurity=False).hexdigest()):
            self.refuses(package(payload(link_checksum=invalid)))

    def test_checksum_mismatch_missing_invalid_and_nonregular_refuse(self):
        self.refuses(package(payload(checksum="0" * 40)))
        self.refuses(package(payload(checksum="G" * 40)))
        self.refuses(package(payload(pax={"atime": "0", "ctime": "0"})))
        data = record("usr", tarfile.DIRTYPE, pax={"atime": "0", "ctime": "0", apk.CHECKSUM: "a" * 40}) + bytes(1024)
        self.refuses(package(data))

    def test_zero_time_policy_and_unknown_metadata_refuse(self):
        for fields in ({"atime": "1", "ctime": "0", apk.CHECKSUM: "a" * 40},
                       {"atime": "0", "ctime": "0", "mtime": "123"},
                       {"atime": "0"}, {}, {"atime": "0", "ctime": "0", "path": "other"}):
            self.refuses(package(payload(pax=fields)))

    def test_signature_control_scripts_and_repeated_metadata_refuse(self):
        self.refuses(package(signature=".SIGN.RSA.other.pub"))
        self.refuses(package(control=".pre-install"))
        self.refuses(package(payload(name=".post-install")))
        self.refuses(package(payload(name=".PKGINFO")))

    def test_package_identity_and_declared_datahash_refuse(self):
        for info in ({"pkgname": "other"}, {"pkgver": "other"}, {"arch": "x86_64"}, {"datahash": "0" * 64}):
            self.refuses(package(info=info))

    def test_section_boundary_crossing_refuses_even_when_tar_and_datahash_agree(self):
        self.refuses(package(boundary_shift=True))

    def test_crc_truncation_fourth_member_and_provisional_checksum_settlement(self):
        encoded = package(); corrupt = bytearray(encoded); corrupt[-8] ^= 1
        for invalid in (bytes(corrupt), encoded[:-1], encoded + gzip.compress(b"fourth", mtime=0)):
            self.refuses(invalid)
        source = reader(package(payload(checksum="0" * 40)))
        self.assertEqual(source.next_entry().name, "usr"); self.assertEqual(source.next_entry().name, "usr/bin")
        self.assertEqual(source.next_entry().name, "usr/bin/tool")
        self.assertEqual(source.read_body(3), b"abc")
        self.assertFalse(source.receipt()["complete"])
        with self.assertRaises(Refused): source.next_entry()

    def test_paths_and_links_are_guest_only_and_unknown_kinds_refuse(self):
        self.refuses(package(payload(name="../escape")))
        self.refuses(package(payload(target="../../../escape")))
        source = reader(package(payload(target="/usr/bin/tool")))
        entries, _ = drain(source); self.assertEqual(entries[-1].target, "/usr/bin/tool")
        special = record("usr/socket", tarfile.FIFOTYPE) + bytes(1024)
        self.refuses(package(special))

    def test_invalid_admission_precancel_and_partial_body_obligation(self):
        encoded = package()
        for name in ([], True, "unknown"):
            with self.assertRaises(Refused): reader(encoded, package_name=name)
        with self.assertRaises(Refused): reader(encoded, cancel=lambda: True)
        source = reader(encoded)
        source.next_entry(); source.next_entry(); source.next_entry()
        self.assertEqual(source.read_body(1), b"a")
        with self.assertRaises(Refused): source.next_entry()


if __name__ == "__main__": unittest.main()
