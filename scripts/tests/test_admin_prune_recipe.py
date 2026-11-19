"""Original prune source and publisher framing controls for admin_prune_recipe.py."""
import copy
import io
import json
from contextlib import redirect_stderr
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_prune_recipe as recipe
import prune_source_identity as consumer
import prune_verify_signoff as signoff


class PruneRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original, cls.current, cls.base, cls.repaired, cls.fixture = consumer.source_pair(ROOT, True)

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

    def test_real_source_pair_preserves_body_and_all_eight_faults(self):
        body = recipe.experiment_source(self.fixture)
        registration = b'\n#[path = "support/admin_prune_retirement.rs"]\nmod admin_prune_retirement;\n'
        facts, refused = consumer.check_with_faults(self.original, self.current,
                                                   self.original[consumer.MAIN] + registration, body)
        source = self.original[consumer.NODE]
        start = source.index(consumer.FUNCTION)
        end = source.index(b'/// The per-command operation', start)
        self.assertEqual(consumer.pin(source[start:end].rstrip(b'\n')), {'bytes': 8081,
            'sha256': '431c3980af83009bb95153761c0bc9dde202b6be26d2a7d79f361ffd70593e3b'})
        self.assertEqual(facts['original_body'], {'bytes': 7653,
            'sha256': '9da559adbb4df759fc552781f305ac9c6a780ad6e876f5e5bc7dcccfbd01459b'})
        self.assertEqual(facts['original_four_cases'], facts['promoted_four_cases'])
        self.assertEqual(facts['borrow_operators_removed'], 0)
        self.assertEqual(set(refused), {'preceding_sibling', 'prune_body', 'following_sibling',
            'HTTP_source', 'authority_exports', 'sibling_reexport', 'ordinary_test_source', 'original_four_cases'})

    def test_named_pair_dispatch_and_invalid_arguments(self):
        for arguments in (['unknown'], ['--from-git'], ['--from-git', 'target/a', 'extra']):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(consumer.main(arguments), 2)
        with patch.object(consumer, 'prepare_report', return_value={'facts': {}}) as prepare, \
                patch('sys.stdout', new=io.StringIO()):
            self.assertEqual(consumer.main(['--from-git', 'target/FRESH/source.json']), 0)
            prepare.assert_called_once_with(ROOT, Path('target/FRESH/source.json'), from_git=True)

    def test_failed_source_check_retains_pins_and_existing_receipts(self):
        changed = dict(self.current)
        changed[consumer.NODE] = b'X' + changed[consumer.NODE][1:]
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-identity-control-') as name:
            destination = Path(name) / 'failure.json'
            with patch.object(consumer, 'source_pair', return_value=(
                    self.original, changed, self.base, self.repaired, self.fixture)), \
                    self.assertRaisesRegex(AssertionError, 'preceding siblings changed'):
                consumer.prepare_report(ROOT, destination.relative_to(ROOT), from_git=True)
            raw = destination.read_bytes()
            report = json.loads(raw)
            self.assertFalse(report['qualified'])
            self.assertTrue(report['source_reconstruction']['qualified'])
            self.assertEqual(report['current_inputs'][consumer.NODE], consumer.pin(changed[consumer.NODE]))
            with self.assertRaisesRegex(ValueError, 'fresh'):
                consumer.prepare_report(ROOT, destination.relative_to(ROOT), from_git=True)
            self.assertEqual(destination.read_bytes(), raw)

    def test_signoff_consumes_actual_source_receipt_and_refuses_broken_custody(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-signoff-control-') as name:
            receipt = consumer.prepare_report(ROOT, (Path(name) / 'source.json').relative_to(ROOT), from_git=True)
            self.assertEqual(signoff.verify_source_mechanics(receipt), 6)
            mutations = []
            for field in ('qualified', 'source_reconstruction'):
                changed = copy.deepcopy(receipt)
                if field == 'qualified':
                    changed[field] = False
                else:
                    changed[field]['qualified'] = False
                mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['mechanics'][-1]['returncode'] = 1
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['mechanics'].pop()
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['after'][recipe.FIXTURE]['bytes'] += 1
            mutations.append(changed)
            for changed in mutations:
                with self.assertRaises(AssertionError):
                    signoff.verify_source_mechanics(changed)


if __name__ == '__main__':
    unittest.main()
