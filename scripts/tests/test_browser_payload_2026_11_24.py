"""Subjects: browser_payload_2026_11_24.py. Disposable local payload controls."""
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import stat
import tempfile
import time
import unittest
from unittest import mock
import zipfile

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/browser_payload_2026_11_24.py'
spec = importlib.util.spec_from_file_location('browser_payload_cleanup', SOURCE)
cleanup = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cleanup)


def package():
    release = cleanup.browser.Release('mac-arm64', 1, 'pending')
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w') as archive:
        executable = zipfile.ZipInfo(release.member)
        executable.external_attr = (stat.S_IFREG | 0o755) << 16
        archive.writestr(executable, b'controlled executable bytes')
        link = zipfile.ZipInfo(release.directory + '/launcher')
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        archive.writestr(link, release.member[len(release.directory) + 1:])
    data = output.getvalue()
    return data, cleanup.browser.Release('mac-arm64', len(data), hashlib.sha256(data).hexdigest())


class BrowserPayloadControls(unittest.TestCase):
    def setUp(self):
        parent = ROOT / 'target/cleanup_2026-11-24/browser-control-fixtures'
        parent.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.relative = 'target/ci-browser/mac-arm64-control'
        self.workspace = self.root / self.relative
        self.workspace.mkdir(parents=True)
        self.data, self.release = package()
        (self.workspace / 'archive.zip').write_bytes(self.data)
        cleanup.browser.extract(self.release, self.workspace / 'archive.zip', self.workspace / 'runtime')
        (self.workspace / 'browser.json').write_text('{"original":"receipt"}\n')
        (self.workspace / 'version.log').write_bytes(b'original diagnostic\n')

    def qualified(self):
        return cleanup.qualify_pair(self.root, self.relative, self.release)

    def test_actual_public_extraction_matches_complete_pin_and_kept_evidence_survives(self):
        rows, data, expected = self.qualified()
        self.assertEqual(data, self.data)
        self.assertEqual(expected[self.release.member]['sha256'],
                         hashlib.sha256(b'controlled executable bytes').hexdigest())
        kept = {p.name: p.read_bytes() for p in self.workspace.iterdir() if p.is_file()
                and p.name != 'archive.zip'}
        selected = [r for r in rows if cleanup.payload(r, self.relative)]
        result = cleanup.remove_rows(self.root, selected)
        self.assertGreater(result['files'], 1)
        self.assertFalse((self.workspace / 'runtime').exists())
        self.assertFalse((self.workspace / 'archive.zip').exists())
        self.assertEqual({p.name: p.read_bytes() for p in self.workspace.iterdir()}, kept)

    def test_extra_runtime_file_is_unique_evidence_and_refuses(self):
        (self.workspace / 'runtime/unique.log').write_bytes(b'unique')
        with self.assertRaisesRegex(AssertionError, 'runtime differs'):
            self.qualified()
        self.assertTrue((self.workspace / 'runtime/unique.log').exists())

    def test_changed_runtime_or_archive_bytes_refuse_before_any_removal(self):
        binary = self.workspace / 'runtime' / self.release.member
        original = binary.read_bytes()
        binary.write_bytes(b'changed')
        with self.assertRaises(AssertionError):
            self.qualified()
        binary.write_bytes(original)
        (self.workspace / 'archive.zip').write_bytes(b'changed archive')
        with self.assertRaises(AssertionError):
            self.qualified()
        self.assertTrue(binary.exists())

    def test_shared_files_and_special_entries_refuse(self):
        binary = self.workspace / 'runtime' / self.release.member
        alias = self.root / 'shared'
        os.link(binary, alias)
        with self.assertRaisesRegex(AssertionError, 'shared file'):
            self.qualified()
        alias.unlink()
        os.mkfifo(self.workspace / 'runtime/special')
        with self.assertRaisesRegex(AssertionError, 'special entry'):
            self.qualified()

    def test_changed_internal_link_and_symlink_ancestor_refuse(self):
        link = self.workspace / 'runtime' / self.release.directory / 'launcher'
        link.unlink()
        link.symlink_to('/outside-project')
        with self.assertRaisesRegex(AssertionError, 'runtime differs'):
            self.qualified()
        runtime = self.workspace / 'runtime'
        runtime.rename(self.workspace / 'retained-runtime')
        runtime.symlink_to('retained-runtime')
        with self.assertRaises(AssertionError):
            self.qualified()

    def test_entry_replacement_after_plan_refuses_at_unlink(self):
        rows, _, _ = self.qualified()
        archive = self.workspace / 'archive.zip'
        archive.rename(self.workspace / 'old-archive.zip')
        archive.write_bytes(self.data)
        row = next(r for r in rows if r['path'] == self.relative + '/archive.zip')
        with self.assertRaisesRegex(AssertionError, 'entry changed'):
            cleanup.remove_rows(self.root, [row])
        self.assertEqual(archive.read_bytes(), self.data)

    def test_native_handle_prefix_has_exact_workspace_boundary(self):
        path = 'target/ci-browser/mac-arm64-control'
        full = str(ROOT / path)
        self.assertEqual(cleanup.active_handles('n' + full + '/runtime/file\n', [path]),
                         [full + '/runtime/file'])
        self.assertEqual(cleanup.active_handles('n' + full + '-other/file\n', [path]), [])

    def test_ambient_configuration_reference_retains_the_workspace(self):
        with mock.patch.dict(os.environ, {'R3_BROWSER_BIN': str(self.workspace / 'runtime/browser')}):
            with mock.patch.object(cleanup, 'ROOT', self.root):
                self.assertTrue(cleanup.ambient_reference(self.relative))
                self.assertFalse(cleanup.ambient_reference(self.relative + '-other'))

    def test_receipt_admits_terminal_original_pair_and_refuses_running_or_foreign(self):
        value = dict(state='completed', version=cleanup.browser.VERSION,
            platform=self.release.platform, workspace=self.relative,
            archive_sha256=self.release.sha256, archive_bytes=self.release.size,
            binary=self.relative + '/runtime/' + self.release.member,
            version_verified=True, exit_code=101,
            children=[dict(state='reaped', pid=2), dict(state='reaped', pid=3)])
        path = self.workspace / 'browser.json'
        path.write_text(json.dumps(value))
        old = time.time() - 7200
        os.utime(self.workspace, (old, old))
        self.assertEqual(cleanup.receipt(self.root, self.relative, self.release), value)
        for replacement in (dict(state='running'), dict(workspace='target/other'),
                            dict(version_verified=False),
                            dict(children=[dict(state='started', pid=2)])):
            with self.subTest(replacement=replacement):
                path.write_text(json.dumps(value | replacement))
                with self.assertRaises(AssertionError):
                    cleanup.receipt(self.root, self.relative, self.release)
                self.assertTrue((self.workspace / 'archive.zip').exists())

    def test_actual_plan_rejects_citation_before_receipt_or_payload_access(self):
        base = self.root / 'proof'
        base.mkdir()
        out = base / 'attempt-control'
        out.mkdir()
        (base / 'attempt-control-controls.json').write_text(json.dumps(
            dict(head='control', producers={'source': 'control'}, exit_code=0)))
        saved = dict(references={self.workspace.name: ['authored-record.md']})
        with mock.patch.object(cleanup, 'ROOT', self.root), \
             mock.patch.object(cleanup, 'BASE', base), \
             mock.patch.object(cleanup, 'producers', return_value={'source': 'control'}), \
             mock.patch.object(cleanup, 'binding', return_value=saved), \
             mock.patch.object(cleanup, 'scope'), \
             mock.patch.object(cleanup.subprocess, 'check_output', return_value='control\n'), \
             mock.patch.object(cleanup, 'receipt', side_effect=RuntimeError('cited reached receipt')):
            with self.assertRaisesRegex(AssertionError, 'no qualified payload'):
                cleanup.plan(out)
        self.assertEqual((self.workspace / 'archive.zip').read_bytes(), self.data)
        self.assertFalse((out / 'plan.json').exists())


if __name__ == '__main__':
    unittest.main()
