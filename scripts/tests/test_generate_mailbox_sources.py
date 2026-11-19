"""Real Git build/refusal controls for .githooks/generate_mailbox_sources.py."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / '.githooks'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import generate_mailbox_sources as build
import test_source_reviews as fixtures


class MailboxBuildControls(unittest.TestCase):
    def setUp(self):
        self.fixture = fixtures.SourceReviewControls(methodName='runTest')
        self.fixture.setUp()
        self.addCleanup(self.fixture.tearDown)
        self.addCleanup(self.fixture.doCleanups)
        self.root = self.fixture.root
        self.output = self.root / 'target/build/out'
        self.policy = self.root / '.doctrine/source_reviews.toml'
        self.policy.parent.mkdir()
        for name in build.mailbox.REVIEW_INSTRUMENTS:
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((ROOT / name).read_bytes())
        (self.root / build.mailbox.ENTRYPOINT).write_bytes(b'import helper\n')
        (self.root / build.mailbox.CONSUMER_ENTRYPOINT).write_bytes(b'VALUE = 2\n')
        (self.root / '.gitignore').write_text('/target\n')
        self.prepare('CONTROL-REVIEW-0001', 'CONTROL.1')

    def prepare(self, unit, leaf):
        self.policy.write_text(f'version = 1\nmailbox_worker = "{unit}"\n'
                               f'mailbox_source_worker = "{unit}"\n\n'
                               f'[reviews.{unit}]\nleaf = "{leaf}"\nreason = "Reviewed build inputs."\n')
        task = self.root / 'docs/tasks/CONTROL.md'
        task.parent.mkdir(parents=True, exist_ok=True)
        with task.open('a') as stream:
            stream.write(f'\n## Change record — {leaf}\n\n'
                         f'- Change record: 2026-11-19 | {unit} | Build source review\n')
        self.fixture.git('add', '.')

    def test_cold_generation_preserves_both_distinct_contracts_and_dependencies(self):
        self.assertFalse(self.output.exists())
        dependencies = build.generate(self.root, self.output)
        for _profile, name, collect in build.PROFILES:
            self.assertEqual(json.loads((self.output / name).read_bytes()), collect(self.root))
        self.assertNotEqual((self.output / build.PROFILES[0][1]).read_bytes(),
                            (self.output / build.PROFILES[1][1]).read_bytes())
        self.assertTrue(set(build.mailbox.REVIEW_INSTRUMENTS) <= dependencies)
        self.assertIn(str(self.root / '.git'), dependencies)
        self.assertIn('scripts', dependencies)
        self.fixture.commit('review build sources')
        build.generate(self.root, self.output)

    def test_staged_unstaged_and_namespace_drift_do_not_replace_prior_outputs(self):
        self.fixture.commit('review build sources')
        build.generate(self.root, self.output)
        before = {p.name: p.read_bytes() for p in self.output.iterdir()}
        helper = self.root / 'scripts/helper.py'
        original = helper.read_bytes()
        for staged in (False, True):
            helper.write_bytes(b'VALUE = 2\n')
            if staged:
                self.fixture.git('add', 'scripts/helper.py')
            with self.subTest(staged=staged), self.assertRaises(ValueError):
                build.generate(self.root, self.output)
            self.assertEqual(before, {p.name: p.read_bytes() for p in self.output.iterdir()})
            helper.write_bytes(original)
            self.fixture.git('add', 'scripts/helper.py')
        (self.root / 'scripts/unreviewed.so').write_bytes(b'candidate')
        with self.assertRaises(ValueError):
            build.generate(self.root, self.output)
        self.fixture.git('add', 'scripts/unreviewed.so')
        with self.assertRaises(ValueError):
            build.generate(self.root, self.output)
        self.prepare('CONTROL-REVIEW-0002', 'CONTROL.2')
        build.generate(self.root, self.output)

    def test_generator_and_selector_edits_need_their_own_review(self):
        self.fixture.commit('review build sources')
        for name in build.mailbox.REVIEW_INSTRUMENTS:
            target = self.root / name
            original = target.read_bytes()
            target.write_bytes(original + b'\n# unreviewed\n')
            with self.subTest(source=name), self.assertRaises(ValueError):
                build.generate(self.root, self.output)
            target.write_bytes(original)

    def test_missing_provenance_and_unstaged_policy_refuse_cold(self):
        self.fixture.commit('review build sources')
        with patch.object(build.mailbox.shared.reviews, 'reviewed_sources',
                          side_effect=ValueError('historical source unavailable')):
            with self.assertRaises(ValueError):
                build.generate(self.root, self.output)
        self.assertFalse(self.output.exists())
        self.prepare('CONTROL-REVIEW-0002', 'CONTROL.2')
        self.policy.write_text(self.policy.read_text() + '# unstaged\n')
        with self.assertRaisesRegex(ValueError, 'must match the index'):
            build.generate(self.root, self.output)

    def test_output_paths_refuse_links_escape_and_nested_repository(self):
        for destination in (self.root / 'scripts/out', self.root / 'target/../scripts/out'):
            with self.subTest(path=destination), self.assertRaises(ValueError):
                build.output_directory(self.root, destination)
        target = self.root / 'target'
        target.mkdir()
        (target / 'link').symlink_to(self.root / 'scripts', target_is_directory=True)
        with self.assertRaises(ValueError):
            build.output_directory(self.root, target / 'link/out')
        (target / 'nested').mkdir()
        (target / 'nested/.git').write_text('nested boundary')
        with self.assertRaises(ValueError):
            build.output_directory(self.root, target / 'nested/out')


if __name__ == '__main__':
    unittest.main()
