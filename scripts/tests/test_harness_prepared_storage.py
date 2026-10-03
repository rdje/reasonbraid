import gzip
import os
from pathlib import Path
import pwd
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_prepared_storage as prepared
from project_env import local_directory


class PreparedStorageControls(unittest.TestCase):
    def setUp(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        self.temporary = tempfile.TemporaryDirectory(dir=parent)
        self.path = Path(self.temporary.name)
        self.root = store.Directory.root(self.path)
        self.work = self.root.walk("attempt", create=True, private=True)

    def tearDown(self):
        self.work.close(); self.root.close(); self.temporary.cleanup()

    def files(self, maximum=100, count=3):
        return prepared.PreparedFiles(self.work, maximum_logical_bytes=maximum, maximum_files=count)

    def test_streamed_private_bytes_sync_and_gzip_file_contract(self):
        files = self.files(4096)
        with files.file("body", maximum=32) as output:
            self.assertEqual(output.write(b"first"), 5)
            self.assertEqual(output.write(b"second"), 6)
            self.assertEqual(output.tell(), 11)
            fd = output.fd
        self.assertTrue(output.closed)
        with self.assertRaises(OSError):
            os.fstat(fd)
        self.assertEqual((self.path / "attempt/body").read_bytes(), b"firstsecond")
        self.assertEqual((self.path / "attempt/body").stat().st_mode & 0o777, 0o600)
        with files.file("compressed", maximum=1024) as compressed:
            with gzip.GzipFile(fileobj=compressed, mode="wb", filename="", mtime=0) as encoded:
                for _ in range(16):
                    encoded.write(b"bounded" * 128)
        self.assertEqual(gzip.decompress((self.path / "attempt/compressed").read_bytes()), b"bounded" * 128 * 16)
        receipt = files.receipt()
        self.assertEqual(receipt["reserved_logical_bytes"], 1056)
        self.assertIsNone(receipt["physical_volume_limit"])
        self.assertIsNone(receipt["filesystem_metadata_bytes"])
        self.assertFalse(receipt["launch_qualified"])
        self.assertEqual(receipt["files"][0]["logical_bytes"], 11)
        self.assertEqual(receipt["files"][0]["allocated_file_blocks_bytes"],
                         (self.path / "attempt/body").stat().st_blocks * 512)

    def test_chunk_file_and_aggregate_limits_refuse_before_io(self):
        files = self.files(6, 1)
        with files.file("body", maximum=6) as output:
            output.write(b"abc")
            with mock.patch.object(prepared.os, "write") as write:
                for data in (b"toolong", b"x" * (prepared.MAX_CHUNK + 1), "text"):
                    with self.assertRaises(store.Refused):
                        output.write(data)
                write.assert_not_called()
            output.write(b"def")
        with mock.patch.object(prepared.os, "open") as create:
            with self.assertRaises(store.Refused):
                with files.file("second", maximum=1):
                    self.fail("over aggregate/file admission")
            create.assert_not_called()
        self.assertEqual((self.path / "attempt/body").read_bytes(), b"abcdef")
        # Exercise aggregate and count refusal separately, rather than one
        # case exceeding both and failing to distinguish them.
        for total, count, name in ((6, 3, "aggregate"), (100, 1, "filecount")):
            separate = self.files(total, count)
            with separate.file(name, maximum=6) as output:
                output.write(b"x")
            with mock.patch.object(prepared.os, "open") as create:
                with self.assertRaises(store.Refused):
                    with separate.file(name + "-second", maximum=1):
                        pass
                create.assert_not_called()
        for total, count in ((True, 1), (0, 1), (prepared.MAX_TOTAL + 1, 1), (1, True), (1, 17)):
            with self.assertRaises(store.Refused):
                prepared.PreparedFiles(self.work, maximum_logical_bytes=total, maximum_files=count)
        for maximum in (True, 0, prepared.MAX_FILE + 1):
            with self.assertRaises(store.Refused):
                with self.files().file("invalid", maximum=maximum):
                    pass

    def test_existing_files_and_failed_reservations_are_preserved_not_refunded(self):
        self.work.create_file("existing", b"operator")
        original = (self.path / "attempt/existing").stat()
        files = self.files(100, 1)
        with self.assertRaises(FileExistsError):
            with files.file("existing", maximum=100):
                pass
        self.assertEqual((self.path / "attempt/existing").read_bytes(), b"operator")
        self.assertEqual((self.path / "attempt/existing").stat().st_ino, original.st_ino)
        self.assertEqual(files.receipt()["reserved_logical_bytes"], 100)
        self.assertEqual(files.receipt()["files"][0]["state"], "creation-unconfirmed")
        with self.assertRaises(store.Refused):
            with files.file("different", maximum=1):
                pass
        for name in ("../outside", ".git", "nested/name"):
            with self.assertRaises(store.Refused):
                with self.files().file(name, maximum=10):
                    pass

    def test_sparse_logical_length_is_bounded_before_truncate_and_not_written_bytes(self):
        files = self.files(2 * 1024 * 1024)
        with files.file("disk", maximum=1024 * 1024) as output:
            with mock.patch.object(prepared.os, "ftruncate") as truncate:
                for length in (True, 0, -1, 1024 * 1024 + 1):
                    with self.assertRaises(store.Refused):
                        output.truncate_sparse(length)
                truncate.assert_not_called()
            output.truncate_sparse(1024 * 1024)
            with self.assertRaises(store.Refused):
                output.write(b"unexpected")
        entry = files.receipt()["files"][0]
        self.assertEqual(entry["logical_bytes"], 1024 * 1024)
        self.assertEqual(entry["known_written_bytes"], 0)
        self.assertEqual((self.path / "attempt/disk").stat().st_size, 1024 * 1024)
        self.assertEqual(entry["allocated_file_blocks_bytes"],
                         (self.path / "attempt/disk").stat().st_blocks * 512)

    def test_replaced_parent_writes_only_original_descriptor(self):
        files = self.files()
        (self.path / "attempt").rename(self.path / "held")
        (self.path / "attempt").mkdir(mode=0o700)
        with files.file("body", maximum=32) as output:
            output.write(b"held original")
        self.assertEqual((self.path / "held/body").read_bytes(), b"held original")
        self.assertFalse((self.path / "attempt/body").exists())
        self.assertFalse(self.work.still_named_by(self.root))

    def test_external_file_link_mode_bytes_cursor_and_late_git_marker_refuse(self):
        for mutation in ("link", "mode", "bytes", "cursor", "git"):
            files = self.files()
            with self.assertRaises(store.Refused):
                with files.file(mutation, maximum=32) as output:
                    output.write(b"partial")
                    path = self.path / "attempt" / mutation
                    if mutation == "link":
                        os.link(path, self.path / "alias")
                    elif mutation == "mode":
                        path.chmod(0o644)
                    elif mutation == "bytes":
                        path.write_bytes(b"changed")
                    elif mutation == "cursor":
                        os.lseek(output.fd, 0, os.SEEK_SET)
                    else:
                        (self.path / "attempt/.git").write_text("synthetic invalid marker, not another repo")
                    output.write(b"refused")
            self.assertTrue(output.closed)
            if mutation == "link":
                (self.path / "alias").unlink()
            if mutation == "git":
                (self.path / "attempt/.git").unlink()
            self.assertEqual(files.receipt()["files"][0]["state"], "retained-incomplete")
            self.assertIsNone(files.receipt()["files"][0]["logical_bytes"])

    def test_partial_write_failure_retains_evidence_and_closes_descriptor(self):
        files = self.files()
        real_write, calls = prepared.os.write, []
        with self.assertRaises(OSError):
            with files.file("partial", maximum=32) as output:
                fd = output.fd
                def partial_write(target, data):
                    self.assertEqual(target, fd)
                    calls.append(len(data))
                    if len(calls) == 1:
                        return real_write(target, data[:2])
                    raise OSError("synthetic IO failure")
                with mock.patch.object(prepared.os, "write", side_effect=partial_write):
                    output.write(b"abcdef")
        self.assertEqual((self.path / "attempt/partial").read_bytes(), b"ab")
        self.assertTrue(output.closed)
        with self.assertRaises(OSError):
            os.fstat(fd)
        entry = files.receipt()["files"][0]
        self.assertEqual(entry["known_written_bytes"], 2)
        self.assertEqual(entry["state"], "retained-incomplete")
        self.assertIsNone(entry["logical_bytes"])

    @unittest.skipUnless(sys.platform == "darwin", "native Darwin inherited ACL control")
    def test_actual_inherited_acl_refuses_before_first_byte(self):
        files = self.files()
        real_open, installed = prepared.os.open, []
        username = pwd.getpwuid(os.geteuid()).pw_name
        def inherited(name, flags, *args, **kwargs):
            if name == "acl" and flags & os.O_EXCL:
                subprocess.run(["/bin/chmod", "+a", "user:" + username + " allow read,write,file_inherit",
                                str(self.path / "attempt")], check=True, capture_output=True)
                installed.append(True)
            return real_open(name, flags, *args, **kwargs)
        try:
            with mock.patch.object(prepared.os, "open", side_effect=inherited):
                with self.assertRaisesRegex(store.Refused, "ACL"):
                    with files.file("acl", maximum=32) as output:
                        output.write(b"must not be written")
            self.assertEqual(installed, [True])
            metadata = (self.path / "attempt/acl").stat()
            self.assertEqual(metadata.st_size, 0)
            self.assertEqual(metadata.st_mode & 0o777, 0o600)
            native = subprocess.run(["/bin/ls", "-le", str(self.path / "attempt/acl")],
                                    check=True, capture_output=True, text=True)
            self.assertIn("inherited", native.stdout)
        finally:
            subprocess.run(["/bin/chmod", "-N", str(self.path / "attempt")], check=True, capture_output=True)


if __name__ == "__main__":
    unittest.main()
