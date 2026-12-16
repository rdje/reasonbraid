"""Native private-storage boundaries, including inherited ACL and held parents."""

from contextlib import contextmanager
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
from project_env import local_directory


@contextmanager
def fixture():
    parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=parent) as name:
        path = Path(name)
        with store.Directory.root(path) as root:
            yield path, root


class PrivateStoreControls(unittest.TestCase):
    def test_private_creation_bounded_read_and_permissive_umask(self):
        with fixture() as (path, root):
            previous = os.umask(0)
            try:
                with root.walk("attempt", create=True, private=True) as attempt:
                    attempt.create_file("request.json", b"synthetic")
                    self.assertEqual(attempt.read_file("request.json"), b"synthetic")
                    self.assertEqual((path / "attempt").stat().st_mode & 0o777, 0o700)
                    self.assertEqual((path / "attempt/request.json").stat().st_mode & 0o777, 0o600)
                    self.assertTrue(attempt.still_named_by(root))
                    with self.assertRaises(store.Refused):
                        attempt.read_file("request.json", maximum=3)
                    with self.assertRaises(FileExistsError):
                        attempt.create_file("request.json", b"replacement")
                    self.assertEqual(attempt.read_file("request.json"), b"synthetic")
            finally:
                os.umask(previous)

    def test_symlink_nonregular_hardlink_mode_and_git_boundary_refuse(self):
        with fixture() as (path, root):
            with root.walk("attempt", create=True, private=True) as attempt:
                attempt.create_file("known", b"known")
                (path / "alias").symlink_to(path / "attempt", target_is_directory=True)
                for relative in ("alias", "../attempt", "/attempt", ".git", "attempt//child"):
                    with self.assertRaises((OSError, store.Refused)):
                        root.walk(relative, private=True)
                (path / "attempt/redirect").symlink_to(path / "attempt/known")
                os.mkfifo(path / "attempt/pipe", mode=0o600)
                for name in ("redirect", "pipe"):
                    with self.assertRaises((OSError, store.Refused)):
                        attempt.read_file(name)
                os.link(path / "attempt/known", path / "attempt/other-link")
                with self.assertRaises(store.Refused):
                    attempt.read_file("known")
                (path / "attempt/other-link").unlink()
                (path / "attempt/known").chmod(0o644)
                with self.assertRaises(store.Refused):
                    attempt.read_file("known")
            (path / "nested").mkdir(mode=0o700)
            (path / "nested/.git").write_text("synthetic Git boundary marker")
            with self.assertRaises(store.Refused):
                root.walk("nested", private=True)
            with self.assertRaises(store.Refused):
                store.Directory.root(store.ROOT.parent)

    def test_late_synthetic_git_marker_refuses_existing_handle_before_bytes(self):
        with fixture() as (path, root):
            with root.walk("attempt", create=True, private=True) as attempt:
                (path / "attempt/.git").write_text("synthetic invalid marker, not another repository")
                with self.assertRaises(store.Refused):
                    attempt.create_file("refused", b"no bytes")
                self.assertFalse((path / "attempt/refused").exists())
                with self.assertRaises(store.Refused):
                    attempt.walk("child", create=True, private=True)
                self.assertFalse((path / "attempt/child").exists())

    def test_replaced_parent_cannot_redirect_write_and_name_binding_is_false(self):
        with fixture() as (path, root):
            with root.walk("attempt", create=True, private=True) as attempt:
                (path / "attempt").rename(path / "retained")
                (path / "attempt").mkdir(mode=0o700)
                attempt.create_file("result", b"original held directory")
                self.assertEqual((path / "retained/result").read_bytes(), b"original held directory")
                self.assertFalse((path / "attempt/result").exists())
                self.assertFalse(attempt.still_named_by(root))

    def test_file_change_during_read_and_closed_handle_refuse(self):
        with fixture() as (path, root):
            attempt = root.walk("attempt", create=True, private=True)
            try:
                attempt.create_file("result", b"old")
                with self.assertRaises(store.Refused):
                    with attempt._reader("result") as reader:
                        self.assertEqual(reader.read(), b"old")
                        (path / "attempt/result").write_bytes(b"larger changed file")
            finally:
                attempt.close()
            with self.assertRaises(store.Refused):
                attempt.create_file("after-close", b"no write")
            for value in (True, 0, -1, store.MAX_BYTES + 1):
                with self.assertRaises(store.Refused):
                    store.size_limit(value)

    def test_refused_objects_preserve_mode_and_close_owned_descriptors(self):
        with fixture() as (path, root):
            (path / "public").mkdir(mode=0o755)
            (path / "public").chmod(0o755)
            opened = []
            real_open = os.open

            def tracked_open(*args, **kwargs):
                fd = real_open(*args, **kwargs)
                opened.append(fd)
                return fd

            with mock.patch.object(store.os, "open", side_effect=tracked_open):
                with self.assertRaises(store.Refused):
                    root.walk("public", private=True)
            self.assertEqual((path / "public").stat().st_mode & 0o777, 0o755)
            self.assertEqual(len(opened), 1)
            with self.assertRaises(OSError):
                os.fstat(opened[0])
            with self.assertRaises(store.Refused):
                store.validate(root.fd, root.device + 1, directory=True, private=False)
            with mock.patch.object(store.os, "geteuid", return_value=os.geteuid() + 1):
                with self.assertRaises(store.Refused):
                    root.walk("public")
            with mock.patch.object(store.sys, "platform", "unqualified"):
                with self.assertRaises(store.Refused):
                    store.Directory.root()

    @unittest.skipUnless(sys.platform == "darwin", "native ACL ABI control requires macOS")
    def test_unavailable_native_acl_check_refuses_before_bytes(self):
        with fixture() as (path, root):
            with root.walk("attempt", create=True, private=True) as attempt:
                library = mock.Mock()
                library.acl_get_fd.return_value = None
                library.acl_free.return_value = 0
                # A null handle without ENOENT is unknown, not an absent ACL.
                with mock.patch.object(store, "_darwin_acl_library", return_value=library):
                    with self.assertRaisesRegex(store.Refused, "check unavailable"):
                        attempt.create_file("unknown-acl", b"no bytes")
                library.acl_free.assert_not_called()
                self.assertFalse((path / "attempt/unknown-acl").exists())

    @unittest.skipUnless(sys.platform == "darwin", "native extended ACL control requires macOS")
    def test_acl_inherited_between_check_and_create_refuses_before_first_byte(self):
        with fixture() as (path, root):
            with root.walk("attempt", create=True, private=True) as attempt:
                real_open = os.open

                def inherited_open(name, flags, *args, **kwargs):
                    if name == "payload" and flags & os.O_CREAT:
                        subprocess.run(["/bin/chmod", "+a",
                                        "everyone allow read,readattr,file_inherit,directory_inherit,only_inherit",
                                        "attempt"], cwd=path, check=True, capture_output=True)
                    return real_open(name, flags, *args, **kwargs)

                with mock.patch.object(store.os, "open", side_effect=inherited_open):
                    with self.assertRaisesRegex(store.Refused, "extended ACL"):
                        attempt.create_file("payload", b"synthetic protected bytes")
                self.assertEqual((path / "attempt/payload").stat().st_size, 0)
                self.assertEqual((path / "attempt/payload").stat().st_mode & 0o777, 0o600)
                # Independent public CLI verifies the new file retained its
                # inherited ACL; the helper refused, it did not strip the ACL.
                result = subprocess.run(["/bin/ls", "-le", "attempt/payload"], cwd=path,
                                        capture_output=True, text=True, check=True)
                self.assertIn("inherited", result.stdout)
                with self.assertRaises(store.Refused):
                    attempt.create_file("second", b"no write")
                self.assertFalse((path / "attempt/second").exists())


if __name__ == "__main__":
    unittest.main()
