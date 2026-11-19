"""Recipe-only Python edits require code ownership and their affected controls."""
from contextlib import redirect_stderr, redirect_stdout
import io
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import check_script_controls as checker

RECIPE = 'docs/tasks/artifacts/peer-collab/admission_baseline_recipe.py'
CONTROL = 'test_admission_baseline_recipe.py'


class ScriptControlSelectionControls(unittest.TestCase):
    def test_actual_recipe_only_edit_selects_its_existing_control(self):
        modules = {CONTROL: (ROOT / checker.TESTS / CONTROL).read_text()}
        self.assertEqual(checker.asked(modules, [RECIPE], checker.script_names()), [CONTROL])

    def test_tracked_recipe_names_allow_import_subjects(self):
        names = checker.script_names()
        self.assertTrue('admission_baseline_recipe.py' in names, 'tracked recipe missing from subject discovery')
        modules = {'test_import.py': 'import admission_baseline_recipe as recipe\n'}
        self.assertEqual(checker.asked(modules, [RECIPE], names), ['test_import.py'])
        self.assertEqual(checker.asked(modules, [RECIPE], set()), [])

    def test_complete_python_names_and_existing_script_scope(self):
        modules = {'test_python.py': '"""Subject: historical.recipe.py."""\n',
                   'test_shell.py': '"""Subject: helper.sh."""\n',
                   'test_native.py': '"""Subject: probe.c."""\n'}
        for path in ('docs/history/historical.recipe.py', 'tools/historical.recipe.py'):
            with self.subTest(path=path):
                self.assertEqual(checker.asked(modules, [path], set()), ['test_python.py'])
        for path in ('docs/history/recipe.py', 'docs/history/historical.recipe.py.md',
                     'docs/history/historical.recipe.md', 'crates/x/helper.sh', 'docs/probe.c'):
            with self.subTest(path=path):
                self.assertEqual(checker.asked(modules, [path], set()), [])
        self.assertEqual(checker.asked(modules, ['scripts/helper.sh'], set()), ['test_shell.py'])
        self.assertEqual(checker.asked(modules, ['.githooks/probe.c'], set()), ['test_native.py'])
        self.assertEqual(checker.asked(modules, ['scripts/tests/test_python.py'], set()), ['test_python.py'])

    def test_actual_indexed_code_policy_classifies_python_recipes(self):
        result = subprocess.run(['bash', 'scripts/check_task_acceptance.sh', '--code-paths'],
                                cwd=ROOT, capture_output=True, text=True, check=True)
        for path, expected in [(RECIPE, 0), ('tools/example.py', 0),
                               ('docs/book/src/authority.md', 1), ('docs/source.py.md', 1)]:
            with self.subTest(path=path):
                match = subprocess.run(['grep', '-Eq', result.stdout.strip()], input=path + '\n',
                                       capture_output=True, text=True)
                self.assertEqual(match.returncode, expected, match.stderr)

    def test_recipe_only_gate_runs_selected_control_and_propagates_failure(self):
        modules = {CONTROL: (ROOT / checker.TESTS / CONTROL).read_text()}
        names = checker.script_names()
        for ok in (True, False):
            with self.subTest(ok=ok), patch.object(checker, 'git', return_value=RECIPE + '\n'), \
                    patch.object(checker, 'index_modules', return_value=modules), \
                    patch.object(checker, 'script_names', return_value=names), \
                    patch.object(checker, 'run_module', return_value=(ok, 'controlled verdict')) as run, \
                    redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
                self.assertEqual(checker.check(), 0 if ok else 1)
                run.assert_called_once_with(CONTROL, fresh=False, staged=True)


if __name__ == '__main__':
    unittest.main()
