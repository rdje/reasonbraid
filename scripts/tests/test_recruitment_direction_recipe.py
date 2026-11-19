"""Original experiment controls for recruitment_direction_recipe.py and recruitment_fixture_recipe.py."""
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_direction_recipe as recipe
import recruitment_fixture_recipe as driver


class DirectionRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = driver.GitSources(ROOT, driver.resolve(ROOT, 'REASONBRAID-REPAIR-0730')).read(recipe.FIXTURE)

    def test_original_five_controls_trigger_and_visible_admission_contract_are_retained(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 422)
        self.assertEqual(body.count(b'#[tokio::test]'), 5)
        self.assertEqual(body.count(b'open_direction_baseline_pause'), 5)
        self.assertEqual(body.count(b'assert_eq!(during.invitations, (1, 0));'), 2)
        self.assertEqual(body.count(b'assert_eq!(during.invitations, (0, 0));'), 1)
        self.assertIn(b'wait.query.starts_with("INSERT INTO recruitment_offers")', body)
        self.assertIn(b'reasonbraid_core::AgentRoleId', body)
        self.assertNotIn(b'reasonbraid_core::RoleId', body)
        self.assertIn(b'"earlier selected foreign offer commits on release"', body)
        self.assertIn(b'"recruitment": false', body)

    def test_missing_or_duplicated_transformation_extents_refuse(self):
        for source in (self.fixture + b'// open_direction_coordination_pause\n',
                       self.fixture.replace(b'        Order::OpenFirst(side) => {',
                                            b'        Order::Other(side) => {', 1),
                       self.fixture.replace(b'wait.query.contains(', b'wait.query.starts_with(', 1)):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_failed_shared_mechanics_keeps_an_unqualified_receipt(self):
        original = SimpleNamespace(read=lambda _name: b'use std::net::SocketAddr;\n')
        authored = SimpleNamespace(read=lambda _name: self.fixture)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='direction-failed-receipt-') as temporary:
            directory = Path(temporary)
            with patch.object(driver, 'resolve', side_effect=['base', 'authored']), \
                    patch.object(driver, 'GitSources', side_effect=[original, authored]), \
                    patch.object(driver.support, 'tree_apply_roundtrip', side_effect=ValueError('native state mismatch')):
                with self.assertRaisesRegex(ValueError, 'native state mismatch'):
                    recipe.generate(ROOT, (directory / 'direction.patch').relative_to(ROOT))
            receipt = json.loads((directory / 'direction.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual(receipt['error'], 'native state mismatch')
            self.assertNotIn('mechanics', receipt)
            self.assertEqual(receipt['after'][driver.SUPPORT + recipe.MODULE + '.rs']['bytes'],
                             len(recipe.experiment_source(self.fixture)))


if __name__ == '__main__':
    unittest.main()
