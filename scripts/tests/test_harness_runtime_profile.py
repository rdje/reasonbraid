"""Protected operator snapshots and held publisher assets, with no workloads."""

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_assets as pins
import harness_private_store as store
import harness_runtime_profile as runtime
from project_env import local_directory

CONTENTS = {"first.bin": b"known first asset", "second.bin": b"known second asset"}
EXPECTED = {name: (len(data), hashlib.sha256(data).hexdigest()) for name, data in CONTENTS.items()}
VALUE = {"version": 1, "profile": pins.PROFILE_ID, "assets": "assets", "attempts": "attempts"}


@contextmanager
def fixture():
    parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=parent) as temporary:
        path = Path(temporary)
        with store.Directory.root(path) as root:
            for name in ("config", "assets", "attempts"):
                with root.walk(name, create=True, private=True) as directory:
                    if name == "config":
                        directory.create_file("profile.json", json.dumps(VALUE).encode())
                    if name == "assets":
                        for filename, data in CONTENTS.items():
                            directory.create_file(filename, data)
        with mock.patch.object(store, "ROOT", path), \
                mock.patch.object(runtime, "supported_host", return_value=True), \
                mock.patch.object(runtime, "ASSETS", EXPECTED), \
                mock.patch("subprocess.Popen") as process:
            yield path, process
            process.assert_not_called()


class RuntimeProfileControls(unittest.TestCase):
    def test_qualified_snapshot_retains_assets_and_closes_descriptors(self):
        with fixture() as (path, _):
            with runtime.QualifiedProfile("config/profile.json") as profile:
                receipt = profile.receipt()
                self.assertFalse(receipt["launch_qualified"])
                self.assertFalse(receipt["runtime_dependencies_qualified"])
                self.assertEqual(receipt["vm_starts"], 0)
                self.assertEqual(receipt["provider_requests"], 0)
                self.assertEqual([a["sha256"] for a in receipt["assets"]],
                                 [EXPECTED[name][1] for name in CONTENTS])
                descriptors = [profile.root.fd, profile.attempts.fd, profile.profile_fd,
                               *[a.fd for a in profile.assets.values()]]
                self.assertFalse(os.get_inheritable(profile.profile_fd))
                self.assertEqual(os.pread(profile.profile_fd, runtime.MAX_PROFILE_BYTES, 0),
                                 (path/'config/profile.json').read_bytes())
                for name, asset in profile.assets.items():
                    self.assertEqual(os.read(asset.fd, 65536), CONTENTS[name])
            for fd in descriptors:
                with self.assertRaises(OSError):
                    os.fstat(fd)
            self.assertEqual(profile.profile_fd, -1)
            with self.assertRaises(store.Refused):
                profile.receipt()
            self.assertEqual(list((path / "attempts").iterdir()), [])

    def test_strict_profile_fields_paths_and_types_refuse(self):
        invalid = [b'[]', b'{}', b'\xff', b'{"version":1,"version":1}',
                   b'{"version":NaN}']
        for field, value in (("version", True), ("profile", "other-runtime"),
                             ("assets", "../assets"), ("assets", "/assets"),
                             ("assets", "assets//child"), ("assets", ".git"),
                             ("assets", "a/" * 17 + "asset"),
                             ("assets", "attempts"), ("attempts", "assets/child"),
                             ("credential", "synthetic"), ("assets", [])):
            invalid.append(json.dumps({**VALUE, field: value}).encode())
        for data in invalid:
            with self.subTest(data=data), self.assertRaises(store.Refused):
                runtime.strict_profile(data)
        with fixture() as (path, _):
            (path / "config/profile.json").write_bytes(b" " * (runtime.MAX_PROFILE_BYTES + 1))
            with self.assertRaises(store.Refused):
                runtime.QualifiedProfile("config/profile.json")

    def test_unsupported_host_refuses_before_profile_or_child(self):
        with mock.patch("subprocess.Popen") as process:
            for operating_system, architecture in (("linux", "arm64"), ("darwin", "x86_64")):
                with mock.patch.object(runtime.sys, "platform", operating_system), \
                        mock.patch.object(runtime.platform, "machine", return_value=architecture), \
                        mock.patch.object(store.os, "open") as opening:
                    with self.assertRaises(store.Refused):
                        runtime.QualifiedProfile("config/profile.json")
                    opening.assert_not_called()
            process.assert_not_called()

    def test_missing_symlink_hardlink_mode_size_digest_and_boundary_refuse(self):
        def mutate(path, state):
            file = path / "assets/second.bin"
            if state == "missing":
                file.unlink()
            elif state == "symlink":
                file.unlink(); file.symlink_to(path / "assets/first.bin")
            elif state == "hardlink":
                os.link(file, path / "assets/extra")
            elif state == "size":
                file.write_bytes(b"short")
            elif state == "digest":
                file.write_bytes(b"x" * len(CONTENTS["second.bin"]))
            elif state == "mode":
                (path / "config/profile.json").chmod(0o644)
            elif state == "asset-mode":
                file.chmod(0o666)
            elif state == "directory":
                (path / "attempts").chmod(0o755)
            elif state == "nested-git":
                (path / "assets/.git").write_text("synthetic boundary")
        for state in ("missing", "symlink", "hardlink", "size", "digest", "mode", "asset-mode",
                      "directory", "nested-git"):
            with self.subTest(state=state), fixture() as (path, _):
                mutate(path, state)
                descriptors = []
                real_open = os.open

                def opened(*args, **kwargs):
                    fd = real_open(*args, **kwargs)
                    descriptors.append(fd)
                    return fd

                with mock.patch.object(store.os, "open", side_effect=opened):
                    with self.assertRaises((store.Refused, OSError)):
                        runtime.QualifiedProfile("config/profile.json")
                # Failed later assets must also release already admitted assets.
                for fd in set(descriptors):
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                self.assertEqual(list((path / "attempts").iterdir()), [])

    def test_changed_asset_and_replaced_directory_refuse_at_consumer_check(self):
        with fixture() as (path, _):
            with runtime.QualifiedProfile("config/profile.json") as profile:
                (path / "assets").rename(path / "retained-assets")
                (path / "assets").mkdir(mode=0o700)
                asset = profile.assets["first.bin"]
                self.assertEqual(os.read(asset.fd, 65536), CONTENTS["first.bin"])
                with self.assertRaisesRegex(store.Refused, "name changed"):
                    profile.check()
        with fixture() as (path, _):
            with runtime.QualifiedProfile("config/profile.json") as profile:
                (path / "assets/first.bin").write_bytes(b"changed")
                with self.assertRaisesRegex(store.Refused, "changed after"):
                    profile.check()

    def test_profile_replacement_content_and_permissions_refuse_after_admission(self):
        for change in ('replacement', 'content', 'mode'):
            with self.subTest(change=change), fixture() as (path, _):
                with runtime.QualifiedProfile('config/profile.json') as profile:
                    profile.check()
                    named = path/'config/profile.json'
                    if change == 'replacement':
                        original = path/'config/original.json'
                        named.rename(original)
                        named.write_bytes(original.read_bytes())
                        named.chmod(0o600)
                        self.assertEqual(named.read_bytes(), original.read_bytes())
                        self.assertNotEqual(named.stat().st_ino, original.stat().st_ino)
                    elif change == 'content':
                        raw = json.dumps({**VALUE, 'version': 2}).encode()
                        self.assertEqual(len(raw), named.stat().st_size)
                        named.write_bytes(raw)
                    else:
                        named.chmod(0o644)
                    with self.assertRaises((store.Refused, OSError)):
                        profile.check()

    def test_file_mutation_during_hash_is_refused(self):
        with fixture() as (path, _):
            real_read, changed = os.read, False

            def changing_read(fd, count):
                nonlocal changed
                data = real_read(fd, count)
                if not changed:
                    changed = True
                    (path / "assets/first.bin").write_bytes(b"z" * len(CONTENTS["first.bin"]))
                return data

            with mock.patch.object(runtime.os, "read", side_effect=changing_read):
                with self.assertRaisesRegex(store.Refused, "changed during"):
                    runtime.QualifiedProfile("config/profile.json")

    def test_runtime_root_relocation_preserves_relative_profile(self):
        with fixture() as (path, _):
            destination = path / "relocated-checkout"
            shutil.copytree(path / "config", destination / "config")
            shutil.copytree(path / "assets", destination / "assets")
            (destination / "attempts").mkdir(mode=0o700)
            destination.chmod(0o700)
            with mock.patch.object(store, "ROOT", destination):
                with runtime.QualifiedProfile("config/profile.json") as profile:
                    self.assertEqual(profile.receipt()["state"], "protected-assets-qualified")
                    self.assertTrue(profile.attempts.still_named_by(profile.root))
            self.assertEqual(list((destination / "attempts").iterdir()), [])


if __name__ == "__main__":
    unittest.main()
