"""Original retirement-suite controls for admin_role_recipe.py and recruitment_fixture_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_role_recipe as recipe
import recruitment_fixture_recipe as driver


class AdminRoleRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = driver.GitSources(ROOT, driver.resolve(ROOT, 'REASONBRAID-REPAIR-0738')).read(recipe.FIXTURE)

    def test_original_four_controls_and_exclusive_holder_survive(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 640)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        self.assertIn(b'reasonbraid_server::create_grant', body)
        self.assertIn(b'GrantAction::TenantAdmin', body)
        self.assertIn(b'&[(tenant, tenant_transaction::GuardMode::Exclusive)]', body)
        self.assertIn(b'tx.connection(tenant, tenant_transaction::GuardMode::Exclusive)', body)
        self.assertNotIn(b'e_same_tenant_self_retirement', body)
        self.assertNotIn(b'f_invalid_reason_keeps_admission', body)

    def test_missing_or_duplicated_source_sites_refuse(self):
        for source in (self.fixture.replace(b'&[(tenant, tenant_transaction::GuardMode::Shared)]',
                                            b'&[(tenant, tenant_transaction::GuardMode::Exclusive)]'),
                       self.fixture + b'\n/// The principal and target scopes coincide: Exclusive must remain the final\n',
                       self.fixture.replace(b'//! Ordinary public privileged-caller controls,', b'//! Other controls,')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_driver_uses_the_named_retirement_suite_and_refuses_nonportable_source_paths(self):
        main = b'fn existing() {}\n'
        before, after = driver.source_images(main, b'fn input() {}\n', recipe.MODULE, lambda raw: raw,
                                             placement='append', main_source=recipe.MAIN)
        self.assertEqual(before, {recipe.MAIN: main})
        self.assertNotIn(driver.PROFILES, after)
        self.assertEqual(after[recipe.MAIN], main + (
            b'\n#[path = "support/admin_role_retirement_baseline.rs"]\nmod admin_role_retirement_baseline;\n'))
        for name in ('../outside.rs', '/outside.rs', './source.rs', 'nested\\source.rs', 'source.py'):
            with self.subTest(name=name), self.assertRaises(ValueError):
                driver.source_images(main, b'', recipe.MODULE, lambda raw: raw, main_source=name)


if __name__ == '__main__':
    unittest.main()
