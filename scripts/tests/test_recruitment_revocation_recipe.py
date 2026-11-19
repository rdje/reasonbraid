"""Original input/reconstruction controls for recruitment_revocation_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_revocation_recipe as recipe
import recruitment_revocation_inputs as inputs


class RevocationRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.GitSources(ROOT, recipe.resolve(ROOT, recipe.AUTHORED)).read(recipe.FIXTURE)

    def test_original_wait_completion_and_five_controls_survive(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(body.count(b'#[tokio::test]'), 5)
        self.assertIn(inputs.INSERT_WAIT.encode(), body)
        self.assertIn(inputs.ORDER_AND_FINISH.encode(), body)
        self.assertIn(inputs.WRITER_ASSERT.encode(), body)
        self.assertNotIn(b'consume_http', body)
        self.assertNotIn(b'close_guard_wait', body)
        self.assertIn(b'assert_eq!(local_roles, 0', body)
        self.assertLess(body.index(b'holder.commit()'), body.index(b'assert!(writer_waited'))
        self.assertLess(body.index(b'writer task consumed'), body.index(b'assert!(writer_waited'))

    def test_ambiguous_or_changed_shared_seams_refuse(self):
        for source in (self.fixture.replace(b'async fn consume_http(', b'async fn other('),
                       self.fixture + b'\nasync fn consume_http(\n',
                       self.fixture.replace(b'let waited = writer_wait', b'let waited = other'),
                       self.fixture.replace(b'let observed = close_guard_wait', b'let observed = other')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_profiles_append_preserves_original_and_refuses_repeat_or_incomplete_source(self):
        original = b'fn original() {}\n'
        experiment = b'enum RecruitmentRevokeOrder { Live }\n'
        expanded = recipe.profiles_source(original, experiment)
        self.assertEqual(expanded, original + b'\n' + experiment)
        for before in (expanded, original.rstrip()):
            with self.assertRaises(ValueError):
                recipe.profiles_source(before, experiment)


if __name__ == '__main__':
    unittest.main()
