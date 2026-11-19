"""Custody controls for prune_adjacent_freeze.py and prune_adjacent_verify.py."""
import copy
import io
import json
from contextlib import redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_adjacent_freeze as freeze
import prune_adjacent_verify as verify


class PruneAdjacentOutputControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plan_bytes = (ROOT / freeze.ORIGINAL_PLAN).read_bytes()
        cls.plan = json.loads(cls.plan_bytes)

    def test_real_preparation_writes_exact_plan_and_binds_original_archive_custody(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-freeze-control-') as name:
            output = Path(name) / 'source.json'
            receipt = freeze.source_only(output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertIn('no fresh native listing', receipt['scope'])
            manifest = receipt['manifest']
            self.assertTrue(manifest['path'].startswith('target/'))
            self.assertEqual((ROOT / manifest['path']).read_bytes(), self.plan_bytes)
            verify.verify_manifest(ROOT, {'expected_manifest': manifest, 'expected_suites': self.plan})
            archive_source = receipt['archive_source']
            source = {'archive': archive_source['archive'],
                'archive_source_inputs': archive_source['producer_inputs'],
                'historical_producers': {archive_source['archive']['path']:
                    {key: archive_source['archive'][key] for key in ('bytes', 'sha256')}}}
            self.assertEqual(freeze.bind_archive(ROOT, source), archive_source['archive'])
            for field in ('archive_source_inputs', 'archive'):
                changed = copy.deepcopy(source)
                if field == 'archive_source_inputs':
                    changed[field].clear()
                else:
                    changed[field]['bytes'] += 1
                with self.assertRaises(AssertionError):
                    freeze.bind_archive(ROOT, changed)
            raw = output.read_bytes()
            with self.assertRaises(ValueError):
                freeze.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), raw)

    def test_writer_refuses_source_paths_existing_output_and_invalid_plans(self):
        with self.assertRaises(ValueError):
            freeze.write_manifest(ROOT, Path(freeze.ORIGINAL_PLAN), self.plan)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-manifest-control-') as name:
            output = Path(name) / 'manifest.json'
            output.write_bytes(b'existing')
            with self.assertRaises(ValueError):
                freeze.write_manifest(ROOT, output.relative_to(ROOT), self.plan)
            self.assertEqual(output.read_bytes(), b'existing')
            output.unlink()
            changed = copy.deepcopy(self.plan)
            changed[0]['summary'][1] = '0'
            failed = copy.deepcopy(self.plan)
            first = next(iter(failed[0]['named_results']))
            failed[0]['named_results'][first] = 'FAILED'
            for plan in (self.plan[:-1], self.plan[:-1] + [self.plan[0]], changed, failed):
                with self.assertRaises(AssertionError):
                    freeze.write_manifest(ROOT, output.relative_to(ROOT), plan)
                self.assertFalse(output.exists())

    def test_verifier_follows_bank_path_and_refuses_changed_or_linked_manifests(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-manifest-reader-') as name:
            output = Path(name) / 'manifest.json'
            manifest = freeze.write_manifest(ROOT, output.relative_to(ROOT), self.plan)
            bank = {'expected_manifest': manifest, 'expected_suites': self.plan}
            verify.verify_manifest(ROOT, bank)
            changed = copy.deepcopy(bank)
            changed['expected_suites'] = self.plan[:-1]
            with self.assertRaises(AssertionError):
                verify.verify_manifest(ROOT, changed)
            linked = Path(name) / 'linked.json'
            linked.symlink_to(output)
            changed = copy.deepcopy(bank)
            changed['expected_manifest']['path'] = linked.relative_to(ROOT).as_posix()
            with self.assertRaises(AssertionError):
                verify.verify_manifest(ROOT, changed)
            changed['expected_manifest']['path'] = freeze.ORIGINAL_PLAN
            with self.assertRaises(ValueError):
                verify.verify_manifest(ROOT, changed)
            changed = copy.deepcopy(bank)
            del changed['expected_manifest']['path']
            with self.assertRaisesRegex(AssertionError, 'current target manifest custody'):
                verify.verify_manifest(ROOT, changed)
            output.write_bytes(self.plan_bytes + b'changed')
            with self.assertRaises(AssertionError):
                verify.verify_manifest(ROOT, bank)

    def test_writer_failure_keeps_outer_receipt_unqualified_after_source_success(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-freeze-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(freeze, 'write_manifest', side_effect=ValueError('controlled manifest failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled manifest failure'):
                freeze.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertNotIn('manifest', receipt)
            self.assertEqual(receipt['error'], 'controlled manifest failure')

    def test_explicit_source_cli_never_freezes_a_native_bank(self):
        with patch.object(freeze, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(freeze, 'freeze') as native, redirect_stdout(io.StringIO()) as output:
            self.assertEqual(freeze.main(['--source-only', 'target/FRESH/source.json']), 0)
            prepare.assert_called_once_with('target/FRESH/source.json')
            native.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})


if __name__ == '__main__':
    unittest.main()
