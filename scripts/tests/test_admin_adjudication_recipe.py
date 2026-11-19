"""Original adjudication source and publisher controls for admin_adjudication_recipe.py."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_adjudication_recipe as recipe


class AdjudicationRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT,
            recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0759')).read(recipe.FIXTURE)

    def test_explicit_later_history_restores_source_absent_from_original_base(self):
        base = recipe.driver.resolve(ROOT, recipe.CONFIGURATION['base_unit'])
        later = recipe.driver.resolve(ROOT, recipe.CONFIGURATION['authored_unit'])
        with self.assertRaises(ValueError):
            recipe.driver.resolve(ROOT, recipe.CONFIGURATION['authored_unit'], history=base)
        before = (ROOT / recipe.MAIN).read_bytes()
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-history-control-') as name:
            output = (Path(name) / 'baseline.patch').relative_to(ROOT)
            receipt = recipe.generate(ROOT, output, source_history=later)
            self.assertEqual(receipt['source_history'], later)
            self.assertEqual(receipt['base_revision'], base)
            self.assertEqual(receipt['authored_revision'], later)
            self.assertEqual(receipt['published_patch'], {'bytes': 25267,
                'sha256': 'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0'})
            self.assertTrue(receipt['qualified'])
            self.assertEqual(len(receipt['mechanics']), 6)
            self.assertTrue(all(step['returncode'] == 0 for step in receipt['mechanics']))
            self.assertEqual((ROOT / receipt['work'] / 'after' / (recipe.driver.SUPPORT + recipe.MODULE + '.rs')).read_bytes(),
                recipe.experiment_source(self.fixture))
            with self.assertRaises(ValueError):
                recipe.generate(ROOT, output, source_history=later)
            absent = output.with_name('absent.patch')
            with self.assertRaises(ValueError):
                recipe.generate(ROOT, absent, source_history=base)
            self.assertFalse((ROOT / absent).exists())
        self.assertEqual((ROOT / recipe.MAIN).read_bytes(), before)

    def test_explicit_history_public_cli_and_usage_refusals(self):
        later = recipe.driver.resolve(ROOT, recipe.CONFIGURATION['authored_unit'])
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-history-cli-') as name:
            output = (Path(name) / 'baseline.patch').relative_to(ROOT)
            command = [sys.executable, '-B', 'scripts/project_env.py', sys.executable,
                       '-B', str(Path(recipe.__file__).relative_to(ROOT))]
            result = subprocess.run([*command, '--source-history', later, str(output)],
                                    cwd=ROOT, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stderr, b'')
            self.assertIn(b'Historical fixture regenerated:', result.stdout)
            self.assertEqual(recipe.driver.identity((ROOT / output).read_bytes()), {'bytes': 25267,
                'sha256': 'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0'})
            missing = output.with_name('missing.patch')
            for arguments, status in ((['--source-history', 'main', str(missing)], 1),
                                      (['--source-history'], 2), (['--unknown'], 2)):
                result = subprocess.run([*command, *arguments], cwd=ROOT, capture_output=True)
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertEqual(result.stdout, b'')
                self.assertFalse((ROOT / missing).exists())

    def test_original_four_orders_preserve_complete_stored_attempt_observations(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 629)
        self.assertEqual(recipe.driver.identity(body), {'bytes': 23758,
            'sha256': 'f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c'})
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertIn(b'ADMIN_ADJUDICATION_JSON', body)
        self.assertIn(b'failed_known', body)
        self.assertIn(b'assert!(new["closed_at"].is_null());', body)
        self.assertNotIn(b'async fn hold_shared(', body)
        self.assertTrue(self.fixture.startswith(body))

    def test_missing_or_ambiguous_later_boundary_refuses(self):
        marker = b'\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
        for source in (self.fixture.replace(marker, b'\nasync fn other() {\n'), self.fixture + marker):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_publisher_width_adjustment_preserves_payload_and_other_headers(self):
        main = f'diff --git a/{recipe.MAIN} b/{recipe.MAIN}\n'.encode()
        name = recipe.driver.SUPPORT + recipe.MODULE + '.rs'
        module = f'diff --git a/{name} b/{name}\nnew file mode 100644\n'.encode()
        body = b'--- a/main.rs\n+++ b/main.rs\n@@ -1986,3 +1986,6 @@ previous\n context\n+new\n'
        payload = b'--- /dev/null\n+++ b/module.rs\n@@ -0,0 +1,629 @@\n+index 12345678..abcdef12\n'
        native = main + b'index 12345678..abcdef12 100644\n' + body + module + b'index 00000000..fb977ece\n' + payload
        expected = main + b'index 1234567..abcdef1 100644\n' + body + module + b'index 0000000..fb977ec\n' + payload
        self.assertEqual(recipe.historical_index_width(native), expected)
        for broken in (native + module, native.replace(b'index 00000000..fb977ece', b'index malformed'),
                       native.replace(b'index 12345678..abcdef12 100644', b'index 1234567..abcdef1 100644')):
            with self.subTest(patch_bytes=len(broken)), self.assertRaises(ValueError):
                recipe.historical_index_width(broken)


if __name__ == '__main__':
    unittest.main()
