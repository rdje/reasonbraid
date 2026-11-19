"""Original close experiment controls for recruitment_close_retirement_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_close_retirement_recipe as recipe


class CloseRetirementRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT, recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0734')).read(recipe.FIXTURE)

    def test_original_five_cases_and_blocker_assertions_survive_without_later_scope_helper(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 557)
        self.assertEqual(body.count(b'#[tokio::test]'), 5)
        for name in (b'Order::Live', b'Order::Minimum', b'Order::FreshWriterFirst',
                     b'Order::QueuedWriterFirst', b'Order::CloseFirst'):
            self.assertIn(name, body)
        self.assertIn(b'issue_for_foreign_role', body)
        self.assertIn(b'owned closing-principal baseline', body)
        self.assertIn(b'.blockers.contains(', body)
        self.assertNotIn(b'scope_refusal_retains_principal_guard', body)
        self.assertNotIn(b'Scope overflow still writes close admissions', body)

    def test_missing_or_ambiguous_original_selection_sites_refuse(self):
        for source in (self.fixture + b'// owned closing-principal control\n',
                       self.fixture.replace(b'/// Scope overflow still writes close admissions', b'/// Other scope'),
                       self.fixture.replace(b'async fn live_foreign_initiator_closes_with_two_admissions()',
                                            b'async fn other()')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)


if __name__ == '__main__':
    unittest.main()
