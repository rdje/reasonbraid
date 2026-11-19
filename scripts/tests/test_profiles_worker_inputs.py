"""Source-driven bank controls for pg_preparation_profiles_inputs.py."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / '.githooks'))
spec = importlib.util.spec_from_file_location('profiles_inputs', ROOT /
    'docs/tasks/artifacts/peer-collab/pg_preparation_profiles_inputs.py')
recipe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recipe)
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import test_source_reviews as fixtures


class ProfilesWorkerInputControls(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='profiles-bank-')
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)

    def test_generated_historical_blobs_are_never_read(self):
        bodies = {name: b'authored\n' for name in recipe.FIXED}
        bodies['crates/example/src/lib.rs'] = b'fn authored() {}\n'
        bodies['migrations/0001.sql'] = b'SELECT 1;\n'
        paths = set(bodies) | {'crates/example/schema/old.json'}
        view = SimpleNamespace(paths=paths, read=bodies.__getitem__)
        groups = [('target/schema/6', '*.json', 1, 'crates/example/schema')]
        parent = self.root / 'target/schema/6'
        parent.mkdir(parents=True)
        (parent / 'old.json').write_text('{"type":"object"}\n')
        with patch.object(recipe, 'SCHEMAS', groups):
            bank = recipe.bank(self.root, 'authored-revision', view)
        self.assertEqual(set(bank['inputs']), set(bodies) | {'crates/example/schema/old.json'})
        self.assertEqual(bank['inputs']['crates/example/schema/old.json'],
                         recipe.fingerprint((parent / 'old.json').read_bytes()))
        self.assertEqual(list(bank['inputs']), sorted(bank['inputs']))

    def test_missing_extra_invalid_and_linked_schema_outputs_refuse(self):
        bodies = {name: b'authored\n' for name in recipe.FIXED}
        view = SimpleNamespace(paths=set(bodies), read=bodies.__getitem__)
        parent = self.root / 'target/schema'
        groups = [('target/schema', '*.json', 1, None)]
        with patch.object(recipe, 'SCHEMAS', groups):
            with self.assertRaises(ValueError):
                recipe.bank(self.root, 'revision', view)
            parent.mkdir(parents=True)
            with self.assertRaises(ValueError):
                recipe.bank(self.root, 'revision', view)
            item = parent / 'one.json'
            item.write_text('{}\n')
            recipe.bank(self.root, 'revision', view)
            (parent / 'extra.json').write_text('{}\n')
            with self.assertRaises(ValueError):
                recipe.bank(self.root, 'revision', view)
            (parent / 'extra.json').unlink()
            item.write_text('not JSON')
            with self.assertRaises(ValueError):
                recipe.bank(self.root, 'revision', view)
            item.unlink()
            item.symlink_to(self.root / 'authored.json')
            with self.assertRaises(ValueError):
                recipe.bank(self.root, 'revision', view)

    def test_source_revision_requires_one_authored_work_unit(self):
        for output in (b'', b'a\nb\n'):
            with patch.object(recipe, 'git', return_value=output), self.assertRaises(ValueError):
                recipe.source_revision(self.root)
        with patch.object(recipe, 'git', return_value=b'commit\n'):
            self.assertEqual(recipe.source_revision(self.root), 'commit')

    def test_real_git_recipe_review_refuses_changed_build_sources(self):
        fixture = fixtures.SourceReviewControls(methodName='runTest')
        fixture.setUp()
        self.addCleanup(fixture.tearDown)
        self.addCleanup(fixture.doCleanups)
        root = fixture.root
        names = set(recipe.FIXED) | {recipe.SELF, 'Makefile', '.doctrine/source_reviews.toml',
                                   '.githooks/check_source_reviews.py', 'crates/example/src/lib.rs'}
        for name in names:
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b'authored\n')
        task = root / 'docs/tasks/GENERATED-ARTIFACTS.md'
        task.parent.mkdir(parents=True, exist_ok=True)
        task.write_text(f'- Change record: date | {recipe.UNIT} | Recipe review\n')
        fixture.git('add', '.')
        recipe.check_recipe_sources(root)
        fixture.commit('review recipe sources')
        recipe.check_recipe_sources(root)
        path = root / 'crates/example/src/lib.rs'
        path.write_bytes(b'changed\n')
        with self.assertRaisesRegex(ValueError, 'build source moved'):
            recipe.check_recipe_sources(root)
        fixture.git('add', str(path.relative_to(root)))
        with self.assertRaisesRegex(ValueError, 'build source moved'):
            recipe.check_recipe_sources(root)
        path.write_bytes(b'authored\n')
        with self.assertRaisesRegex(ValueError, 'build source moved'):
            recipe.check_recipe_sources(root)
        fixture.git('add', str(path.relative_to(root)))
        added = root / 'crates/example/src/new.rs'
        added.write_bytes(b'new source\n')
        fixture.git('add', str(added.relative_to(root)))
        with self.assertRaisesRegex(ValueError, 'population moved'):
            recipe.check_recipe_sources(root)

    def test_output_refuses_escape_links_and_nested_git_before_writing(self):
        for path in ('elsewhere/bank.json', 'target/../elsewhere/bank.json', '/target/bank.json'):
            with self.subTest(path=path), self.assertRaises(ValueError):
                recipe.output_path(self.root, Path(path))
        target = self.root / 'target'
        target.mkdir()
        (target / 'nested').mkdir()
        (target / 'nested/.git').write_text('boundary')
        with self.assertRaises(ValueError):
            recipe.output_path(self.root, Path('target/nested/new/bank.json'))
        self.assertFalse((target / 'nested/new').exists())
        (target / 'link').symlink_to(target / 'nested', target_is_directory=True)
        with self.assertRaises(ValueError):
            recipe.output_path(self.root, Path('target/link/bank.json'))


if __name__ == '__main__':
    unittest.main()
