"""Original observer reconstruction controls for recruitment_close_guard_recipe.py."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_close_guard_recipe as recipe


class CloseGuardRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.GitSources(ROOT, recipe.resolve(ROOT, recipe.AUTHORED)).read(recipe.FIXTURE)

    def test_original_observers_and_case_are_recovered_without_newer_controls(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(body.count(b'#[tokio::test]'), 2)
        self.assertEqual(body.count(b'async fn '), 4)
        self.assertIn(b'AND $1 = ANY(pg_blocking_pids(pid))', body)
        self.assertIn(b"query LIKE 'SELECT call_id%recruitment_calls%FOR SHARE'", body)
        self.assertNotIn(b'guard_wait_excluding', body)
        self.assertNotIn(b'.bind(vec![', body)
        self.assertIn(b'matches!(probe, Ok(Some(_)))', body)
        self.assertLess(body.index(b'let _ = release.send'), body.index(b'matches!(probe'))

    def test_moved_missing_or_duplicate_authored_boundaries_refuse(self):
        for source in (self.fixture.replace(b'struct HeldGuard {', b'struct OtherGuard {'),
                       self.fixture + b'\nstruct HeldGuard {\n',
                       self.fixture.replace(b'.bind(blockers)', b'.bind(other)'),
                       self.fixture.replace(b'async fn close_guard_wait<T>(', b'async fn other<T>(')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)
        with self.assertRaisesRegex(ValueError, 'ordered'):
            recipe.between('end\nstart\n', 'start\n', 'end\n')

    def test_profiles_registration_is_unique_and_does_not_replace_existing_source(self):
        before = b'unchanged();\n\nuse std::net::SocketAddr;\nfn existing() {}\n'
        body = recipe.profiles_source(before, b'fn authored_experiment() {}\n')
        self.assertEqual(body.count(b'mod tenant_transaction;'), 1)
        self.assertIn(b'unchanged();\n', body)
        self.assertTrue(body.endswith(b'fn existing() {}\n\nfn authored_experiment() {}\n'))
        for source in (body, before + b'use std::net::SocketAddr;\n', before.rstrip()):
            with self.subTest(source=source), self.assertRaises(ValueError):
                recipe.profiles_source(source, b'')

    def test_colliding_or_existing_outputs_refuse_before_source_reads(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='close-guard-refusal-') as temporary:
            directory = Path(temporary)
            with patch.object(recipe, 'resolve', side_effect=AssertionError('must refuse before history')):
                with self.assertRaisesRegex(ValueError, 'distinct'):
                    recipe.generate(ROOT, (directory / 'same.json').relative_to(ROOT))
                existing = directory / 'existing.patch'
                existing.write_bytes(b'keep authored local content')
                with self.assertRaisesRegex(ValueError, 'fresh'):
                    recipe.generate(ROOT, existing.relative_to(ROOT))
                self.assertEqual(existing.read_bytes(), b'keep authored local content')


if __name__ == '__main__':
    unittest.main()
