"""Archive-free adjudication_baseline.py / adjudication_seal.py source controls."""
import copy
import io
from contextlib import redirect_stderr
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjudication_baseline as baseline
import adjudication_seal as seal
import adjudication_projection as projection
import admin_node_projection as preparation
import admin_node_recipe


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
        with patch.object(preparation, 'prepare', return_value={'qualified': True}) as call:
            self.assertEqual(baseline.source_only('target/FRESH/source.json'), {'qualified': True})
            self.assertEqual(call.call_args.args,
                (ROOT, Path('target/FRESH/source.json'), projection.project,
                 'docs/tasks/artifacts/peer-collab/adjudication_projection.py'))
        for arguments in ([], ['unknown'], ['--source-only'], ['run', 'extra']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()) as error:
                self.assertEqual(baseline.main(arguments), 2)
                self.assertIn('usage:', error.getvalue())
        with patch.object(preparation, 'run_cli', return_value=0) as call:
            self.assertEqual(baseline.main(['--source-only', 'target/FRESH/source.json']), 0)
            call.assert_called_once_with(baseline.source_only, 'target/FRESH/source.json')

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
