"""Locality and cache-integrity controls for the project command launcher."""

import hashlib
import importlib.util
import json
import os
import py_compile
import shlex
import stat
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


REPO = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("project_env", REPO / "scripts/project_env.py")
project_env = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(project_env)


class ProjectEnvironmentTests(unittest.TestCase):
    def setUp(self):
        scratch = project_env.local_directory(REPO, "target/project-env-tests")
        self.workspace = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(self.workspace.cleanup)
        self.base = Path(self.workspace.name)
        self.root = self.base / "repo"
        self.root.mkdir()

    def cache_fixture(self):
        home = self.base / "shared"
        index_name = "index.crates.io-fixture"
        index = home / "registry/index" / index_name
        archive = home / "registry/cache" / index_name / "example-1.0.0.crate"
        record = index / ".cache/ex/am/example"
        archive.parent.mkdir(parents=True)
        record.parent.mkdir(parents=True)
        archive.write_bytes(b"the locked archive")
        record.write_bytes(b"sparse index fixture")
        (index / "config.json").write_text('{"dl":"https://static.crates.io/crates"}')
        checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
        (self.root / "Cargo.lock").write_text(
            'version = 4\n[[package]]\nname = "example"\nversion = "1.0.0"\n'
            f'source = "{project_env.CRATES_IO}"\nchecksum = "{checksum}"\n'
        )
        return home, archive, record

    def test_ambient_stores_are_replaced_and_relocation_uses_new_root(self):
        ambient = {key: "/unowned-store" for key in project_env.STORES}
        ambient.update({"PATH": os.defpath, "RUSTC_WRAPPER": "/unowned-wrapper"})
        env = project_env.project_environment(self.root, ambient, self.base / "compiler")
        for key in project_env.STORES:
            self.assertTrue(Path(env[key]).is_relative_to(self.root))
            self.assertEqual(Path(env[key]).stat().st_dev, self.root.stat().st_dev)
        self.assertEqual(env["RUSTC_WRAPPER"], "")
        moved = self.base / "relocated repo"
        self.root.rename(moved)
        relocated = project_env.project_environment(moved, env, self.base / "compiler")
        for key in project_env.STORES:
            self.assertTrue(Path(relocated[key]).is_relative_to(moved))
        self.assertFalse(self.root.exists())

    def test_darwin_library_fallback_preserves_defaults_and_caller_paths(self):
        compiler = self.base / 'compiler'
        library = str(compiler / 'lib')
        home = self.base / 'caller-home'
        with patch.object(project_env.platform, 'system', return_value='Darwin'):
            default = project_env.project_environment(self.root, {'HOME': str(home)}, compiler)
            self.assertEqual(default['DYLD_FALLBACK_LIBRARY_PATH'].split(os.pathsep),
                             [library, str(home / 'lib'), '/usr/local/lib', '/usr/lib'])
            for value in ('', 'first:second', library + ':first:' + library):
                ambient = {'DYLD_FALLBACK_LIBRARY_PATH': value}
                result = project_env.project_environment(self.root, ambient, compiler)
                expected = [library] + [path for path in value.split(os.pathsep) if path != library]
                self.assertEqual(result['DYLD_FALLBACK_LIBRARY_PATH'].split(os.pathsep), expected)
                repeated = project_env.project_environment(self.root, result, compiler)
                self.assertEqual(repeated['DYLD_FALLBACK_LIBRARY_PATH'], result['DYLD_FALLBACK_LIBRARY_PATH'])
                self.assertEqual(ambient, {'DYLD_FALLBACK_LIBRARY_PATH': value})
        self.assertFalse(compiler.exists(), 'the selected toolchain is read-only')
        with patch.object(project_env.platform, 'system', return_value='Linux'):
            plain = project_env.project_environment(self.root, {}, compiler)
            self.assertNotIn('DYLD_FALLBACK_LIBRARY_PATH', plain)
            kept = project_env.project_environment(self.root, {'DYLD_FALLBACK_LIBRARY_PATH': 'caller'}, compiler)
            self.assertEqual(kept['DYLD_FALLBACK_LIBRARY_PATH'], 'caller')

    @unittest.skipUnless(sys.platform == 'darwin', 'native Mach-O loader/strip control')
    def test_public_release_stripping_uses_selected_toolchain_library(self):
        toolchain = project_env.toolchain_directory(REPO, dict(os.environ))
        env = project_env.project_environment(self.root, dict(os.environ), toolchain)
        rustc = str(toolchain / 'bin/rustc')
        def run(command):
            return subprocess.run(command, cwd=self.root, env=env, capture_output=True,
                                  text=True, timeout=60)
        version = run([rustc, '-vV'])
        self.assertEqual(version.returncode, 0, version.stderr)
        host = next(line.removeprefix('host: ') for line in version.stdout.splitlines()
                    if line.startswith('host: '))
        helper = toolchain / 'lib/rustlib' / host / 'bin/rust-objcopy'
        library = toolchain / 'lib/libLLVM.dylib'
        before = {path: project_env.digest(path) for path in (helper, library)}
        loaded = run([str(helper), '--version'])
        self.assertEqual(loaded.returncode, 0, loaded.stdout + loaded.stderr)
        (self.root / 'Cargo.toml').write_text(
            '[workspace]\n[package]\nname="native-strip-probe"\nversion="0.0.0"\nedition="2021"\n')
        (self.root / 'Cargo.lock').write_text(
            'version=4\n[[package]]\nname="native-strip-probe"\nversion="0.0.0"\n')
        (self.root / 'src').mkdir()
        (self.root / 'src/main.rs').write_text('fn main() { println!("native-strip-probe"); }\n')
        (self.root / 'build.rs').write_text('fn main() {}\n')
        env.update({'CARGO_PROFILE_RELEASE_DEBUG': '2', 'CARGO_PROFILE_RELEASE_STRIP': 'debuginfo',
                    'CARGO_PROFILE_RELEASE_CODEGEN_UNITS': '1'})
        build = run([str(toolchain / 'bin/cargo'), 'build', '--release', '--offline', '--locked', '-j1'])
        self.assertEqual(build.returncode, 0, build.stdout + build.stderr)
        self.assertNotIn('warning:', build.stderr)
        binary = run([str(self.root / 'target/release/native-strip-probe')])
        self.assertEqual((binary.returncode, binary.stdout), (0, 'native-strip-probe\n'), binary.stderr)
        source = self.root / 'debug.rs'
        source.write_text('pub fn probe() -> u32 { 7 }\n')
        original, stripped = (self.root / name for name in ('debug.o', 'stripped.o'))
        obj = run([rustc, '--crate-type=lib', '--emit=obj', '-C', 'debuginfo=2', str(source), '-o', str(original)])
        self.assertEqual(obj.returncode, 0, obj.stderr)
        sections = run(['otool', '-l', str(original)])
        self.assertEqual(sections.returncode, 0, sections.stderr)
        self.assertIn('__debug_info', sections.stdout)
        removed = run([str(helper), '--strip-debug', str(original), str(stripped)])
        self.assertEqual(removed.returncode, 0, removed.stderr)
        sections = run(['otool', '-l', str(stripped)])
        self.assertEqual(sections.returncode, 0, sections.stderr)
        self.assertNotIn('__debug_', sections.stdout)
        self.assertNotEqual(project_env.digest(original), project_env.digest(stripped))
        self.assertEqual(before, {path: project_env.digest(path) for path in before})

    def test_python_lookup_is_exclusive_private_empty_and_replaces_ambient_cache(self):
        old = self.base / 'ambient-cache'
        old.mkdir()
        marker = old / 'preserved.pyc'
        marker.write_bytes(b'not adopted')
        ambient = {'PYTHONPYCACHEPREFIX': str(old)}
        first = project_env.project_environment(self.root, ambient, self.base / 'compiler')
        second = project_env.project_environment(self.root, first, self.base / 'compiler')
        left, right = (Path(env['PYTHONPYCACHEPREFIX']) for env in (first, second))
        self.assertNotEqual(left, right)
        for path in (left, right):
            self.assertTrue(path.is_relative_to(self.root))
            self.assertEqual(path.stat().st_dev, self.root.stat().st_dev)
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o700)
            self.assertEqual(path.stat().st_uid, os.geteuid())
            self.assertEqual(list(path.iterdir()), [])
        self.assertEqual(marker.read_bytes(), b'not adopted')
        self.assertEqual(first['PYTHONDONTWRITEBYTECODE'], '1')

    def test_python_lookup_refuses_unsafe_parents_before_crossing_git_or_links(self):
        parent = self.root / '.project-data'
        parent.mkdir(mode=0o700)
        marker = parent / '.git'
        marker.write_text('boundary')
        with self.assertRaisesRegex(ValueError, 'nested Git'):
            project_env.python_cache_directory(self.root)
        self.assertEqual(list(parent.iterdir()), [marker])
        marker.unlink()
        outside = self.base / 'outside-cache'
        outside.mkdir()
        (parent / 'python-cache').symlink_to(outside, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            project_env.python_cache_directory(self.root)
        self.assertEqual(list(outside.iterdir()), [])
        (parent / 'python-cache').unlink()
        cache = parent / 'python-cache'
        cache.mkdir(mode=0o700)
        cache.chmod(0o755)
        with self.assertRaisesRegex(ValueError, 'private'):
            project_env.python_cache_directory(self.root)
        self.assertEqual(list(cache.iterdir()), [])

    def test_actual_precommit_bootstrap_ignores_stale_helper_cache(self):
        scripts = self.root / 'scripts'
        scripts.mkdir()
        (scripts / 'project_env.py').write_bytes((REPO / 'scripts/project_env.py').read_bytes())
        (self.root / 'rust-toolchain.toml').write_bytes((REPO / 'rust-toolchain.toml').read_bytes())
        hook = self.root / 'pre-commit'
        hook.write_bytes((REPO / '.githooks/pre-commit').read_bytes())
        helper = scripts / 'controlled_helper.py'
        helper.write_text("VALUE = 'old'\n")
        before = helper.stat()
        cache = helper.parent / '__pycache__'
        cache.mkdir()
        bytecode = cache / ('controlled_helper.' + sys.implementation.cache_tag + '.pyc')
        py_compile.compile(str(helper), cfile=str(bytecode), dfile='controlled_helper.py', doraise=True,
                           invalidation_mode=py_compile.PycInvalidationMode.TIMESTAMP)
        helper.write_text("VALUE = 'new'\n")
        os.utime(helper, ns=(before.st_atime_ns, before.st_mtime_ns))
        probe = 'import sys; sys.path.insert(0,"scripts"); import controlled_helper; print(controlled_helper.VALUE); assert sys.pycache_prefix is not None'
        driver = scripts / 'check_doctrines.sh'
        driver.write_text('#!/bin/sh\nexec ' + shlex.quote(sys.executable) + ' -B -c ' + shlex.quote(probe) + '\n')
        driver.chmod(0o700)
        env = {key: value for key, value in os.environ.items() if not key.startswith('GIT_')}
        env.update({'GIT_CONFIG_NOSYSTEM': '1', 'GIT_CONFIG_GLOBAL': os.devnull})
        subprocess.run(['git', 'init', '-q', '--template='], cwd=self.root, env=env, check=True,
                       capture_output=True)
        result = subprocess.run(['bash', str(hook)], cwd=self.root, env=env,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(result.stdout, 'new\n')

    def test_symlink_store_is_refused_before_writing_outside_root(self):
        outside = self.base / "outside"
        outside.mkdir()
        (self.root / ".project-data").symlink_to(outside, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "symlink"):
            project_env.project_environment(self.root, {}, self.base / "compiler")
        self.assertEqual(list(outside.iterdir()), [])
        with self.assertRaisesRegex(ValueError, "repository-relative"):
            project_env.local_directory(self.root, "../escape")
        self.assertFalse((self.base / "escape").exists())

    def test_seed_verifies_content_and_preserves_shared_source(self):
        home, archive, record = self.cache_fixture()
        originals = {p: p.read_bytes() for p in home.rglob("*") if p.is_file()}
        result = project_env.seed_cargo_cache(self.root, home)
        self.assertEqual(result["files"], 3)
        receipt = json.loads((self.root / result["receipt"]).read_text())
        self.assertEqual(receipt["bytes"], sum(len(data) for data in originals.values()))
        for item in receipt["records"]:
            self.assertFalse(Path(item["path"]).is_absolute())
            self.assertEqual(project_env.digest(self.root / item["path"]), item["sha256"])
        self.assertEqual({p: p.read_bytes() for p in originals}, originals)
        self.assertTrue(archive.exists())
        self.assertTrue(record.exists())
        self.assertEqual(project_env.seed_cargo_cache(self.root, home), result)

    def test_corrupt_archive_is_refused_before_any_cache_publication(self):
        home, archive, _ = self.cache_fixture()
        archive.write_bytes(b"corrupt")
        with self.assertRaisesRegex(ValueError, "corrupt"):
            project_env.seed_cargo_cache(self.root, home)
        self.assertFalse((self.root / ".project-data").exists())
        self.assertEqual(archive.read_bytes(), b"corrupt")

    def test_symlink_index_is_refused_without_copying_its_target(self):
        home, _, record = self.cache_fixture()
        target = self.base / "unrelated"
        target.write_bytes(b"not registry data")
        record.unlink()
        record.symlink_to(target)
        with self.assertRaisesRegex(ValueError, "symlink"):
            project_env.seed_cargo_cache(self.root, home)
        self.assertFalse((self.root / ".project-data").exists())
        self.assertEqual(target.read_bytes(), b"not registry data")

    def test_public_cargo_build_keeps_final_binaries_separate_from_intermediates(self):
        toolchain = project_env.toolchain_directory(REPO, dict(os.environ))
        env = project_env.project_environment(self.root, dict(os.environ), toolchain)
        target = Path(env['CARGO_TARGET_DIR'])
        build = Path(env['CARGO_BUILD_BUILD_DIR'])
        self.assertNotEqual(target, build)
        self.assertTrue(build.is_relative_to(self.root))
        (self.root / 'Cargo.toml').write_text(
            '[workspace]\n[package]\nname="build-dir-probe"\nversion="0.0.0"\nedition="2021"\n')
        (self.root / 'Cargo.lock').write_text(
            'version=4\n[[package]]\nname="build-dir-probe"\nversion="0.0.0"\n')
        (self.root / 'src').mkdir()
        (self.root / 'src/main.rs').write_text('fn main() { println!("local-build-dir-probe"); }\n')
        cargo = str(toolchain / 'bin/cargo')
        for mode in (['build'], ['test', '--no-run']):
            result = subprocess.run(
                [cargo, *mode, '--offline', '--locked', '--message-format=json'],
                cwd=self.root, env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            if mode[0] == 'test':
                executables = [Path(row['executable']) for line in result.stdout.splitlines()
                               if (row := json.loads(line)).get('reason') == 'compiler-artifact'
                               and row.get('executable') and row['profile']['test']]
                self.assertEqual(len(executables), 1)
                self.assertTrue(executables[0].is_relative_to(build), executables)
        executable = target / 'debug/build-dir-probe'
        self.assertTrue(executable.is_file())
        result = subprocess.run([str(executable)], cwd=self.root, env=env,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, 'local-build-dir-probe\n')
        self.assertTrue(any(build.iterdir()))

    def test_linked_intermediate_store_refuses_before_external_write(self):
        outside = self.base / 'unrelated-fixture'
        outside.mkdir()
        marker = outside / 'preserved.txt'
        marker.write_text('preserved')
        (self.root / 'target').mkdir()
        (self.root / 'target/cargo-build').symlink_to(outside, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            project_env.project_environment(self.root, {}, self.base / 'compiler')
        self.assertEqual(list(outside.iterdir()), [marker])
        self.assertEqual(marker.read_text(), 'preserved')


if __name__ == "__main__":
    unittest.main()
