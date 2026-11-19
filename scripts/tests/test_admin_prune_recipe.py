"""Original prune source and publisher framing controls for admin_prune_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_prune_recipe as recipe


class PruneRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT,
            recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0757')).read(recipe.FIXTURE)

    def test_original_four_orders_keep_retention_and_structured_readbacks(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(recipe.driver.identity(body), {'bytes': 24646,
            'sha256': '5562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f'})
        self.assertEqual(len(body.splitlines()), 660)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertIn(b'ADMIN_PRUNE_JSON', body)
        self.assertIn(b'quarantined', body)
        self.assertIn(b'assert_eq!(reply.2["deleted_delivered"], 1);', body)
        self.assertIn(b'.find(|r| r["command_id"] == t.retained_command)', body)
        self.assertNotIn(b'async fn hold_shared(', body)
        self.assertTrue(self.fixture.startswith(body))

    def test_missing_or_ambiguous_later_boundary_refuses(self):
        marker = b'\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
        for source in (self.fixture.replace(marker, b'\nasync fn other() {\n'), self.fixture + marker):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_publisher_format_preserves_payload_and_refuses_unknown_headers(self):
        main = f'diff --git a/{recipe.MAIN} b/{recipe.MAIN}\n'.encode()
        module = f'diff --git a/{recipe.FIXTURE} b/{recipe.FIXTURE}\nnew file mode 100644\n'.encode()
        main_body = b'--- a/main.rs\n+++ b/main.rs\n@@ -1983,3 +1983,6 @@\n context\n+new\n'
        module_body = b'--- /dev/null\n+++ b/module.rs\n@@ -0,0 +1,660 @@\n+index 00000000..12345678\n'
        native = (main + b'index 12345678..abcdef12 100644\n'
                  + main_body.replace(b' @@\n', b' @@ async fn previous_test() {\n')
                  + module + b'index 00000000..fb977ece\n' + module_body)
        self.assertEqual(recipe.historical_headers(native), main + main_body + module + module_body)
        for broken in (native.replace(b'index 12345678..abcdef12 100644', b'index malformed'),
                       native.replace(b'+1,660', b'+1,661'), native + module,
                       native + b'@@ -1 +1 @@\n+extra\n'):
            with self.subTest(patch_bytes=len(broken)), self.assertRaises(ValueError):
                recipe.historical_headers(broken)


if __name__ == '__main__':
    unittest.main()
