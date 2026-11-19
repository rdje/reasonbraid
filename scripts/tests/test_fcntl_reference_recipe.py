"""Source controls for fcntl_reference_recipe.py, fcntl_reference.py,
fcntl_reference_child.py and fcntl_reference_lldb.py; never run the diagnostic.
"""
import ast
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
import fcntl_reference_recipe as recipe


class FcntlReferenceRecipeControls(unittest.TestCase):
    def test_actual_reconstruction_exact_inputs_and_all_six_source_states(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fcntl-source-control-') as name:
            output = Path(name) / 'reference.patch'
            receipt = recipe.generate(ROOT, output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['before'], {})
            self.assertEqual(len(receipt['after']), 3)
            self.assertEqual(len(receipt['producer_inputs']), 8)
            self.assertEqual(recipe.pin(output.read_bytes()), recipe.PUBLISHED)
            self.assertEqual([row['returncode'] for row in receipt['mechanics']], [0] * 6)
            work = ROOT / receipt['work']
            for target, expected in recipe.source_images(ROOT).items():
                self.assertEqual((work / 'after' / target).read_bytes(), expected)
                self.assertEqual((work / 'mechanics' / target).read_bytes(), expected)
                ast.parse(expected)
            self.assertNotIn(b'\nindex ', output.read_bytes())
            saved = output.read_bytes(), output.with_suffix('.json').read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh fcntl'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            self.assertEqual(saved, (output.read_bytes(), output.with_suffix('.json').read_bytes()))

    def test_changed_or_linked_authored_input_refuses_without_executing_it(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fcntl-input-control-') as name:
            root = Path(name)
            inputs = root / recipe.INPUTS
            inputs.mkdir(parents=True)
            for filename in recipe.EXPECTED:
                (inputs / filename).write_bytes((ROOT / recipe.INPUTS / filename).read_bytes())
            recipe.source_images(root)
            filename = next(iter(recipe.EXPECTED))
            changed = inputs / filename
            changed.write_bytes(changed.read_bytes() + b'\nraise RuntimeError("never execute")\n')
            with self.assertRaisesRegex(ValueError, 'exact frozen authored'):
                recipe.source_images(root)
            changed.unlink()
            changed.symlink_to(ROOT / recipe.INPUTS / filename)
            with self.assertRaisesRegex(ValueError, 'regular same-volume'):
                recipe.source_images(root)

    def test_wrong_new_file_headers_or_payload_cannot_publish(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fcntl-framing-control-') as name:
            work = Path(name)
            raw, _ = recipe.support.tree_patch_from_sources(work, {}, recipe.source_images(ROOT))
            recipe.publication(raw)
            lines = raw.splitlines(keepends=True)
            header = next(line for line in lines if line.startswith(b'index '))
            for changed in (raw.replace(header, b'', 1), raw.replace(header, b'index 00000001..12345678\n', 1),
                            raw + header, raw.replace(b'+import fcntl\n', b'+import changed\n', 1)):
                with self.subTest(changed=recipe.pin(changed)), self.assertRaises(ValueError):
                    recipe.publication(changed)

    def test_failed_mechanics_retains_unqualified_receipt_and_generated_patch(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fcntl-mechanics-failure-') as name:
            output = Path(name) / 'reference.patch'
            with patch.object(recipe.support, 'tree_apply_roundtrip', side_effect=ValueError('controlled source-state refusal')), \
                    self.assertRaisesRegex(ValueError, 'controlled source-state refusal'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.with_suffix('.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual(receipt['published_patch'], recipe.PUBLISHED)
            self.assertEqual(recipe.pin(output.read_bytes()), recipe.PUBLISHED)
            self.assertEqual(receipt['error'], 'controlled source-state refusal')

    def test_changed_producers_cannot_qualify_successful_source_mechanics(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='fcntl-producer-failure-') as name:
            output = Path(name) / 'reference.patch'
            current = recipe.producer_inputs(ROOT)
            changed = {name: dict(expected) for name, expected in current.items()}
            changed['.githooks/check_source_reviews.py']['sha256'] = '0' * 64
            with patch.object(recipe, 'producer_inputs', side_effect=[current, changed]), \
                    self.assertRaisesRegex(ValueError, 'producers changed'):
                recipe.generate(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.with_suffix('.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual([row['returncode'] for row in receipt['mechanics']], [0] * 6)

    def test_loaded_owned_dependencies_are_all_fingerprinted(self):
        loaded = set()
        pending = [recipe]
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
        self.assertIn('.githooks/check_source_reviews.py', loaded)
        self.assertFalse(loaded - set(recipe.producer_inputs(ROOT)))

    def test_command_reports_saved_receipt_and_bad_usage_is_two(self):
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
