"""Original plain-replay source and plain_replay_source_identity.py controls."""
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
import admin_plain_replay_recipe as recipe
import plain_replay_source_identity as consumer


class PlainReplayRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original, cls.current, cls.base, cls.repaired, cls.fixture = consumer.source_pair(ROOT, True)

    def test_original_four_cases_are_an_exact_prefix_with_observations(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 643)
        self.assertEqual(len(body), 24287)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        self.assertTrue(self.fixture.startswith(body))
        self.assertIn(b'ADMIN_PLAIN_REPLAY_JSON', body)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertNotIn(b'ADMIN_PLAIN_REPLAY_SHARED', body)

    def test_missing_or_ambiguous_later_boundary_refuses(self):
        marker = b'\n// Shared holders discriminate accidental over-serialization: plain replay changes\n'
        for source in (self.fixture.replace(marker, b'\n// Other controls\n'), self.fixture + marker):
            with self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_real_historical_source_pair_preserves_body_and_refuses_all_eight_faults(self):
        body = recipe.experiment_source(self.fixture)
        registration = b'\n#[path = "support/admin_plain_replay_retirement.rs"]\nmod admin_plain_replay_retirement;\n'
        facts, refused = consumer.check_with_faults(self.original, self.current,
                                                   self.original[consumer.MAIN] + registration, body)
        self.assertEqual(facts['original_body']['bytes'], 4946)
        self.assertEqual(facts['original_four_cases']['bytes'], 24287)
        self.assertEqual(set(refused), {'preceding_sibling', 'replay_body', 'following_sibling',
            'HTTP_source', 'authority_exports', 'sibling_reexport', 'ordinary_test_source', 'original_four_cases'})

    def test_named_pair_dispatch_is_explicit_and_bad_arguments_refuse(self):
        for arguments in (['unknown'], ['--from-git'], ['--from-git', 'target/a', 'extra']):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(consumer.main(arguments), 2)
        with patch.object(consumer, 'prepare_report', return_value={'facts': {}}) as prepare, \
                patch('sys.stdout', new=io.StringIO()):
            self.assertEqual(consumer.main(['--from-git', 'target/FRESH/source.json']), 0)
            prepare.assert_called_once_with(ROOT, Path('target/FRESH/source.json'), from_git=True)

    def test_failed_source_check_retains_input_pins_without_qualifying_or_overwriting(self):
        changed = dict(self.current)
        changed[consumer.NODE] = b'X' + changed[consumer.NODE][1:]
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='plain-identity-control-') as name:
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
            self.assertEqual(report['error'], 'preceding siblings changed')
            with self.assertRaisesRegex(ValueError, 'fresh'):
                consumer.prepare_report(ROOT, destination.relative_to(ROOT), from_git=True)
            self.assertEqual(destination.read_bytes(), raw)


if __name__ == '__main__':
    unittest.main()
