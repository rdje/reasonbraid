"""Original authority-contract source controls for admin_settlement_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_settlement_recipe as recipe
import admin_settlement_inputs as inputs


class SettlementRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.GitSources(ROOT, recipe.resolve(ROOT, 'REASONBRAID-REPAIR-0743')).read(recipe.FIXTURE)

    def test_original_five_cases_keep_old_claims_and_fresh_admission_expectations(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 509)
        self.assertEqual(body.count(b'#[tokio::test]'), 5)
        self.assertIn(b'format!("retire:{role}:{thread}")', body)
        self.assertIn(b'assert_eq!(after.admissions.len(), 3);', body)
        self.assertIn(b'fresh settlement must refuse the administrator retired during its claim wait', body)
        self.assertIn(b'B retirement must wait for the earlier admitted A settlement command', body)
        self.assertIn(inputs.OBSERVE_FOREIGN.encode(), body)
        self.assertIn(inputs.ASSERT_ORIGINAL.encode(), body)
        self.assertNotIn(b'retirement-cleanup:', body)
        self.assertNotIn(b'retirement_cause', body)
        self.assertNotIn(b'async fn pending(', body)

    def test_changed_or_ambiguous_shared_source_seams_refuse(self):
        for source in (self.fixture.replace(b'async fn pending(', b'async fn other('),
                       self.fixture.replace(b'writer_finished={writer_finished:?} admin=', b'other trace'),
                       self.fixture.replace(b'async fn settlement_control(', b'async fn other(')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_append_retains_original_controls_and_refuses_repeat_or_incomplete_source(self):
        before = b'fn original_control() {}\n'
        experiment = b'\nenum SettlementOrder { Live }\n'
        after = recipe.append_source(before, experiment)
        self.assertEqual(after, before + experiment)
        for source in (after, before.rstrip()):
            with self.assertRaises(ValueError):
                recipe.append_source(source, experiment)


if __name__ == '__main__':
    unittest.main()
