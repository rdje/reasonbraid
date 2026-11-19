"""Original duplicate replay and duplicate_replay_source_identity.py controls."""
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
import admin_duplicate_replay_recipe as recipe
import duplicate_replay_source_identity as consumer


class DuplicateReplayRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original, cls.current, cls.base, cls.repaired, cls.fixture = consumer.source_pair(ROOT, True)

    def test_four_original_cases_restore_only_three_request_borrows(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 723)
        self.assertEqual(consumer.pin(body), {'bytes': 27391,
            'sha256': 'abc65b60c4f81264f4a34a0c26a4e690090a392d4fd86e30a75535e94f3c6d19'})
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertIn(b'ADMIN_DUPLICATE_REPLAY_JSON', body)
        self.assertIn(b'allow_possible_duplicate', body)
        self.assertIn(b'original_reservation', body)
        self.assertNotIn(b'async fn hold_shared(', body)
        promoted = body.replace(b'base, &path, &b.role, body', b'base, path, &b.role, body')
        self.assertEqual(len(body) - len(promoted), 3)
        self.assertTrue(self.fixture.startswith(promoted))

    def test_changed_boundary_or_borrow_sites_refuse(self):
        marker = b'\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
        for source in (self.fixture.replace(marker, b'\nasync fn other() {\n'), self.fixture + marker,
                       self.fixture.replace(b'breaker(&client, &base, path, &b.role, body)', b'other request')):
            with self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_real_source_pair_preserves_reservation_body_and_all_eight_faults(self):
        body = recipe.experiment_source(self.fixture)
        registration = b'\n#[path = "support/admin_duplicate_replay_retirement.rs"]\nmod admin_duplicate_replay_retirement;\n'
        facts, refused = consumer.check_with_faults(self.original, self.current,
                                                   self.original[consumer.MAIN] + registration, body)
        self.assertEqual(facts['original_body']['bytes'], 8717)
        self.assertEqual(facts['original_four_cases']['bytes'], 27391)
        self.assertEqual(facts['promoted_four_cases']['bytes'], 27388)
        self.assertEqual(facts['borrow_operators_removed'], 3)
        self.assertEqual(set(refused), {'preceding_sibling', 'replay_body', 'following_sibling',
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
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='duplicate-identity-control-') as name:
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


if __name__ == '__main__':
    unittest.main()
