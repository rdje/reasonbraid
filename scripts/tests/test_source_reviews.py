"""Real Git provenance and drift controls for .githooks/check_source_reviews.py."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / '.githooks'))
sys.path.insert(0, str(ROOT / 'scripts'))
import check_source_reviews as review
import check_guest_action_premises as guest
from project_env import local_directory


class SourceReviewControls(unittest.TestCase):
    def setUp(self):
        parent = local_directory(ROOT, 'target/source-review-controls')
        self.temporary = tempfile.TemporaryDirectory(dir=parent, prefix='git-')
        self.base = Path(self.temporary.name)
        environment = {key: value for key, value in os.environ.items() if not key.startswith('GIT_')}
        config = self.base / 'empty-gitconfig'
        config.write_text('')
        environment.update(GIT_CONFIG_GLOBAL=str(config), GIT_CONFIG_NOSYSTEM='1', GIT_TERMINAL_PROMPT='0')
        self.environment = patch.dict(os.environ, environment, clear=True)
        self.environment.start()
        self.addCleanup(self.environment.stop)
        self.root = self.base / 'owned fixture'
        self.root.mkdir()
        self.git('init', '-q')
        (self.root / 'scripts').mkdir()
        (self.root / 'scripts/main.py').write_bytes(b'import helper\n')
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 1\n')
        self.commit('source inputs')

    def tearDown(self):
        self.temporary.cleanup()

    def git(self, *args):
        return subprocess.check_output([
            'git', '-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false',
            '-c', 'user.name=Source review control', '-c', 'user.email=source-review@example.invalid',
            *args], cwd=self.root, stderr=subprocess.PIPE)

    def commit(self, message):
        self.git('add', '.')
        self.git('commit', '-q', '-m', message)

    def prepare(self, unit='CONTROL-REVIEW-0001', leaf='CONTROL.1', *, reason='Reviewed test source inputs.'):
        policy = self.root / review.RECORD
        policy.parent.mkdir(exist_ok=True)
        policy.write_text(f'version = 1\nguest_action = "{unit}"\n\n'
                          f'[reviews.{unit}]\nleaf = "{leaf}"\nreason = "{reason}"\n')
        task = self.root / 'docs/tasks/CONTROL.md'
        task.parent.mkdir(parents=True, exist_ok=True)
        with task.open('a') as stream:
            stream.write(f'\n## Change record — {leaf}\n\n'
                         f'- Change record: 2026-11-19 | {unit} | Source review\n')
        self.git('add', '.')

    def resolve(self):
        return review.reviewed_sources(self.root, 'guest_action',
                                       lambda name: guest.read_source(self.root, name))[0]

    def drift(self):
        baseline = self.resolve()
        expected = guest.python_inputs(baseline.inventory('scripts'), baseline.paths,
                                       baseline.read, ('scripts/main.py',))
        tracked = set(self.git('ls-files').decode().splitlines())
        inventory = {f'scripts/{path.name}' for path in (self.root / 'scripts').iterdir()}
        current = guest.python_inputs(inventory, tracked, lambda name: guest.read_source(self.root, name),
                                      ('scripts/main.py',))
        return guest.breaches(guest.manifest(expected), current)

    def test_new_indexed_review_and_committed_review_use_the_exact_source_bytes(self):
        self.prepare()
        self.assertFalse(self.drift())
        self.commit('review inputs')
        self.assertFalse(self.drift())
        view = self.resolve()
        self.assertEqual(view.read('scripts/helper.py'), b'VALUE = 1\n')

    def test_local_color_settings_do_not_change_machine_review_record_matching(self):
        self.git('config', 'color.ui', 'always')
        self.prepare()
        self.assertFalse(self.drift())

    def test_staged_and_unstaged_changes_cannot_inherit_the_committed_review(self):
        self.prepare(); self.commit('review inputs')
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 2\n')
        self.assertTrue(self.drift())
        self.git('add', '.')
        self.assertTrue(self.drift())

    def test_new_staged_review_is_not_permission_for_unstaged_source_changes(self):
        self.prepare()
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 2\n')
        self.assertTrue(self.drift())

    def test_new_review_requires_a_new_staged_owning_record(self):
        self.prepare(); self.commit('review inputs')
        self.prepare('CONTROL-REVIEW-0002', 'CONTROL.2')
        policy = self.root / review.RECORD
        policy.write_text(policy.read_text().replace('CONTROL.2', 'CONTROL.1'))
        self.git('add', review.RECORD)
        with self.assertRaisesRegex(ValueError, 'new staged owning change record'):
            self.resolve()
        policy.write_text(policy.read_text().replace('CONTROL.1', 'CONTROL.2'))
        self.git('add', review.RECORD)
        self.git('restore', '--staged', 'docs/tasks/CONTROL.md')
        with self.assertRaisesRegex(ValueError, 'new staged owning change record'):
            self.resolve()
        self.git('add', 'docs/tasks/CONTROL.md')
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 2\n')
        self.git('add', 'scripts/helper.py')
        self.assertFalse(self.drift())
        self.commit('review changed inputs')
        self.assertFalse(self.drift())

    def test_old_review_marker_cannot_be_reused_after_another_review(self):
        self.prepare(); self.commit('first review')
        self.prepare('CONTROL-REVIEW-0002', 'CONTROL.2'); self.commit('second review')
        self.prepare('CONTROL-REVIEW-0001', 'CONTROL.1')
        with self.assertRaisesRegex(ValueError, 'cannot be reused'):
            self.resolve()
        self.commit('bypassed marker reuse')
        with self.assertRaisesRegex(ValueError, 'one immutable source-review introduction'):
            self.resolve()

    def test_committed_review_meaning_cannot_be_edited_without_a_new_unit(self):
        self.prepare(); self.commit('review inputs')
        path = self.root / review.RECORD
        path.write_text(path.read_text().replace('Reviewed test source inputs.', 'A different review.'))
        self.git('add', '.')
        with self.assertRaisesRegex(ValueError, 'meaning is immutable'):
            self.resolve()

    def test_unstaged_policy_does_not_change_the_indexed_review(self):
        self.prepare()
        path = self.root / review.RECORD
        path.write_text(path.read_text() + '\n# unstaged\n')
        with self.assertRaisesRegex(ValueError, 'must match the index'):
            self.resolve()

    def test_added_removed_and_new_transitive_sources_cannot_inherit_review(self):
        self.prepare(); self.commit('review inputs')
        (self.root / 'scripts/added.py').write_bytes(b'VALUE = 3\n')
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 1\nimport added\n')
        with self.assertRaisesRegex(ValueError, 'untracked local source'):
            self.drift()
        self.git('add', '.')
        self.assertTrue(self.drift())
        self.prepare('CONTROL-REVIEW-0002', 'CONTROL.2')
        self.commit('review the new transitive source')
        self.assertFalse(self.drift())
        (self.root / 'scripts/added.py').unlink()
        self.assertTrue(self.drift())

    def test_shallow_history_refuses_even_when_the_current_policy_is_present(self):
        self.prepare(); self.commit('review inputs')
        (self.root / 'unrelated').write_text('later commit')
        self.commit('later inputs')
        clone = self.base / 'shallow'
        self.git('clone', '--quiet', '--depth=1', '--no-local', str(self.root), str(clone))
        with self.assertRaisesRegex(ValueError, 'shallow provenance'):
            review.reviewed_sources(clone, 'guest_action', lambda name: guest.read_source(clone, name))

    def test_missing_historical_source_blob_refuses_instead_of_using_current_source(self):
        self.prepare(); self.commit('review inputs')
        original = self.git('rev-parse', 'HEAD:scripts/helper.py').decode().strip()
        (self.root / 'scripts/helper.py').write_bytes(b'VALUE = 2\n')
        self.commit('unreviewed changed input')
        (self.root / '.git/objects' / original[:2] / original[2:]).unlink()
        with self.assertRaises(ValueError):
            self.resolve()

    def test_index_reader_rejects_symlinks_and_censuses_directory_entries(self):
        (self.root / 'scripts/alias.py').symlink_to('helper.py')
        (self.root / 'scripts/package').mkdir()
        (self.root / 'scripts/package/part.py').write_bytes(b'VALUE = 1\n')
        self.git('add', '.')
        view = review.GitSources(self.root)
        with self.assertRaisesRegex(ValueError, 'regular reviewed source'):
            view.read('scripts/alias.py')
        names = view.inventory('scripts', all_files=True, directory_names=True)
        self.assertIn('scripts/package/', names)
        self.assertIn('scripts/package', names)
        self.assertNotIn('scripts/package/part.py', names)
        with self.assertRaisesRegex(ValueError, 'unavailable'):
            view.read('scripts/absent.py')

    def test_large_owning_task_uses_its_separate_bound_without_widening_sources_or_cache(self):
        self.prepare()
        task = self.root / 'docs/tasks/CONTROL.md'
        task.write_bytes(task.read_bytes() + b'\n' + b'x' * 1024)
        (self.root / 'scripts/helper.py').write_bytes(b'x' * 1024)
        self.git('add', '.')
        with patch.object(review, 'MAX_SOURCE', 512), patch.object(review, 'MAX_TASK', 2048):
            view = self.resolve()
            self.assertEqual(view.read_task('docs/tasks/CONTROL.md'), task.read_bytes())
            # A cached documentation read cannot evade the source cap.
            for name in ('docs/tasks/CONTROL.md', 'scripts/helper.py'):
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'bounded regular'):
                    view.read(name)

    def test_task_reader_refuses_oversize_even_for_a_new_owning_record(self):
        self.prepare()
        task = self.root / 'docs/tasks/CONTROL.md'
        task.write_bytes(task.read_bytes() + b'x' * 512)
        self.git('add', '.')
        with patch.object(review, 'MAX_TASK', 512), self.assertRaisesRegex(ValueError, 'bounded regular'):
            self.resolve()

    def test_task_reader_refuses_other_names_and_linked_records(self):
        self.prepare()
        (self.root / 'docs/tasks/ALIAS.md').symlink_to('CONTROL.md')
        self.git('add', '.')
        view = review.GitSources(self.root)
        with self.assertRaisesRegex(ValueError, 'regular reviewed source'):
            view.read_task('docs/tasks/ALIAS.md')
        for name in ('scripts/helper.py', 'docs/tasks/nested/CONTROL.md',
                     'docs/tasks/../CONTROL.md', 'docs/tasks/CONTROL.md/extra', None):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'top-level owning task'):
                view.read_task(name)

    def test_policy_rejects_unknown_types_duplicate_fields_and_uncanonical_markers(self):
        self.prepare()
        raw = (self.root / review.RECORD).read_bytes()
        self.assertEqual(review.policy(raw)['guest_action'], 'CONTROL-REVIEW-0001')
        for bad in [raw.replace(b'version = 1', b'version = true'), raw+b'unknown = 1\n',
                    raw.replace(b'guest_action = ', b'guest_action='),
                    raw.replace(b'version = 1\n', b'version = 1\nversion = 1\n'),
                    raw.replace(b'CONTROL.1', b'../outside'), raw.replace(b'Reviewed test source inputs.', b''),
                    b'x'*(review.MAX_POLICY+1)]:
            with self.subTest(raw=bad[:100]), self.assertRaises(ValueError):
                review.policy(bad)


if __name__ == '__main__':
    unittest.main()
