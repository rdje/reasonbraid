"""Original combined node-program controls for admin_node_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_node_recipe as recipe
import admin_node_inputs as inputs


class NodeRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT,
            recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0748')).read(recipe.FIXTURE)

    def test_original_seven_kinds_and_twenty_eight_orders_survive(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 1056)
        self.assertEqual(body.count(b'#[tokio::test]'), 28)
        for verb, _ in recipe.POPULATION:
            for order in recipe.ORDERS:
                self.assertEqual(body.count(f'run(Verb::{verb}, Order::{order}).await;'.encode()), 1)
        for name in ('BUDGETS', 'VERBS', 'TARGET_SETUP', 'DOMAIN_ROWS', 'CHECKS'):
            self.assertIn(getattr(inputs, name).encode(), body)
        self.assertIn(b'.contains(if matches!(verb.mode(), GuardMode::Exclusive)', body)
        self.assertIn(b'B retirement cannot commit before the admitted action finishes', body)
        self.assertNotIn(b'shared_issuance', body)
        self.assertNotIn(b'ADMIN_TOKEN', body)

    def test_changed_shared_controls_and_source_sites_refuse(self):
        for source in (
                self.fixture.replace(b'async fn run(order: Order)', b'async fn other(order: Order)'),
                self.fixture.replace(b'run(Order::Live).await;', b'run(Order::EarlierAction).await;'),
                self.fixture.replace(b'// A compatible living holder distinguishes Shared', b'// Different controls'),
                self.fixture.replace(b'peer_admin_token_hold()', b'other_trigger()')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_original_suite_prefix_and_module_extent(self):
        before = b'fn original() {}\n'
        old, new = recipe.driver.source_images(before, self.fixture, recipe.MODULE,
            recipe.experiment_source, placement='append', main_source=recipe.MAIN)
        self.assertEqual(old, {recipe.MAIN: before})
        self.assertEqual(set(new), {recipe.MAIN, recipe.driver.SUPPORT + recipe.MODULE + '.rs'})
        self.assertTrue(new[recipe.MAIN].startswith(before + b'\n'))
        self.assertEqual(new[recipe.driver.SUPPORT + recipe.MODULE + '.rs'].count(b'#[tokio::test]'), 28)


if __name__ == '__main__':
    unittest.main()
