"""Public Knowledge Map metadata controls using this project's alternate indexes."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
GENERATOR = ROOT / 'knowledge-map/scripts/gen_knowledge_map.sh'


class KnowledgeMapAnswers(unittest.TestCase):
    def setUp(self):
        self.environment = {key: value for key, value in os.environ.items()
                            if not key.startswith('GIT_')}
        self.environment.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_SYSTEM='/dev/null',
                                GIT_CONFIG_GLOBAL='/dev/null')
        index = self.git('rev-parse', '--git-path', 'index').stdout.decode().strip()
        self.main_index = ROOT / index
        self.original_index = hashlib.sha256(self.main_index.read_bytes()).hexdigest()
        parent = ROOT / 'target/doctrine_scratch'
        parent.mkdir(parents=True, exist_ok=True)
        self.fixture = Path(tempfile.mkdtemp(prefix='map-answers-', dir=parent))
        self.assertEqual(self.fixture.stat().st_dev, ROOT.stat().st_dev)
        (self.fixture / 'owner.json').write_text(json.dumps({
            'purpose': 'public Knowledge Map metadata control',
            'test': self.id(), 'fixture': str(self.fixture.relative_to(ROOT)),
        }, indent=2) + '\n')
        self.environment['GIT_INDEX_FILE'] = str(self.fixture / 'index')
        self.git('read-tree', '--empty')
        self.verified = False

    def tearDown(self):
        self.assertEqual(hashlib.sha256(self.main_index.read_bytes()).hexdigest(),
                         self.original_index, 'the real index changed; do not restore over user work')
        if self.verified:
            shutil.rmtree(self.fixture)

    def git(self, *arguments, data=None):
        return subprocess.run(['git', *arguments], cwd=ROOT, env=self.environment,
                              input=data, capture_output=True, check=True)

    def stage(self, path, text):
        blob = self.git('hash-object', '-w', '--stdin', '--no-filters',
                        data=text.encode()).stdout.decode().strip()
        self.git('update-index', '--add', '--cacheinfo', '100644,' + blob + ',' + path)

    def render(self, options=()):
        result = subprocess.run(['bash', *options, str(GENERATOR)], cwd=ROOT,
                                env=self.environment, capture_output=True)
        (self.fixture / 'stdout.md').write_bytes(result.stdout)
        (self.fixture / 'stderr.log').write_bytes(result.stderr)
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors='replace'))
        return result.stdout.decode()

    def test_inline_decision_and_knowledge_questions_are_rendered(self):
        self.stage('docs/decisions/control-inline.md', 'answers: Why is this decision indexed?\n\n# Decision\n')
        self.stage('docs/knowledge/control-inline.md', 'answers: Why is this lesson indexed?\n\n# Lesson\n')
        rendered = self.render()
        self.assertIn('Why is this decision indexed?', rendered)
        self.assertIn('Why is this lesson indexed?', rendered)
        self.verified = True

    def test_frontmatter_lists_and_continuations_stop_at_the_next_field(self):
        self.stage('docs/decisions/control-list.md', '---\nanswers:\n  - First long\n    question?\n  - Second question?\nowner: PRIVATE_BODY_MARKER\n---\n# Body\n- PRIVATE_BODY_MARKER\n')
        rendered = self.render()
        self.assertIn('First long question?', rendered)
        self.assertIn('Second question?', rendered)
        self.assertNotIn('PRIVATE_BODY_MARKER', rendered)
        self.verified = True

    def test_staged_content_wins_over_the_real_working_record(self):
        path = 'docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md'
        self.assertTrue((ROOT / path).is_file())
        self.stage(path, 'answers: STAGED_INDEX_QUESTION?\n\n# Controlled staged content\n')
        rendered = self.render()
        self.assertIn('STAGED_INDEX_QUESTION?', rendered)
        self.assertNotIn('Why does standalone make book render without going through Cargo?', rendered)
        self.verified = True

    def test_missing_empty_and_prose_answers_remain_filename_links(self):
        for name, text in [('missing', '# No metadata\n'), ('empty', 'answers:\n---\n# Empty\n'),
                           ('prose', '# Record\n\nanswers:\n\n- PRIVATE_PROSE_MARKER\n')]:
            self.stage('docs/decisions/control-' + name + '.md', text)
        rendered = self.render()
        for name in ('missing', 'empty', 'prose'):
            self.assertIn('docs/decisions/control-' + name + '.md', rendered)
        self.assertNotIn('PRIVATE_PROSE_MARKER', rendered)
        self.verified = True

    def test_unindexed_working_files_templates_and_nested_sources_are_omitted(self):
        real = 'docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md'
        self.assertTrue((ROOT / real).is_file())
        for path in ('docs/decisions/TEMPLATE.md', 'docs/decisions/INDEX.md',
                     'docs/decisions/artifacts/control-nested.md'):
            self.stage(path, 'answers: EXCLUDED_CONTROL_QUESTION?\n')
        rendered = self.render()
        self.assertNotIn(real, rendered)
        self.assertNotIn('EXCLUDED_CONTROL_QUESTION?', rendered)
        self.verified = True

    def test_large_source_is_consumed_and_question_text_is_never_executed(self):
        question = r'Why preserve $(printf MAP_LITERAL) and \n as text?'
        self.stage('docs/decisions/control-large.md', 'answers: ' + question + '\n\n# Body\n' + 'ignored body\n' * 100000)
        rendered = self.render(('-O', 'xpg_echo'))
        self.assertIn(question, rendered)
        self.verified = True

    def test_knowledge_lists_use_the_same_metadata_contract(self):
        self.stage('docs/knowledge/control-list.md', 'answers:\n  - Knowledge list question?\n\n# Body\n')
        self.assertIn('Knowledge list question?', self.render())
        self.verified = True


    def test_curated_subsystems_use_staged_text_and_strip_comments(self):
        self.stage('knowledge-map/subsystems.md', '<!--\nPRIVATE_CURATED_COMMENT\n-->\nINDEX_CURATED_MARKER\n')
        working = next(line for line in (ROOT / 'knowledge-map/subsystems.md').read_text().splitlines()
                       if len(line) > 100 and not line.startswith(('<!--', '-->')))
        rendered = self.render()
        self.assertIn('INDEX_CURATED_MARKER', rendered)
        self.assertNotIn('PRIVATE_CURATED_COMMENT', rendered)
        self.assertNotIn(working, rendered)
        self.verified = True

    def test_curated_staged_source_needs_no_physical_worktree_file(self):
        self.stage('knowledge-map/subsystems.md', 'INDEX_ONLY_CURATED_MARKER\n')
        directory = self.fixture / 'worktree'
        directory.mkdir()
        git_directory = self.git('rev-parse', '--absolute-git-dir').stdout.decode().strip()
        self.environment['GIT_DIR'] = git_directory
        self.environment['GIT_WORK_TREE'] = str(directory)
        self.assertFalse((directory / 'knowledge-map/subsystems.md').exists())
        self.assertIn('INDEX_ONLY_CURATED_MARKER', self.render())
        self.verified = True

    def test_unindexed_curated_working_source_is_omitted(self):
        working = next(line for line in (ROOT / 'knowledge-map/subsystems.md').read_text().splitlines()
                       if len(line) > 100 and not line.startswith(('<!--', '-->')))
        self.assertNotIn(working, self.render())
        self.verified = True


if __name__ == '__main__':
    unittest.main()
