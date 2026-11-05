"""Exercise the published release entrypoint with local Git/build/PG spies.

No compiler, database or real Git worktree operation executes. Failed fixtures
are retained on the repository volume. Historical output must survive a rerun.
"""
import base64
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import rehearse_release as release
import project_env

PREVIOUS = 'a' * 40
CURRENT = 'b' * 40


class ReleaseCustody(unittest.TestCase):
    def setUp(self):
        parent = ROOT / 'target/release-custody-controls'
        parent.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(dir=parent, prefix=self._testMethodName + '-'))
        self.home = self.root / 'target/rehearse-release'
        self.home.mkdir(parents=True)
        self.legacy_worktree = self.root / 'target/rehearse-release-wt'
        self.success = False
        self.calls = []
        self.removed = []
        self.build_number = 0
        self.output = io.StringIO()

    def tearDown(self):
        if self.success:
            shutil.rmtree(self.root)
        else:
            print('release custody fixture retained: ' + str(self.root.relative_to(ROOT)), file=sys.stderr)

    def git(self, *args, cwd=None):
        self.calls.append(('git', args))
        if args == ('rev-parse', '--verify', 'origin/main^{commit}'):
            return PREVIOUS + '\n'
        if args == ('rev-parse', 'HEAD'):
            return CURRENT + '\n'
        if args[:2] == ('diff', '--name-only'):
            return ''
        if args[:2] == ('worktree', 'add'):
            self.assertIn('--relative-paths', args)
            path = Path(args[-2])
            self.assertTrue(path.is_relative_to(self.root))
            path.mkdir()
            window = path / release.WINDOW
            window.parent.mkdir(parents=True)
            window.write_text('controlled window')
            return ''
        raise AssertionError(args)

    def command(self, command, **kwargs):
        self.assertEqual(command[:4], ['git', 'worktree', 'remove', '--force'])
        path = Path(command[4])
        self.assertTrue(path.is_relative_to(self.root))
        self.removed.append(path)
        shutil.rmtree(path)
        return subprocess.CompletedProcess(command, 0, '', '')

    def build(self, cwd, packages):
        self.assertEqual(packages, [('reasonbraid-server', 'rb-server'), ('reasonbraid-node', 'rb-node')])
        self.build_number += 1
        for name in ('rb-server', 'rb-node'):
            path = cwd / 'target/debug' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(('built ' + name + ' ' + str(self.build_number)).encode())

    def rehearse(self, mode, new, old):
        self.assertTrue(Path(new).is_file() and Path(old).is_file())
        self.calls.append(('rehearse', mode))
        return dict(exit=0, verdict='controlled rehearsal', report=dict(controlled=True))

    def invoke(self, *, entrypoint=False):
        with mock.patch.object(release, 'ROOT', self.root), \
                mock.patch.object(release, 'WORKTREE', self.legacy_worktree, create=True), \
                mock.patch.object(release, 'git', side_effect=self.git), \
                mock.patch.object(release, 'build', side_effect=self.build), \
                mock.patch.object(release, 'rehearse', side_effect=self.rehearse), \
                mock.patch.object(release.subprocess, 'run', side_effect=self.command), \
                mock.patch('time.strftime', return_value='20000101T000000'), \
                redirect_stdout(self.output):
            return (release.entrypoint if entrypoint else release.main)([])

    def test_same_previous_preserves_historical_binaries(self):
        old = self.home / (PREVIOUS[:8] + '-binaries')
        old.mkdir()
        for name in ('rb-server-previous', 'rb-node-previous'):
            (old / name).write_bytes(b'historical ' + name.encode())
        before = {path.name: path.read_bytes() for path in old.iterdir()}
        self.assertEqual(self.invoke(), 0)
        self.assertEqual({path.name: path.read_bytes() for path in old.iterdir()}, before)
        self.assertEqual(len(list(self.home.rglob('rb-server-previous'))), 2)
        self.success = True

    def test_existing_worktree_is_untouched(self):
        self.legacy_worktree.mkdir()
        marker = self.legacy_worktree / 'owned-by-earlier-run.txt'
        marker.write_bytes(b'do not delete')
        self.assertEqual(self.invoke(), 0)
        self.assertTrue(marker.is_file(), 'existing worktree was removed')
        self.assertEqual(marker.read_bytes(), b'do not delete')
        self.assertNotIn(self.legacy_worktree, self.removed)
        self.success = True

    def test_same_second_runs_preserve_first_receipt_and_binaries(self):
        self.assertEqual(self.invoke(), 0)
        first = {p.relative_to(self.home): p.read_bytes() for p in self.home.rglob('*') if p.is_file()}
        self.assertEqual(self.invoke(), 0)
        for name, data in first.items():
            self.assertEqual((self.home / name).read_bytes(), data, str(name))
        receipts = list(self.home.glob('*.json'))
        self.assertEqual(len(receipts), 2)
        self.assertEqual(len(list(self.home.rglob('rb-server-previous'))), 2)
        self.success = True

    def test_published_required_rehearsals_still_dispatch(self):
        self.assertEqual(self.invoke(), 0)
        self.assertEqual([args for kind, args in self.calls if kind == 'rehearse'],
                         [['--via-restore'], [], ['--node']])
        receipts = list(self.home.glob('*.json'))
        self.assertEqual(len(receipts), 1)
        receipt = json.loads(receipts[0].read_text())
        self.assertEqual((receipt['previous'], receipt['current']), (PREVIOUS, CURRENT))
        self.assertTrue(receipt['held'])
        self.assertEqual(receipt['worktree_cleanup_exit'], 0)
        run_dir = Path(receipt['run_directory'])
        self.assertFalse(run_dir.is_absolute())
        self.assertEqual(run_dir.parent, Path('target/rehearse-release'))
        self.assertTrue((self.root / run_dir / 'binaries/rb-server-previous').is_file())
        self.assertTrue(all(row['exit'] == 0 for row in receipt['rehearsals'].values()))
        self.success = True

    def independent_cache_builds(self):
        builds = []
        original_build, original_command = self.build, self.command

        def build(cwd, packages):
            builds.append(cwd)
            original_build(cwd, packages)

        def command(args, **kwargs):
            if args[:4] == ['python3', '-B', 'scripts/project_env.py', '--seed-cargo-cache']:
                # Exercise the real strict seed preflight on the failing baseline.
                try:
                    project_env.seed_cargo_cache(Path(kwargs['cwd']), Path(args[-1]))
                except (OSError, ValueError) as error:
                    raise subprocess.CalledProcessError(2, args, stderr=str(error)) from error
                return subprocess.CompletedProcess(args, 0)
            return original_command(args, **kwargs)

        with mock.patch.object(self, 'build', side_effect=build), \
                mock.patch.object(self, 'command', side_effect=command):
            self.assertEqual(self.invoke(), 0)
        self.assertEqual(len(builds), 2)
        self.assertEqual(builds[0], self.root)
        self.assertEqual(builds[1].name, 'previous-release')
        self.assertTrue(builds[1].is_relative_to(self.home))
        self.assertEqual(len([kind for kind, _ in self.calls if kind == 'rehearse']), 3)

    def test_empty_current_cache_allows_both_revision_builds(self):
        cache = self.root / '.project-data/cargo'
        cache.mkdir(parents=True)
        self.independent_cache_builds()
        self.assertEqual(list(cache.iterdir()), [])
        self.success = True

    def test_current_cache_need_not_contain_previous_only_package(self):
        index = self.root / '.project-data/cargo/registry/index/index.crates.io-fixture'
        (index / '.cache').mkdir(parents=True)
        (index / 'config.json').write_text('{}')
        original_git = self.git

        def git(*args, **kwargs):
            result = original_git(*args, **kwargs)
            if args[:2] == ('worktree', 'add'):
                (Path(args[-2]) / 'Cargo.lock').write_text(
                    'version = 4\n[[package]]\nname = "previous-only"\nversion = "1.0.0"\n'
                    f'source = "{project_env.CRATES_IO}"\nchecksum = "' + 'a' * 64 + '"\n')
            return result

        with mock.patch.object(self, 'git', side_effect=git):
            self.independent_cache_builds()
        self.assertEqual((index / 'config.json').read_text(), '{}')
        self.assertEqual(list((index / '.cache').iterdir()), [])
        self.success = True

    def test_same_second_runs_keep_distinct_receipts(self):
        self.assertEqual(self.invoke(), 0)
        self.assertEqual(self.invoke(), 0)
        self.assertEqual(len(list(self.home.glob('*.json'))), 2)
        self.success = True

    def test_symlink_output_home_refuses_before_build(self):
        self.home.rmdir()
        other = self.root / 'target/unrelated-output'
        other.mkdir()
        marker = other / 'retained.txt'
        marker.write_bytes(b'unrelated output')
        self.home.symlink_to(other, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            self.invoke()
        self.assertEqual(self.build_number, 0)
        self.assertFalse(any(args[:2] == ('worktree', 'add') for kind, args in self.calls if kind == 'git'))
        self.assertEqual(self.removed, [])
        self.assertEqual(list(other.iterdir()), [marker])
        self.assertEqual(marker.read_bytes(), b'unrelated output')
        self.success = True



    def test_symlink_output_ancestor_refuses_before_worktree_or_build(self):
        shutil.rmtree(self.root / 'target')
        other = self.root / 'other-volume-shaped-directory'
        other.mkdir()
        (self.root / 'target').symlink_to(other, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            self.invoke()
        self.assertEqual(list(other.iterdir()), [])
        self.assertEqual(self.build_number, 0)
        self.assertEqual(self.removed, [])
        self.success = True

    def test_mount_output_refuses_before_worktree_or_build(self):
        original = Path.stat
        def mounted(path, *args, **kwargs):
            result = original(path, *args, **kwargs)
            if path == self.home:
                fields = list(result)
                fields[2] += 1  # stat_result.st_dev, not a real mount operation.
                return type(result)(fields)
            return result
        with mock.patch.object(Path, 'stat', mounted):
            with self.assertRaisesRegex(ValueError, 'volume'):
                self.invoke()
        self.assertEqual(list(self.home.iterdir()), [])
        self.assertEqual(self.build_number, 0)
        self.assertEqual(self.removed, [])
        self.success = True

    def test_build_failure_preserves_own_new_worktree_and_original_status(self):
        failure = subprocess.CalledProcessError(29, ['controlled-build'], output='original output')
        with mock.patch.object(self, 'build', side_effect=failure):
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                self.invoke()
        self.assertIs(raised.exception, failure)
        worktree = next(args for kind, args in self.calls
                        if kind == 'git' and args[:2] == ('worktree', 'add'))[-2]
        self.assertTrue((Path(worktree) / release.WINDOW).is_file())
        self.assertEqual(self.removed, [])
        receipts = list(self.home.glob('*.json'))
        self.assertEqual(len(receipts), 1)
        receipt = json.loads(receipts[0].read_text())
        self.assertEqual(receipt['state'], 'setup_failed')
        self.assertEqual(receipt['stage'], 'build_current')
        self.assertFalse(receipt['held'])
        self.assertEqual(receipt['error']['exit'], 29)
        self.assertEqual(receipt['error']['stdout'], {'encoding': 'text', 'data': 'original output'})
        self.success = True

    def test_failed_setup_entrypoint_keeps_native_bytes_and_unique_receipts(self):
        native_stderr = b'original stderr\xff\n'
        failure = subprocess.CalledProcessError(29, ['controlled-build'],
                                              output='original output', stderr=native_stderr)
        diagnostics = io.StringIO()
        with mock.patch.object(self, 'build', side_effect=failure), redirect_stderr(diagnostics):
            self.assertEqual(self.invoke(entrypoint=True), 2)
            first_path = next(self.home.glob('*.json'))
            first_bytes = first_path.read_bytes()
            self.assertEqual(self.invoke(entrypoint=True), 2)
        self.assertEqual(first_path.read_bytes(), first_bytes)
        receipts = [json.loads(p.read_text()) for p in self.home.glob('*.json')]
        self.assertEqual(len(receipts), 2)
        for receipt in receipts:
            self.assertEqual((receipt['previous'], receipt['current']), (PREVIOUS, CURRENT))
            self.assertFalse(Path(receipt['run_directory']).is_absolute())
            self.assertTrue((self.root / receipt['run_directory'] / 'previous-release' / release.WINDOW).is_file())
            self.assertEqual(receipt['error']['command'], ['controlled-build'])
            self.assertEqual(receipt['error']['exit'], 29)
            self.assertEqual(receipt['error']['stderr']['encoding'], 'base64')
            self.assertEqual(base64.b64decode(receipt['error']['stderr']['data']), native_stderr)
        self.assertEqual(self.removed, [])
        self.assertIn('original output', diagnostics.getvalue())
        self.assertIn('harness error:', diagnostics.getvalue())
        self.success = True

    def test_receipt_write_failure_keeps_original_build_exception(self):
        failure = subprocess.CalledProcessError(29, ['controlled-build'], stderr='native cause')
        original_open = Path.open
        diagnostics = io.StringIO()

        def open_file(path, *args, **kwargs):
            if path.parent == self.home and path.suffix == '.json' and args == ('x',):
                raise OSError(28, 'controlled receipt storage full')
            return original_open(path, *args, **kwargs)

        with mock.patch.object(self, 'build', side_effect=failure), \
                mock.patch.object(Path, 'open', open_file), redirect_stderr(diagnostics):
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                self.invoke()
        self.assertIs(raised.exception, failure)
        self.assertEqual(self.removed, [])
        self.assertIn('failure receipt unavailable', diagnostics.getvalue())
        self.success = True

    def test_cleanup_failure_retains_worktree_and_fails_with_receipt(self):
        with mock.patch.object(self, 'command', return_value=
                subprocess.CompletedProcess(['controlled-cleanup'], 13, '', 'cleanup refused')):
            self.assertEqual(self.invoke(), 2)
        receipt = json.loads(next(self.home.glob('*.json')).read_text())
        self.assertFalse(receipt['held'])
        self.assertEqual(receipt['worktree_cleanup_exit'], 13)
        self.assertTrue((self.root / receipt['run_directory'] / 'previous-release' / release.WINDOW).is_file())
        self.success = True

    def test_required_rehearsal_failure_still_returns_one_and_keeps_reports(self):
        def refused(mode, new, old):
            return dict(exit=37 if mode == ['--via-restore'] else 0,
                        verdict='controlled refusal', report={'original': 'retained'})
        with mock.patch.object(self, 'rehearse', side_effect=refused):
            self.assertEqual(self.invoke(), 1)
        receipt = json.loads(next(self.home.glob('*.json')).read_text())
        self.assertFalse(receipt['held'])
        self.assertEqual(receipt['rehearsals']['restore']['exit'], 37)
        self.assertEqual(receipt['reports']['restore'], {'original': 'retained'})
        self.assertEqual(len(self.removed), 1)
        self.success = True


    def test_cli_reports_native_lookup_failure_as_harness_error(self):
        command = [sys.executable, '-B', 'scripts/rehearse_release.py', '--previous',
                   'refs/reasonbraid-tests/no-such-release-' + self.root.name]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn('rehearse-release: harness error:', result.stderr)
        self.assertIn('rev-parse', result.stderr)
        self.assertEqual(self.build_number, 0)
        self.assertEqual(list(self.home.iterdir()), [])
        self.success = True


if __name__ == '__main__':
    unittest.main()
