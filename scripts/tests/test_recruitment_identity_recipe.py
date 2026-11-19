"""Source and refusal controls for recruitment_identity_recipe.py."""
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_identity_recipe as recipe

CHECKED = b'''fn example() {
            let thread_wire = thread.to_string();
    query.bind(&thread_wire);
    refusal { target: Some(&thread_wire) };
    call { thread_id: &thread_wire };
    reply { "thread_id": thread_wire };
    untouched();
}
'''
NEGATIVE = b'''fn example() {
    query.bind(thread.to_string());
    refusal { target: Some(&req.thread_id) };
    call { thread_id: &req.thread_id };
    reply { "thread_id": req.thread_id };
    untouched();
}
'''


class RecruitmentIdentityRecipeControls(unittest.TestCase):
    def test_only_checked_spelling_reuse_changes(self):
        self.assertEqual(recipe.negative_source(CHECKED), NEGATIVE)
        body = recipe.source_patch(CHECKED, NEGATIVE)
        self.assertTrue(body.startswith(('--- a/' + recipe.SOURCE + '\n+++ b/').encode()))
        self.assertIn(b'     untouched();\n', body)
        self.assertNotIn(b'index ', body)

    def test_missing_or_ambiguous_spelling_sites_refuse(self):
        for source in (CHECKED.replace(b'.bind(&thread_wire)', b'.bind(&other)'),
                       CHECKED + b'query.bind(&thread_wire);\n', NEGATIVE):
            with self.subTest(source=source), self.assertRaisesRegex(ValueError, 'one exact'):
                recipe.negative_source(source)

    def test_generation_consumes_sources_and_verifies_native_mechanics(self):
        view = SimpleNamespace(read=lambda name: CHECKED if name == recipe.SOURCE else None)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='identity-recipe-controls-') as temporary:
            directory = Path(temporary)
            destination = (directory / 'identity.patch').relative_to(ROOT)
            with patch.object(recipe, 'resolve', return_value='authored-revision'), \
                    patch.object(recipe, 'GitSources', return_value=view):
                result = recipe.generate(ROOT, destination)
                self.assertTrue(result['qualified'])
                self.assertEqual([row['returncode'] for row in result['mechanics']], [0] * 6)
                self.assertEqual(result['negative_source'], recipe.identity(NEGATIVE))
                work = ROOT / result['work']
                self.assertEqual((work / 'mechanics' / recipe.SOURCE).read_bytes(), NEGATIVE)
                self.assertFalse(any(path.name == '.git' for path in directory.rglob('*')))
                self.assertEqual(json.loads((directory / 'identity.json').read_text()), result)
                with self.assertRaisesRegex(ValueError, 'fresh'):
                    recipe.generate(ROOT, destination)
                self.assertEqual((ROOT / destination).read_bytes(), recipe.source_patch(CHECKED, NEGATIVE))
                with self.assertRaisesRegex(ValueError, 'repository-local'):
                    recipe.generate(ROOT, Path('../outside.patch'))
                with self.assertRaisesRegex(ValueError, 'distinct'):
                    recipe.generate(ROOT, (directory / 'collision.json').relative_to(ROOT))
                self.assertFalse((directory / 'collision.json').exists())


if __name__ == '__main__':
    unittest.main()
