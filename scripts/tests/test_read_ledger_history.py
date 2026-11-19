"""Controls for read_ledger_history.py and the rotate_changelog.py notice contract.

Real source readbacks use this repository; private malformed files stay in target.
No Git objects, refs, repositories or historical output maps are written.
"""
from contextlib import redirect_stderr
from dataclasses import replace
import hashlib
import io
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import read_ledger_history as history


class LedgerHistory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.live = (ROOT / 'CHANGELOG.md').read_text()
        cls.notice = history.notice(cls.live, 'CHANGELOG.md')
        cls.body = subprocess.check_output(['git', '--no-replace-objects', 'cat-file', 'blob', cls.notice.blob], cwd=ROOT)

    def with_command(self, command):
        start = self.live.index(history.rotation.FOOTER_START)
        footer, count = re.subn(r'^git [^\n]+$', command, self.live[start:], count=1, flags=re.M)
        self.assertEqual(count, 1)
        return self.live[:start] + footer

    def test_all_actual_public_entries_match_the_complete_original_sources(self):
        for key, name in history.LEDGERS.items():
            text = (ROOT / name).read_text()
            footer = text[text.index(history.rotation.FOOTER_START):]
            blob = re.search(r'its Git blob is `([0-9a-f]{40})`', footer)[1]
            expected = subprocess.check_output(['git', '--no-replace-objects', 'cat-file', 'blob', blob], cwd=ROOT)
            result = subprocess.run(
                [sys.executable, '-B', str(ROOT / 'scripts/project_env.py'), sys.executable,
                 '-B', str(ROOT / 'scripts/read_ledger_history.py'), '--ledger', key],
                cwd=ROOT, capture_output=True)
            self.assertEqual((result.returncode, result.stderr), (0, b''))
            self.assertEqual(result.stdout, expected)
            declared = history.notice(text, name)
            self.assertEqual(hashlib.sha256(expected).hexdigest(), declared.sha256)

    def test_legacy_commit_address_can_be_unavailable_without_a_commit_map(self):
        text = self.with_command('git show ' + '0' * 40 + ':CHANGELOG.md')
        self.assertNotEqual(text, self.live)
        calls, actual_git = [], history.git
        def git(root, *args):
            calls.append(args)
            self.assertEqual(args[0], 'cat-file')
            return actual_git(root, *args)
        with mock.patch.object(history, 'git', side_effect=git):
            self.assertEqual(history.read_blob(ROOT, history.notice(text, 'CHANGELOG.md')), self.body)
        self.assertEqual([args[1] for args in calls], ['-t', '-s', 'blob'])

    def test_content_command_and_legacy_notice_bind_the_same_full_snapshot(self):
        for command in ('git show ' + '0' * 40 + ':CHANGELOG.md',
                        f'git cat-file blob {self.notice.blob} # CHANGELOG.md',
                        f'git --no-replace-objects cat-file blob {self.notice.blob} # CHANGELOG.md'):
            text = self.with_command(command)
            self.assertEqual(history.notice(text, 'CHANGELOG.md'), self.notice)
            self.assertEqual(history.read_blob(ROOT, history.notice(text, 'CHANGELOG.md')), self.body)
        command = f'git --no-replace-objects cat-file blob {self.notice.blob} # CHANGELOG.md'
        text = self.with_command(command)
        changed = text.replace(command, 'git cat-file blob ' + '0' * 40 + ' # CHANGELOG.md')
        with self.assertRaisesRegex(ValueError, 'disagree'):
            history.notice(changed, 'CHANGELOG.md')

    def test_missing_duplicate_wrong_ledger_and_unsupported_notice_grammar_refuse(self):
        footer = self.live[self.live.index(history.rotation.FOOTER_START):]
        mutants = [
            self.live[:self.live.index(history.rotation.FOOTER_START)],
            self.live + '\n' + footer,
            self.with_command(f'git cat-file blob {self.notice.blob} # DEV_NOTES.md'),
            self.with_command('git reset --hard'),
            self.live + '\ngit status\n',
            self.live.replace('its Git blob is `', 'its Git blob is `X'),
            self.live.replace('and its SHA-256 is\n`', 'and its SHA-256 is\n`X'),
            self.live + '\nThat snapshot is 1 bytes and 1 lines, and contains 0 dated\nentries;\n',
            self.live + '\n' + re.search(r'its Git blob is `[^`]+` and its SHA-256 is\n`[^`]+`', footer)[0],
        ]
        for changed in mutants:
            self.assertNotEqual(changed, self.live)
            with self.subTest(change=changed[-90:]), self.assertRaises(ValueError):
                history.notice(changed, 'CHANGELOG.md')
        for ledger in ('../CHANGELOG.md', '/CHANGELOG.md', 'unknown.md'):
            with self.assertRaisesRegex(ValueError, 'known canonical'):
                history.notice(self.live, ledger)

    def test_declared_input_types_bounds_and_object_ids_refuse_before_Git(self):
        for fields in ({'blob': '--batch'}, {'blob': '0' * 39}, {'sha256': 'bad'},
                       {'size': 0}, {'size': history.MAX_BYTES + 1}, {'lines': 0},
                       {'entries': -1}, {'size': True}, {'entries': True}):
            with self.subTest(fields=fields), mock.patch.object(history, 'git') as git, self.assertRaises(ValueError):
                replace(self.notice, **fields)
            git.assert_not_called()

    def test_wrong_object_and_missing_source_refuse_on_actual_Git(self):
        commit = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
        with self.assertRaisesRegex(ValueError, 'ledger blob required'):
            history.read_blob(ROOT, replace(self.notice, blob=commit))
        with self.assertRaises(subprocess.CalledProcessError):
            history.read_blob(ROOT, replace(self.notice, blob='0' * 40))

    def test_size_digest_line_and_record_faults_refuse_the_same_authored_object(self):
        for fields, reason in (({'size': self.notice.size + 1}, 'size required'),
                               ({'sha256': '0' * 64}, 'bytes/digest'),
                               ({'lines': self.notice.lines + 1}, 'line/record'),
                               ({'entries': self.notice.entries + 1}, 'line/record')):
            with self.subTest(fields=fields), self.assertRaisesRegex(ValueError, reason):
                history.read_blob(ROOT, replace(self.notice, **fields))
        with mock.patch.object(history, 'git', side_effect=[b'blob\n', b'not a size\n']), \
                self.assertRaisesRegex(ValueError, 'size required'):
            history.read_blob(ROOT, self.notice)
        with mock.patch.object(history, 'git', side_effect=[b'blob\n', str(self.notice.size).encode(), self.body[:-1]]), \
                self.assertRaisesRegex(ValueError, 'bytes/digest'):
            history.read_blob(ROOT, self.notice)

    def test_local_notice_missing_link_large_encoding_and_read_race_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='ledger-notice-fault-') as directory:
            root, name = Path(directory), 'CHANGELOG.md'
            path = root / name
            with mock.patch.object(history, 'git') as git:
                with self.assertRaises(FileNotFoundError):
                    history.predecessor(name, root)
                path.symlink_to(ROOT / name)
                with self.assertRaisesRegex(ValueError, 'regular ledger'):
                    history.predecessor(name, root)
                path.unlink()
                path.write_bytes(b'x' * (history.MAX_BYTES + 1))
                with self.assertRaisesRegex(ValueError, 'bounded regular'):
                    history.predecessor(name, root)
                path.write_bytes(b'\xff')
                with self.assertRaises(UnicodeDecodeError):
                    history.predecessor(name, root)
                path.write_text(self.live)
                before = path.stat()
                changed = SimpleNamespace(**{field: getattr(before, field) for field in
                    ('st_dev', 'st_ino', 'st_size', 'st_mtime_ns', 'st_ctime_ns')})
                changed.st_mtime_ns += 1
                with mock.patch.object(history.os, 'fstat', side_effect=[before, changed]), \
                        self.assertRaisesRegex(ValueError, 'changed while reading'):
                    history.predecessor(name, root)
                git.assert_not_called()

    def test_cli_refusals_emit_no_partial_snapshot_and_bad_usage_does_not_read(self):
        for error in (ValueError('damaged notice'), OSError('unavailable source'),
                      subprocess.CalledProcessError(128, ['git', 'cat-file'])):
            out, err = io.BytesIO(), io.StringIO()
            with mock.patch.object(history, 'predecessor', side_effect=error), \
                    mock.patch.object(sys, 'stdout', SimpleNamespace(buffer=out)), redirect_stderr(err):
                status = history.main(['--ledger', 'changelog'])
            self.assertEqual(status, 1)
            self.assertEqual(out.getvalue(), b'')
            self.assertIn('LEDGER-HISTORY: refused:', err.getvalue())
        for args in ([], ['--ledger', 'unknown'], ['--ledger', '../CHANGELOG.md']):
            with mock.patch.object(history, 'predecessor') as read, redirect_stderr(io.StringIO()), \
                    self.assertRaises(SystemExit) as error:
                history.main(args)
            self.assertEqual(error.exception.code, 2)
            read.assert_not_called()


if __name__ == '__main__':
    unittest.main()
