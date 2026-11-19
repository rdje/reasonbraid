"""Trusted-source experiment controls for recruitment_open_retirement_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_open_retirement_recipe as recipe


class OpenRetirementRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT, recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0730')).read(recipe.FIXTURE)

    def test_original_four_controls_trusted_issuance_and_held_admission_are_preserved(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 501)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        self.assertIn(b'reasonbraid_server::create_grant', body)
        self.assertIn(b'GrantAction::ThreadInvite', body)
        self.assertIn(b'format!("grt_open_role_route_{}", call.thread_id)', body)
        self.assertIn(b'assert_invitation(&during, &grant, &actor);', body)
        self.assertIn(b'"B retirement leaves the A grant"', body)
        self.assertNotIn(b'provisional admission is not visible', body)
        self.assertIn(b'#[path = "../../src/authority/transaction.rs"]', body)
        self.assertNotIn(b'use super::recruitment_guards::tenant_transaction;', body)

    def test_missing_or_duplicated_source_sites_refuse(self):
        for source in (self.fixture.replace(b'pub(super) async fn issue_for_foreign_role(', b'async fn issue_for_foreign_role('),
                       self.fixture + b'// open role retirement coordination\n',
                       self.fixture.replace(b'during.invitations.is_empty()', b'during.invitations.len() == 7')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)


if __name__ == '__main__':
    unittest.main()
