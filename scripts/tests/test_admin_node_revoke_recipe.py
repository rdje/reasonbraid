"""Original four-case source controls for admin_node_revoke_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_node_revoke_recipe as recipe


class NodeRevokeRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT,
            recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0749')).read(recipe.FIXTURE)

    def test_original_four_orders_and_assertions_survive_without_later_observers(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 592)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertIn(b'B retirement cannot commit before the admitted action finishes', body)
        self.assertIn(b'node_certificates', body)
        self.assertIn(b'GuardMode::Exclusive', body)
        self.assertNotIn(b'ADMIN_NODE_REVOKE_JSON', body)
        self.assertNotIn(b'serde::Serialize', body)
        self.assertNotIn(b'async fn exclusive_target(', body)

    def test_missing_or_changed_original_recovery_sites_refuse(self):
        for source in (
                self.fixture.replace(b'// A live Shared target holder must block', b'// Different controls'),
                self.fixture.replace(b'#[derive(Debug, serde::Serialize)]\nstruct Wait', b'#[derive(Debug)]\nstruct Wait'),
                self.fixture.replace(b'"ADMIN_NODE_REVOKE_JSON {}"', b'"different observation"')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)


if __name__ == '__main__':
    unittest.main()
