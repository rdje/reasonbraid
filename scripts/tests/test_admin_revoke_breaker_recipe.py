"""Original four-verb population and source-closure controls."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_revoke_breaker_recipe as recipe
import admin_revoke_breaker_inputs as inputs


class RevokeBreakerRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = recipe.driver.GitSources(ROOT, recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0746'))
        cls.revocation = source.read(recipe.REVOCATION)
        cls.breaker = source.read(recipe.BREAKER)

    def test_original_sixteen_cases_keep_both_families_and_original_observer(self):
        body = recipe.experiment_source(self.revocation, {recipe.BREAKER: self.breaker})
        self.assertEqual(len(body.splitlines()), 594)
        self.assertEqual(body.count(b'#[tokio::test]'), 16)
        for verb in (b'Grant', b'Boundary', b'Arm', b'Reset'):
            for order in (b'Live', b'FreshRetired', b'QueuedRetired', b'EarlierAction'):
                self.assertEqual(body.count(b'run(Verb::' + verb + b', Order::' + order + b')'), 1)
        self.assertIn(inputs.QUEUED_HOLDER.encode(), body)
        self.assertIn(b'after.admissions.iter().all(|a| a["decision"] != "allowed")', body)
        self.assertIn(b'70_044_461', body)
        self.assertNotIn(b'hold_target(', body)
        self.assertNotIn(b'principal refusal precedes admission', body)
        self.assertNotIn(b'same_tenant_role', body)

    def test_companion_and_changed_shared_sites_refuse(self):
        for revocation, additional in (
                (self.revocation, {}),
                (self.revocation, {recipe.BREAKER: self.breaker, 'extra.rs': b''}),
                (self.revocation.replace(b'struct HeldTarget {', b'struct Other {'),
                 {recipe.BREAKER: self.breaker}),
                (self.revocation, {recipe.BREAKER: self.breaker.replace(b'async fn a_arm_live()', b'async fn z_arm_live()')})):
            with self.subTest(paths=list(additional)), self.assertRaises(ValueError):
                recipe.experiment_source(revocation, additional)

    def test_multisource_composition_keeps_original_suite_and_new_module_extent(self):
        before = b'fn original_control() {}\n'
        old, new = recipe.driver.source_images(before, self.revocation, recipe.MODULE,
            lambda source: recipe.experiment_source(source, {recipe.BREAKER: self.breaker}),
            placement='append', main_source=recipe.MAIN)
        self.assertEqual(old, {recipe.MAIN: before})
        self.assertEqual(set(new), {recipe.MAIN, recipe.driver.SUPPORT + recipe.MODULE + '.rs'})
        self.assertTrue(new[recipe.MAIN].startswith(before + b'\n'))
        self.assertIn(b'mod admin_revoke_breaker_retirement;', new[recipe.MAIN])


if __name__ == '__main__':
    unittest.main()
