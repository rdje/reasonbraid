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

    def test_both_entry_points_use_the_same_source_only_preparation_contract(self):
        for consumer in (legacy, git_setup):
            with self.subTest(consumer=consumer.__name__), patch.object(
                    preparation, 'prepare', return_value={'qualified': True}) as call:
                self.assertEqual(consumer.source_only('target/FRESH/source.json'), {'qualified': True})
                self.assertEqual(call.call_args.args,
                    (ROOT, Path('target/FRESH/source.json'), projection.project,
                     'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py'))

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
