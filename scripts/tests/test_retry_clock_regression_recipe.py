"""Source controls for retry_clock_regression_recipe.py; no Rust test run."""
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
from types import ModuleType
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import retry_clock_regression_recipe as recipe


class RetryClockRecipeControls(unittest.TestCase):
    def test_actual_source_program_conservation_and_six_complete_git_states(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='retry-clock-control-') as name:
            output = Path(name) / 'retry.patch'
            receipt = recipe.generate(ROOT, output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(recipe.pin(output.read_bytes()), recipe.PUBLISHED)
            self.assertEqual(receipt['program'], recipe.PROGRAM)
            self.assertEqual([row['returncode'] for row in receipt['formatting']], [0, 0])
            self.assertEqual([row['returncode'] for row in receipt['mechanics']], [0] * 6)
            self.assertTrue(receipt['formatted_programs_exact'])
            self.assertEqual(len(receipt['producer_inputs']), 6)
            self.assertEqual(receipt['source_pair']['before']['unit'], recipe.BASE)
            self.assertEqual(receipt['source_pair']['authored']['unit'], recipe.AUTHORED)
            work = ROOT / receipt['work']
            before = (work / 'before' / recipe.WORKER).read_bytes()
            after = (work / 'after' / recipe.WORKER).read_bytes()
            source = recipe.GitSources(ROOT, receipt['source_pair']['authored']['revision']).read(recipe.WORKER)
            _, program = recipe.experiment(source)
            self.assertEqual(len(program.splitlines()), 146)
            self.assertEqual(after.replace(program, b'', 1), before)
            self.assertEqual(program.count(b'#[tokio::test]'), 2)
            self.assertNotIn(b'#[ignore', program)
            self.assertEqual((work / 'mechanics' / recipe.WORKER).read_bytes(), after)
            self.assertEqual((work / 'original.rs').read_bytes(), (work / 'promoted.rs').read_bytes())
            saved = output.read_bytes(), output.with_suffix('.json').read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh retry'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            self.assertEqual(saved, (output.read_bytes(), output.with_suffix('.json').read_bytes()))

    def test_missing_duplicate_changed_or_differently_formatted_program_refuses(self):
        source = recipe.GitSources(ROOT, recipe.resolve(ROOT, recipe.AUTHORED)).read(recipe.WORKER)
        variants = [source.replace(recipe.START.encode(), b'async fn changed_helper(', 1),
            source + recipe.STOP.encode(), source.replace(b'Some(4)', b'Some(5)', 1),
            source.replace(b'    let before = node\n', b'    let before = node /* changed layout */\n', 1)]
        for body in variants:
            with self.subTest(body=recipe.pin(body)), self.assertRaises(ValueError):
                recipe.experiment(body)

    def test_changed_formatted_copy_cannot_qualify_successful_parser_exits(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='retry-clock-format-failure-') as name:
            output = Path(name) / 'retry.patch'
            native_format = recipe.format_program
            def damage(root, work, label, body):
                rendered, native = native_format(root, work, label, body)
                return (rendered + b'// damaged copied output\n' if label == 'original' else rendered), native
            with patch.object(recipe, 'format_program', side_effect=damage), \
                    self.assertRaisesRegex(ValueError, 'differ beyond formatting'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.with_suffix('.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual([row['returncode'] for row in receipt['formatting']], [0, 0])
            self.assertFalse(output.exists())

    def test_failed_mechanics_retains_unqualified_receipt_and_generated_patch(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='retry-clock-mechanics-failure-') as name:
            output = Path(name) / 'retry.patch'
            with patch.object(recipe.support, 'tree_apply_roundtrip', side_effect=ValueError('controlled retry source-state refusal')), \
                    self.assertRaisesRegex(ValueError, 'controlled retry source-state refusal'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.with_suffix('.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['formatted_programs_exact'])
            self.assertEqual(recipe.pin(output.read_bytes()), recipe.PUBLISHED)
            self.assertEqual(receipt['error'], 'controlled retry source-state refusal')

    def test_loaded_owned_dependencies_and_changed_producers(self):
        loaded, pending = set(), [recipe]
        while pending:
            module = pending.pop()
            path = Path(module.__file__).resolve()
            if not path.is_relative_to(ROOT):
                continue
            name = path.relative_to(ROOT).as_posix()
            if name in loaded:
                continue
            loaded.add(name)
            for value in vars(module).values():
                dependency = value if isinstance(value, ModuleType) else sys.modules.get(getattr(value, '__module__', ''))
                if dependency is not None and getattr(dependency, '__file__', None):
                    pending.append(dependency)
        self.assertFalse(loaded - set(recipe.producer_inputs(ROOT)))
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='retry-clock-producer-failure-') as name:
            output = Path(name) / 'retry.patch'
            current = recipe.producer_inputs(ROOT)
            changed = {name: dict(expected) for name, expected in current.items()}
            changed['.githooks/check_source_reviews.py']['sha256'] = '0' * 64
            with patch.object(recipe, 'producer_inputs', side_effect=[current, changed]), \
                    self.assertRaisesRegex(ValueError, 'producers changed'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.with_suffix('.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual([row['returncode'] for row in receipt['mechanics']], [0] * 6)

    def test_cli_saved_json_and_usage_two(self):
        with patch.object(recipe, 'generate', return_value={'qualified': True}) as generate, \
                redirect_stdout(io.StringIO()) as output:
            self.assertEqual(recipe.main(['target/fresh.patch']), 0)
            generate.assert_called_once_with(ROOT, 'target/fresh.patch')
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        for arguments in ([], ['--unknown'], ['target/one.patch', 'target/two.patch']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                recipe.main(arguments)
            self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
