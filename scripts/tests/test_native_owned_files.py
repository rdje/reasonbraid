"""Real native build/cache boundaries and a fixed, non-configurable owner API."""
import copy
import fcntl
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_native_owned_files as build
import harness_native_file as native
from test_harness_private_store import fixture


class NativeOwnedFilesControls(unittest.TestCase):
    def test_directory_factory_and_loaded_image_keep_fixed_readonly_native_owners(self):
        module = native._load(native.identity()[0])
        with fixture() as (path, root), root.walk('work', create=True, private=True):
            owner = module.open_directory_path(str(path / 'work'))
            try:
                self.assertTrue(stat.S_ISDIR(os.fstat(owner.fileno()).st_mode))
                self.assertFalse(os.get_inheritable(owner.fileno()))
                self.assertEqual(fcntl.fcntl(owner.fileno(), fcntl.F_GETFL) & os.O_ACCMODE, os.O_RDONLY)
                for value in (True, 'relative', 'directory\0suffix'):
                    with self.subTest(value=value), self.assertRaises((TypeError, ValueError)):
                        module.open_directory_path(value)
                alias = path / 'alias'
                alias.symlink_to(path / 'work', target_is_directory=True)
                with self.assertRaises(OSError):
                    module.open_directory_path(str(alias))
            finally:
                owner.close()
            self.assertEqual(owner.fileno(), -1)
        self.assertFalse(native._IMAGE.closed)
        self.assertFalse(os.get_inheritable(native._IMAGE.fileno()))
        self.assertEqual(module.__file__, '/dev/fd/' + str(native._IMAGE.fileno()))
        self.assertEqual(fcntl.fcntl(native._IMAGE.fileno(), fcntl.F_GETFL) & os.O_ACCMODE, os.O_RDONLY)
        with self.assertRaisesRegex(ValueError, 'source changed'):
            native._load('0' * 64)

    def test_native_owner_cannot_be_constructed_or_copied_from_descriptor_data(self):
        with fixture() as (_, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', b'synthetic')
            owner = native.open_readonly_at(work.fd, 'body')
            try:
                with self.assertRaises(TypeError):
                    type(owner)()
                with self.assertRaises(TypeError):
                    copy.copy(owner)
                for directory, name in [(True, 'body'), (-1, 'body'), (work.fd, '../body'),
                                        (work.fd, 'a\\b'), (work.fd, 'body\0suffix')]:
                    with self.subTest(directory=directory, name=name), self.assertRaises((TypeError, ValueError)):
                        native.open_readonly_at(directory, name)
                self.assertEqual(os.pread(owner.fileno(), 32, 0), b'synthetic')
            finally:
                owner.close()

    def test_build_cache_validates_source_abi_bytes_and_closed_manifest(self):
        parent = build.directory(native.ROOT, native.ROOT / 'target/native-owner-controls')
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            root = Path(temporary)
            for name in native.INPUTS:
                destination = root / name
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes((native.ROOT / name).read_bytes())
            path = build.prepare(root)
            self.assertEqual(native.artifact(root), path)
            with patch.object(build, 'run_compiler', side_effect=AssertionError('valid cache rebuilt')):
                self.assertEqual(build.prepare(root), path)
            manifest = path.parent / 'build.json'
            original = manifest.read_bytes()
            record = json.loads(original)
            for key, value in [('version', True), ('abi', 'foreign'), ('source_id', '0' * 64),
                               ('bytes', record['bytes'] + 1), ('extra', 'not a field')]:
                with self.subTest(field=key):
                    changed = dict(record); changed[key] = value
                    manifest.write_text(json.dumps(changed))
                    with self.assertRaises(ValueError):
                        native.artifact(root)
            manifest.write_text(original.decode().rstrip()[:-1] + ',"version":1}')
            with self.assertRaisesRegex(ValueError, 'duplicate'):
                native.artifact(root)
            manifest.write_bytes(original)
            raw = path.read_bytes()
            path.write_bytes(raw + b'changed output')
            with self.assertRaises(ValueError):
                native.artifact(root)
            path.write_bytes(raw)
            source = root / 'scripts/harness_native_owned_fd.c'
            source.write_bytes(source.read_bytes() + b'\n/* changed native input */\n')
            self.assertNotEqual(native.identity(root)[2], path)
            with self.assertRaises(OSError):
                native.artifact(root)
            alias = root / 'outside'
            alias.symlink_to(source)
            with self.assertRaises(ValueError):
                native.regular(root, alias, 256 * 1024)

    def test_failed_compiler_is_consumed_without_publishing_a_valid_artifact(self):
        parent = build.directory(native.ROOT, native.ROOT / 'target/native-owner-controls')
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            root = Path(temporary)
            for name in native.INPUTS:
                destination = root / name
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes((native.ROOT / name).read_bytes())
            (root / 'scripts/harness_native_owned_fd.c').write_text('this is not valid C\n')
            with self.assertRaisesRegex(ValueError, 'compilation failed'):
                build.prepare(root)
            path = native.identity(root)[2]
            receipt = json.loads((path.parent / 'compile.receipt.json').read_text())
            self.assertNotEqual(receipt['exit_code'], 0)
            self.assertFalse(path.exists())
            self.assertFalse((path.parent / 'build.json').exists())

    @unittest.skipUnless(sys.platform == 'darwin', 'native macOS extended ACL')
    def test_cold_image_bootstrap_refuses_directory_acl_before_usable_acquisition(self):
        parent = build.directory(native.ROOT, native.ROOT / 'target/native-owner-controls')
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            root = Path(temporary)
            for name in native.INPUTS:
                destination = root / name
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes((native.ROOT / name).read_bytes())
            build.prepare(root)
            work = root / 'work'
            work.mkdir(mode=0o700)
            (work / 'body').write_bytes(b'synthetic cold bootstrap')
            (work / 'body').chmod(0o600)
            scripts = (root / 'scripts').relative_to(native.ROOT).as_posix()
            subprocess.run(['/bin/chmod', '+a', 'everyone allow read', scripts], cwd=native.ROOT, check=True)
            program = """import os, sys
from pathlib import Path
root = Path(sys.argv[1])
sys.path.insert(0,str(root/'scripts'))
import harness_native_file as native
import harness_private_store as store
directory = os.open(root/'work',os.O_RDONLY|os.O_DIRECTORY|os.O_CLOEXEC)
opened = None
try:
    try:
        opened = native.open_readonly_at(directory,'body')
    except store.Refused as error:
        assert str(error) == 'extended ACL refused'
        assert native._DIRECTORY_MODULE is not None
        assert native._MODULE is None
        print('cold directory ACL refused before usable acquisition')
    else:
        raise AssertionError('invalid parent ACL reached usable acquisition')
finally:
    if opened is not None:
        opened.close()
    os.close(directory)
"""
            try:
                result = subprocess.run([sys.executable, '-B', '-c', program, str(root)],
                                        cwd=native.ROOT, capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn('cold directory ACL refused before usable acquisition', result.stdout)
            finally:
                # This ACL belongs only to this newly created synthetic fixture.
                subprocess.run(['/bin/chmod', '-N', scripts], cwd=native.ROOT, check=True)


if __name__ == '__main__':
    unittest.main()
