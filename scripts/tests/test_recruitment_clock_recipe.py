"""Clock experiment controls for recruitment_clock_recipe.py and recruitment_fixture_recipe.py."""
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_clock_recipe as recipe
import recruitment_fixture_recipe as driver


class ClockRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = driver.GitSources(ROOT, driver.resolve(ROOT, 'REASONBRAID-REPAIR-0730')).read(recipe.FIXTURE)

    def test_original_six_controls_and_lifetime_exception_are_preserved(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 316)
        self.assertEqual(body.count(b'#[tokio::test]'), 6)
        self.assertIn(b'Only the lifetime changes bypass public writers.', body)
        self.assertIn(b'"recruitment": false', body)
        self.assertIn(b'"the local subscriber keeps its offer"', body)
        self.assertNotIn(b'pub(super)', body)
        self.assertIn(b'open clock baseline', body)

    def test_ambiguous_or_changed_source_sites_refuse(self):
        for source in (self.fixture.replace(b'pub(super) async fn past_expiry(', b'async fn past_expiry('),
                       self.fixture + b'// open clock coordination\n',
                       self.fixture.replace(b'pub(super) async fn set_expiry(', b'async fn other(')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_shared_driver_registers_exactly_one_safe_module(self):
        profiles = b'unchanged\nuse std::net::SocketAddr;\n'
        before, after = driver.source_images(profiles, self.fixture, recipe.MODULE, recipe.experiment_source)
        self.assertEqual(before, {driver.PROFILES: profiles})
        self.assertEqual(len(after), 2)
        self.assertEqual(after[driver.SUPPORT + recipe.MODULE + '.rs'], recipe.experiment_source(self.fixture))
        for module in ('../outside', 'nested/name', 'MixedCase', ''):
            with self.subTest(module=module), self.assertRaises(ValueError):
                driver.source_images(profiles, self.fixture, module, recipe.experiment_source)
        with self.assertRaises(ValueError):
            driver.source_images(after[driver.PROFILES], self.fixture, recipe.MODULE, recipe.experiment_source)

    def test_shared_driver_runs_native_mechanics_and_refuses_output_reuse_or_collision(self):
        profiles = b'use std::net::SocketAddr;\n'
        original = SimpleNamespace(read=lambda _name: profiles)
        authored = SimpleNamespace(read=lambda _name: self.fixture)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fixture-driver-controls-') as temporary:
            directory = Path(temporary)
            destination = (directory / 'clock.patch').relative_to(ROOT)
            with patch.object(driver, 'resolve', side_effect=['base', 'authored']), \
                    patch.object(driver, 'GitSources', side_effect=[original, authored]):
                result = recipe.generate(ROOT, destination)
            self.assertTrue(result['qualified'])
            self.assertEqual([row['returncode'] for row in result['mechanics']], [0] * 6)
            self.assertEqual(json.loads((directory / 'clock.json').read_text()), result)
            self.assertFalse(any(path.name == '.git' for path in directory.rglob('*')))
            with patch.object(driver, 'resolve', side_effect=AssertionError('refuse before history')):
                for name in ('clock.patch', 'collision.json'):
                    with self.subTest(name=name), self.assertRaises(ValueError):
                        recipe.generate(ROOT, (directory / name).relative_to(ROOT))


if __name__ == '__main__':
    unittest.main()
