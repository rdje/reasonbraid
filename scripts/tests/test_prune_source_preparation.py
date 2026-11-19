"""Source-only consumer controls for both prune setup variants and projections."""
import json
import copy
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_node_projection as preparation
import admin_node_recipe
import prune_baseline_projection as projection
import prune_baseline_setup as legacy
import prune_baseline_setup_from_git as git_setup
import prune_baseline_outputs as outputs
import adjudication_projection
import prune_verify_restored


class PruneSourcePreparationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = admin_node_recipe.original_controls(ROOT).decode()

    def test_pure_prune_projection_keeps_four_orders_and_original_stored_premise(self):
        candidate, report = projection.project(self.original)
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertEqual(len(report['common_helpers']), 17)
        self.assertIn('"min_age_seconds"', candidate)
        self.assertIn('retained quarantine evidence', candidate)
        self.assertIn('ADMIN_PRUNE_JSON', candidate)
        self.assertNotIn('Verb::', candidate)
        with self.assertRaises(AssertionError):
            projection.project(self.original.replace('    attempt: String,', '    changed: String,'))

    def test_both_entry_points_exercise_real_writer_and_exact_original_outputs(self):
        for consumer in (legacy, git_setup):
            with self.subTest(consumer=consumer.__name__), tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-writer-controls-') as name:
                destination = Path(name) / 'source.json'
                receipt = consumer.source_only(destination.relative_to(ROOT))
                self.assertTrue(receipt['qualified'])
                self.assertEqual(receipt['formatted'], {'bytes': 24646,
                    'sha256': '5562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f'})
                result = receipt['outputs']
                self.assertEqual(result['archive']['bytes'], 26036)
                self.assertEqual(result['archive']['sha256'],
                    'b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760')
                self.assertEqual(result['expected'], json.loads((ROOT /
                    'docs/tasks/artifacts/peer-collab/prune_baseline_expected_results.json').read_text()))
                self.assertEqual(len(result['expected']), 84)
                self.assertEqual(list(result['expected'].values()).count('FAILED'), 2)
                for key in ('archive', 'raw', 'expectations'):
                    self.assertTrue(result[key]['path'].startswith('target/'))
                    self.assertTrue((ROOT / result[key]['path']).is_file())
                self.assertEqual(len(receipt['output_mechanics']), 6)
                self.assertTrue(all(step['returncode'] == 0 for step in receipt['output_mechanics']))
                raw = destination.read_bytes()
                with self.assertRaises(ValueError):
                    consumer.source_only(destination.relative_to(ROOT))
                self.assertEqual(destination.read_bytes(), raw)

    def test_writer_refuses_source_paths_existing_output_and_wrong_population(self):
        with self.assertRaises(ValueError):
            outputs.write_outputs(ROOT, Path('docs/baseline.patch'), b'', b'', {})
        prior = json.loads((ROOT / outputs.PRIOR_EXPECTATIONS).read_text())
        self.assertEqual(len(outputs.expected_results(prior)), 84)
        with self.assertRaises(ValueError):
            outputs.expected_results({**prior, 'unexpected': 'ok'})
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-output-controls-') as name:
            destination = Path(name) / 'baseline.patch'
            destination.write_bytes(b'existing')
            with self.assertRaises(ValueError):
                outputs.write_outputs(ROOT, destination.relative_to(ROOT), b'', b'', prior)
            self.assertEqual(destination.read_bytes(), b'existing')
            self.assertEqual(sorted(path.name for path in Path(name).iterdir()), ['baseline.patch'])

    def test_failed_writer_cannot_qualify_after_projection_success(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-writer-failure-') as name:
            destination = Path(name) / 'failure.json'
            with patch.object(outputs, 'write_outputs', side_effect=ValueError('controlled writer failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled writer failure'):
                legacy.source_only(destination.relative_to(ROOT))
            receipt = json.loads(destination.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['projection_receipt']['qualified'])
            self.assertEqual(receipt['error'], 'controlled writer failure')
            self.assertNotIn('output_mechanics', receipt)

    def test_adjacent_adjudication_uses_its_frozen_lexer_after_projection_refactor(self):
        candidate, report = adjudication_projection.project(self.original)
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertIn('"verdict":"failed_known"', candidate)
        self.assertNotIn('Verb::', candidate)

    def test_restored_verifier_requires_source_identity_and_six_successful_mechanics(self):
        source = self.original.encode()
        mechanics = [{'returncode': 0} for _ in range(6)]
        receipt = {'qualified': True, 'scope': 'Source reconstruction control',
                   'after': {preparation.ORIGINAL_MODULE: preparation.identity(source)},
                   'mechanics': mechanics}
        prune_verify_restored.verify_original_source(receipt, source, mechanics)
        refused = copy.deepcopy(receipt)
        refused['qualified'] = False
        failed = copy.deepcopy(receipt)
        failed['mechanics'][0]['returncode'] = 1
        for saved, body, steps in ((refused, source, mechanics),
                                   (receipt, source + b'changed', mechanics),
                                   (receipt, source, mechanics[:-1]),
                                   (failed, source, failed['mechanics'])):
            with self.assertRaises(AssertionError):
                prune_verify_restored.verify_original_source(saved, body, steps)

    def test_existing_receipt_and_failed_projection_cannot_qualify(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-preparation-controls-') as name:
            destination = Path(name) / 'source.json'
            destination.write_text('existing')
            with self.assertRaises(ValueError):
                preparation.prepare(ROOT, destination.relative_to(ROOT), projection.project,
                                    'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py')
            self.assertEqual(destination.read_text(), 'existing')
            failed = Path(name) / 'failed.json'

            def refuse(source):
                raise ValueError('controlled projection failure')

            with patch.object(preparation, 'reconstruct_original', return_value=(self.original.encode(), {})), \
                    self.assertRaisesRegex(ValueError, 'controlled projection failure'):
                preparation.prepare(ROOT, failed.relative_to(ROOT), refuse,
                    'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py')
            receipt = json.loads(failed.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual(receipt['error'], 'controlled projection failure')
            self.assertNotIn('formatted', receipt)


if __name__ == '__main__':
    unittest.main()
