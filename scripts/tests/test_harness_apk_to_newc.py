import hashlib
from pathlib import Path
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_apk_stream as apk
import harness_tar_to_newc as codec
from harness_private_store import Refused
import test_harness_tar_to_newc as fixtures
from test_harness_apk_stream import package, payload


class ApkToNewcControls(unittest.TestCase):
    def setUp(self):
        self.fixture = fixtures.TarToNewcControls()
        self.fixture.setUp()

    def tearDown(self):
        self.fixture.tearDown()

    def convert(self, asset, **options):
        return self.fixture.convert(asset, apk_package="e2fsprogs", **options)

    def test_selected_rows_only_complete_two_pins_and_independent_fields(self):
        with self.fixture.asset(package()) as asset:
            source = codec.scan(asset, deadline=time.monotonic() + 5, cancel=lambda: False, apk_package="e2fsprogs")
            result = self.convert(asset)
        self.assertEqual(result["scope"], "two-pass-pinned-apk-to-private-newc")
        self.assertEqual((result["entries"], result["file_body_bytes"]), (4, 3))
        self.assertEqual(result["source_dataset_sha256"], source.dataset_digest)
        self.assertEqual(result["readback"]["represented_dataset_sha256"], source.dataset_digest)
        self.assertTrue(result["source_identity_qualified"])
        for phase in ("first_pass", "second_pass"):
            proof = result[phase]
            self.assertTrue(proof["apk"]["complete"])
            self.assertEqual(proof["apk"]["regular_body_sha1_verified"], 1)
            self.assertEqual(proof["apk"]["symlink_target_sha1_verified"], 1)
            self.assertEqual(proof["gzip"]["compressed_consumed_bytes"], result["source_bytes"])
        output = self.fixture.work.read_file("archive.cpio")
        self.assertNotIn(b".PKGINFO", output); self.assertNotIn(apk.SIGNATURE.encode(), output)
        self.assertIn(b"TRAILER!!!", output)
        self.assertEqual(hashlib.sha256(output).hexdigest(), result["readback"]["sha256"])
        for flag in ("signature_verified", "image_qualified", "launch_qualified"):
            self.assertFalse(result[flag])

    def test_invalid_apk_effect_before_output_creation(self):
        with self.fixture.asset(package(info={"datahash": "0" * 64})) as asset:
            with self.assertRaises(Refused): self.convert(asset)
        self.assertEqual(self.fixture.files.receipt()["files"], [])

    def test_bad_link_checksum_before_output_creation(self):
        with self.fixture.asset(package(payload(link_checksum="0" * 40))) as asset:
            with self.assertRaises(Refused): self.convert(asset)
        self.assertEqual(self.fixture.files.receipt()["files"], [])

    def test_second_payload_disagreement_retains_partial_without_trailer(self):
        original, calls = apk.Reader.read_body, 0
        def changed(reader, size):
            nonlocal calls
            data = original(reader, size)
            if data:
                calls += 1
                if calls == 2: return bytes([data[0] ^ 1]) + data[1:]
            return data
        with self.fixture.asset(package()) as asset, mock.patch.object(apk.Reader, "read_body", changed):
            with self.assertRaisesRegex(Refused, "second-pass body"): self.convert(asset)
        output = self.fixture.work.read_file("archive.cpio")
        self.assertGreater(len(output), 0); self.assertNotIn(b"TRAILER!!!", output)
        self.assertEqual(self.fixture.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_second_complete_apk_pin_still_precedes_trailer(self):
        original, calls = codec.PinnedSource.verify, 0
        def refused(source):
            nonlocal calls
            calls += 1
            if calls == 2: raise Refused("second complete APK pin disagrees")
            return original(source)
        with self.fixture.asset(package()) as asset, mock.patch.object(codec.PinnedSource, "verify", refused):
            with self.assertRaisesRegex(Refused, "APK pin"): self.convert(asset)
        self.assertNotIn(b"TRAILER!!!", self.fixture.work.read_file("archive.cpio"))
        self.assertEqual(self.fixture.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_cancel_after_private_prefix_keeps_incomplete_evidence(self):
        def cancelled():
            entry = self.fixture.files.entries.get("archive.cpio")
            return bool(entry and entry["known_written_bytes"] > 150)
        with self.fixture.asset(package()) as asset:
            with self.assertRaises(Refused): self.convert(asset, cancel=cancelled)
        self.assertNotIn(b"TRAILER!!!", self.fixture.work.read_file("archive.cpio"))
        self.assertEqual(self.fixture.files.receipt()["files"][0]["state"], "retained-incomplete")

    def test_invalid_selector_refuses_before_scan_or_creation(self):
        with self.fixture.asset(package()) as asset, mock.patch.object(codec, "scan") as scan:
            for selector in (True, [], "unknown"):
                with self.assertRaises(Refused): self.fixture.convert(asset, apk_package=selector)
            scan.assert_not_called()
        self.assertEqual(self.fixture.files.receipt()["files"], [])


if __name__ == "__main__": unittest.main()
