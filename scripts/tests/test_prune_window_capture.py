"""Source capture controls for prune_window_repair_prepare.py."""
import copy
import io
import json
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_repair_prepare as capture
import prune_window_archive_source as source


class PruneWindowCaptureControls(unittest.TestCase):
    def test_actual_capture_and_preseal_bind_exact_archive_and_original_module(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-capture-control-') as name:
            work = Path(name)
            receipt = capture.source_only((work / 'source.json').relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['archive']['bytes'], 7530)
            self.assertEqual(receipt['matched_original_module']['bytes'], 6643)
            self.assertEqual(receipt['matched_original_module']['sha256'], '89ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc')
            original = {'archive': receipt['archive'], 'matched_original_module': receipt['matched_original_module'],
                        'archive_source_inputs': receipt['source_inputs']}
            capture.verify_capture(original, receipt['archive_source'])
            for field in ('archive', 'matched_original_module', 'archive_source_inputs'):
                changed = copy.deepcopy(original)
                if field == 'archive_source_inputs': changed[field].clear()
                else: changed[field]['bytes'] += 1
                with self.assertRaises((ValueError, AssertionError)):
                    capture.verify_capture(changed, receipt['archive_source'])
            saved = (work / 'source.json').read_bytes()
            with self.assertRaises(ValueError):
                capture.source_only((work / 'source.json').relative_to(ROOT))
            self.assertEqual((work / 'source.json').read_bytes(), saved)

    def test_module_requires_qualified_reconstruction_and_exact_source_image(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-module-control-') as name:
            work = Path(name)
            receipt = source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            module = source.original_module(ROOT, receipt)
            changed = copy.deepcopy(receipt)
            changed['qualified'] = False
            with self.assertRaises(ValueError):
                source.original_module(ROOT, changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['after'][source.recipe.FIXTURE]['bytes'] += 1
            with self.assertRaises(ValueError):
                source.original_module(ROOT, changed)
            path = work / 'matched.rs'
            entry = source.retain(ROOT, path.relative_to(ROOT), module)
            self.assertEqual(source.retain(ROOT, path.relative_to(ROOT), module), entry)
            path.write_bytes(b'previous module')
            with self.assertRaisesRegex(ValueError, 'without overwrite'):
                source.retain(ROOT, path.relative_to(ROOT), module)
            self.assertEqual(path.read_bytes(), b'previous module')

    def test_failed_module_capture_keeps_unqualified_outer_receipt(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-capture-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(source, 'original_module', side_effect=ValueError('controlled module refusal')), \
                    self.assertRaisesRegex(ValueError, 'controlled module refusal'):
                capture.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertEqual(receipt['error'], 'controlled module refusal')

    def test_historical_transport_reads_only_other_twenty_blobs(self):
        previous = {capture.ART + f'/previous-{index}.patch': f'controlled previous {index}\n'.encode() for index in range(20)}
        selected = capture.ART + '/prune_window_original.patch'
        calls = []
        def git(*arguments):
            if arguments[0] == 'ls-tree':
                return ('\0'.join([*previous, selected]) + '\0').encode()
            self.assertEqual(arguments[0], 'show')
            name = arguments[1].removeprefix(capture.BASE + ':')
            self.assertIn(name, previous, 'selected generated blob must never be requested')
            calls.append(name)
            return previous[name]
        with patch.object(capture, 'git', side_effect=git):
            result = capture.historical_inputs()
        self.assertEqual(calls, list(previous))
        self.assertEqual(result, {name: capture.pin(body) for name, body in previous.items()})

    def test_wrong_or_duplicate_membership_refuses_before_blob_reads(self):
        for names in ([f'previous-{index}.patch' for index in range(21)], ['duplicate.patch'] * 21):
            with patch.object(capture, 'git', return_value=('\0'.join(names) + '\0').encode()) as git, \
                    self.assertRaisesRegex(AssertionError, 'twenty-one historical archives'):
                capture.historical_inputs()
            self.assertEqual(git.call_count, 1)

    def test_bad_usage_refuses_and_source_mode_cannot_enter_native_preparation(self):
        for arguments in ([], ['unknown'], ['--source-only'], ['freeze', '--source-only', 'target/fresh.json']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                capture.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with patch.object(capture, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(capture, 'freeze') as freeze, patch.object(capture, 'expected') as expected, \
                patch.object(capture, 'seal') as seal, redirect_stdout(io.StringIO()):
            self.assertEqual(capture.main(['--source-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with('target/fresh.json')
            freeze.assert_not_called()
            expected.assert_not_called()
            seal.assert_not_called()


if __name__ == '__main__':
    unittest.main()
