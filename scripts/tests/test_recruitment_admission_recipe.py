"""Multi-file recovery controls for recruitment_admission_recipe.py and historical_patch_support.py."""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_admission_recipe as recipe


class AdmissionSourceRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.GitSources(ROOT, recipe.resolve(ROOT, recipe.AUTHORED)).read(recipe.FIXTURE)

    def test_original_experiment_preserves_desired_assertions_without_later_qualifiers(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 288)
        self.assertEqual(body.count(b'#[tokio::test]'), 5)
        self.assertIn(b'open-source-baseline', body)
        self.assertIn(b'writer_finished_while_held', body)
        self.assertTrue(b'assert!(writer_wait.query.contains("tenant_authority_guards"))' in body)
        self.assertNotIn(b'let selected:', body)
        self.assertNotIn(b'provisional admission is not visible', body)

    def test_missing_or_ambiguous_authored_sites_and_repeated_registration_refuse(self):
        for fixture in (self.fixture.replace(b'let selected:', b'let other:'),
                        self.fixture + b'\n// open-source-coordination\n'):
            with self.subTest(source_bytes=len(fixture)), self.assertRaises(ValueError):
                recipe.experiment_source(fixture)
        profiles = b'use std::net::SocketAddr;\n'
        before, after = recipe.source_images(profiles, self.fixture)
        self.assertEqual(before, {recipe.PROFILES: profiles})
        self.assertEqual(set(after), {recipe.PROFILES, recipe.TARGET})
        with self.assertRaises(ValueError):
            recipe.source_images(after[recipe.PROFILES], self.fixture)

    def test_native_multi_file_roundtrip_checks_add_remove_modify_and_unchanged_extents(self):
        before = {'src/main.rs': b'fn main() { old(); }\n', 'src/retired.rs': b'old\n',
                  'src/unchanged.rs': b'keep\n'}
        after = {'src/main.rs': b'fn main() { new(); }\n', 'src/new.rs': b'new\n',
                 'src/unchanged.rs': b'keep\n'}
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='tree-patch-controls-') as temporary:
            work = Path(temporary)
            raw, published = recipe.support.tree_patch_from_sources(work, before, after)
            self.assertEqual(raw, published)
            self.assertEqual(raw.count(b'diff --git '), 3)
            self.assertIn(b'new file mode', raw)
            self.assertIn(b'deleted file mode', raw)
            patch_file = work / 'change.patch'
            patch_file.write_bytes(published)
            results = recipe.support.tree_apply_roundtrip(work, before, after, patch_file)
            self.assertEqual([row['returncode'] for row in results], [0] * 6)
            actual = {path.relative_to(work / 'mechanics').as_posix(): path.read_bytes()
                      for path in (work / 'mechanics').rglob('*') if path.is_file()}
            self.assertEqual(actual, after)
            self.assertFalse(any(path.name == '.git' for path in work.rglob('*')))

    def test_unsafe_paths_unchanged_trees_and_wrong_source_identity_refuse(self):
        for before, after in [({'../outside.rs': b'old'}, {'safe.rs': b'new'}),
                              ({'safe.rs': b'keep'}, {'safe.rs': b'keep'})]:
            with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='tree-refusal-controls-') as temporary:
                with self.assertRaises(ValueError):
                    recipe.support.tree_patch_from_sources(Path(temporary), before, after)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='tree-identity-controls-') as temporary:
            work = Path(temporary)
            before, after = {'source.rs': b'old\n'}, {'source.rs': b'new\n'}
            _, raw = recipe.support.tree_patch_from_sources(work, before, after)
            patch_file = work / 'change.patch'
            patch_file.write_bytes(raw)
            with self.assertRaisesRegex(ValueError, 'identity'):
                recipe.support.tree_apply_roundtrip(work, before, {**after, 'extra.rs': b'unwritten'}, patch_file)


if __name__ == '__main__':
    unittest.main()
