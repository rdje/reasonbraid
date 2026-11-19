"""Archive-free adjudication_baseline.py / adjudication_seal.py source controls."""
import copy
import io
import json
from contextlib import redirect_stderr
from pathlib import Path
import sys
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjudication_baseline as baseline
import adjudication_seal as seal
import adjudication_projection as projection
import admin_node_projection as preparation
import admin_node_recipe
import adjudication_baseline_outputs as outputs


class AdjudicationSourcePreparationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = admin_node_recipe.original_controls(ROOT)

    def test_four_original_orders_and_only_stored_adjudication_remain(self):
        candidate, report = projection.project(self.original.decode())
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertEqual(len(report['common_helpers']), 17)
        for number, suffix in enumerate(('live', 'fresh_retired', 'queued_retired', 'earlier_action'), 1):
            self.assertIn(f'async fn case_7_{number}_adjudicate_{suffix}()', candidate)
        self.assertIn('"verdict":"failed_known"', candidate)
        self.assertIn('ADMIN_ADJUDICATION_JSON', candidate)
        self.assertIn('assert!(new["closed_at"].is_null());', candidate)
        self.assertNotIn('Verb::', candidate)
        self.assertNotIn('original_reservation', candidate)

    def test_source_entry_point_uses_the_real_projector_and_bad_usage_refuses(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-output-control-') as name:
            destination = Path(name) / 'source.json'
            receipt = baseline.source_only(destination.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['formatted'], {'bytes': 23758,
                'sha256': 'f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c'})
            written = receipt['outputs']
            archive = outputs.archive_path(ROOT, written['archive'])
            self.assertEqual(baseline.archive_path({'archive': written['archive']}), archive)
            self.assertEqual(seal.helpers['archive_path']({'archive': written['archive']}), archive)
            self.assertEqual(written['archive']['bytes'], 25267)
            self.assertEqual(written['archive']['sha256'],
                'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0')
            self.assertTrue(archive.is_relative_to(ROOT / 'target'))
            self.assertEqual(written['native_diff']['returncode'], 1)
            self.assertEqual(json.loads((ROOT / written['native_receipt']['path']).read_text()), written['native_diff'])
            self.assertEqual(len(receipt['expected']), 91)
            self.assertEqual(list(receipt['expected'].values()).count('FAILED'), 2)
            self.assertEqual(len(receipt['output_mechanics']), 6)
            self.assertTrue(all(step['returncode'] == 0 for step in receipt['output_mechanics']))
            before = outputs.source_image(ROOT, written, 'before', baseline.MAIN).read_bytes()
            after = outputs.source_image(ROOT, written, 'after', baseline.MAIN).read_bytes()
            fixture = outputs.source_image(ROOT, written, 'after', baseline.MODULE).read_bytes()
            self.assertEqual(after, before + baseline.APPEND)
            self.assertEqual(outputs.identity(fixture), receipt['formatted'])
            raw = destination.read_bytes()
            with self.assertRaises(ValueError):
                baseline.source_only(destination.relative_to(ROOT))
            self.assertEqual(destination.read_bytes(), raw)
        for arguments in ([], ['unknown'], ['--source-only'], ['run', 'extra']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()) as error:
                self.assertEqual(baseline.main(arguments), 2)
                self.assertIn('usage:', error.getvalue())
        with patch.object(preparation, 'run_cli', return_value=0) as call:
            self.assertEqual(baseline.main(['--source-only', 'target/FRESH/source.json']), 0)
            call.assert_called_once_with(baseline.source_only, 'target/FRESH/source.json')

    def test_writer_and_archive_reader_refuse_source_paths_stale_outputs_and_wrong_identity(self):
        with self.assertRaises(ValueError):
            outputs.write_outputs(ROOT, Path('docs/baseline.patch'), b'', b'')
        with self.assertRaises(ValueError):
            outputs.expected_results({}, b'')
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-custody-control-') as name:
            path = Path(name) / 'baseline.patch'
            path.write_bytes(b'existing')
            with self.assertRaises(ValueError):
                outputs.write_outputs(ROOT, path.relative_to(ROOT), b'', b'')
            self.assertEqual(path.read_bytes(), b'existing')
            entry = outputs.pin_file(ROOT, path)
            self.assertEqual(outputs.archive_path(ROOT, entry), path)
            changed = dict(entry, bytes=entry['bytes'] + 1)
            with self.assertRaisesRegex(ValueError, 'identity changed'):
                outputs.archive_path(ROOT, changed)
            with self.assertRaises(ValueError):
                outputs.archive_path(ROOT, dict(entry, path='docs/baseline.patch'))
            linked = Path(name) / 'linked.patch'
            linked.symlink_to(path)
            with self.assertRaises(ValueError):
                outputs.archive_path(ROOT, dict(entry, path=linked.relative_to(ROOT).as_posix()))
            with self.assertRaises(ValueError):
                outputs.source_image(ROOT, {'source_trees': {'before': 'docs'}}, 'before', 'README.md')

    def test_failed_writer_cannot_qualify_after_successful_projection(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-writer-failure-') as name:
            output = Path(name) / 'failure.json'
            with patch.object(outputs, 'write_outputs', side_effect=ValueError('controlled archive failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled archive failure'):
                baseline.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['projection_receipt']['qualified'])
            self.assertEqual(receipt['error'], 'controlled archive failure')
            self.assertNotIn('output_mechanics', receipt)

    def test_failed_native_diff_retains_actual_result_and_raw_logs(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-native-failure-') as name:
            output = Path(name) / 'baseline.patch'
            failed = subprocess.CompletedProcess([], 2, stdout=b'controlled output', stderr=b'controlled error')
            with patch.object(outputs.subprocess, 'run', return_value=failed), \
                    self.assertRaisesRegex(ValueError, 'native output retained'):
                outputs.write_outputs(ROOT, output.relative_to(ROOT), b'before\n', b'after\n')
            work, = Path(name).glob('adjudication-diff-*')
            self.assertEqual(json.loads((work / 'native_diff.json').read_text())['returncode'], 2)
            self.assertEqual((work / 'generated_raw.patch').read_bytes(), b'controlled output')
            self.assertEqual((work / 'diff.stderr.log').read_bytes(), b'controlled error')
            self.assertFalse(output.exists())

    def test_sealer_uses_the_same_source_identity_and_mechanics_contract(self):
        receipt = {'qualified': True, 'scope': 'Source reconstruction control',
                   'after': {preparation.ORIGINAL_MODULE: baseline.pin(self.original)},
                   'mechanics': [{'returncode': 0} for _ in range(6)]}
        seal.helpers['verify_original_source'](receipt, self.original)
        refused = copy.deepcopy(receipt)
        refused['qualified'] = False
        failed = copy.deepcopy(receipt)
        failed['mechanics'][1]['returncode'] = 1
        short = copy.deepcopy(receipt)
        short['mechanics'].pop()
        for saved, source in ((refused, self.original), (failed, self.original),
                              (short, self.original), (receipt, self.original + b'changed')):
            with self.assertRaises(AssertionError):
                seal.helpers['verify_original_source'](saved, source)


if __name__ == '__main__':
    unittest.main()
