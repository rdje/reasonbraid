"""Source replay controls for admission_baseline_recipe.py and historical_patch_support.py."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
DIRECTORY = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(DIRECTORY))
spec = importlib.util.spec_from_file_location('admission_baseline', DIRECTORY / 'admission_baseline_recipe.py')
recipe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recipe)
support = recipe.support


class AdmissionBaselineSourceControls(unittest.TestCase):
    def test_selection_uses_authored_methods_and_refuses_missing_or_duplicate_sources(self):
        before = b'class Earlier: pass\n\n\nclass WriteModuleTests: pass\n'
        authored = b'class AdmissionMentionTests:\n    def chosen(self):\n        return "authored"\n\n    def later(self): pass\n'
        with patch.object(recipe, 'MEMBERS', frozenset({'chosen'})):
            result = recipe.source_images(before, authored)
            self.assertIn(b'return "authored"', result)
            self.assertNotIn(b'def later', result)
            self.assertLess(result.index(b'class AdmissionMentionTests'), result.index(b'class WriteModuleTests'))
            for invalid in (b'class Other: pass\n', authored.replace(b'chosen', b'other'),
                            authored + b'\nclass AdmissionMentionTests: pass\n',
                            authored.replace(b'    def chosen', b'    @decorated\n    def chosen')):
                with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                    recipe.source_images(before, invalid)

    def test_native_diff_and_standalone_mechanics_never_create_a_git_index(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='source-patch-controls-') as temporary:
            work = Path(temporary)
            before = b'fn example() {\n    old();\n}\n'
            after = b'fn example() {\n    new();\n}\n'
            raw, published = support.patch_from_sources(work, 'src/example.rs', before, after)
            self.assertEqual(raw, published)
            self.assertTrue(raw.startswith(b'diff --git a/src/example.rs b/src/example.rs\n'))
            patch_file = work / 'source.patch'
            patch_file.write_bytes(published)
            results = support.apply_roundtrip(work, 'src/example.rs', before, after, patch_file)
            self.assertEqual([row['returncode'] for row in results], [0] * 6)
            self.assertEqual((work / 'mechanics/src/example.rs').read_bytes(), after)
            self.assertFalse(any(path.name == '.git' for path in work.rglob('*')))
            with self.assertRaises(ValueError):
                support.patch_from_sources(work, 'src/example.rs', before, before)
            for name in ('../outside.rs', '/outside.rs', 'src\\outside.rs', ''):
                with self.subTest(name=name), self.assertRaises(ValueError):
                    support.target_file(work, name)

    def test_historical_import_sources_follow_transitive_flat_modules_and_refuse_packages(self):
        from types import SimpleNamespace
        bodies = {'scripts/tests/test.py': b'import helper\nimport unittest\n',
                  'scripts/helper.py': b'from final import value\n', 'scripts/final.py': b'value = 1\n'}
        view = SimpleNamespace(paths=set(bodies), read=bodies.__getitem__)
        self.assertEqual(support.python_sources(view, 'scripts/tests/test.py'), bodies)
        bodies['scripts/tests/test.py'] = b'import importlib.util\n'
        self.assertEqual(set(support.python_sources(view, 'scripts/tests/test.py')),
                         {'scripts/tests/test.py'})
        self.assertEqual(support.python_sources(view, 'scripts/tests/test.py',
                                               file_roots=('scripts/helper.py',)), bodies)
        for body in (b'from . import helper\n', b'import helper.nested\n', b'import unavailable_external\n'):
            bodies['scripts/tests/test.py'] = body
            with self.subTest(body=body), self.assertRaises(ValueError):
                support.python_sources(view, 'scripts/tests/test.py')

    def test_failed_baseline_receipt_keeps_the_native_exit_before_validation(self):
        from types import SimpleNamespace
        before = b'class Earlier: pass\n\n\nclass WriteModuleTests: pass\n'
        authored = b'class AdmissionMentionTests:\n    def chosen(self): pass\n'
        original = SimpleNamespace(paths={recipe.SOURCE}, read=lambda _name: before)
        newer = SimpleNamespace(read=lambda _name: authored)
        def failed(root, image, prefix):
            stderr = Path(str(prefix) + '.stderr.log')
            stderr.write_text('Ran 1 test in 0.0s\nFAILED (errors=1)\n')
            return {'returncode': 7, 'stderr': stderr.relative_to(root).as_posix()}
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='failed-baseline-receipt-') as temporary:
            directory = Path(temporary)
            destination = (directory / 'source.patch').relative_to(ROOT)
            with patch.object(recipe, 'MEMBERS', frozenset({'chosen'})), \
                    patch.object(recipe, 'FILE_ROOTS', ()), \
                    patch.object(recipe, 'resolve', side_effect=['original', 'authored']), \
                    patch.object(recipe, 'GitSources', side_effect=[original, newer]), \
                    patch.object(support, 'run_unittest', side_effect=failed):
                with self.assertRaisesRegex(ValueError, 'count/exit'):
                    recipe.generate(ROOT, destination, replay=True)
            receipt = json.loads((directory / 'source.json').read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual(receipt['baseline']['returncode'], 7)
            self.assertIn('count/exit', receipt['error'])

    def test_native_receipt_requires_real_counts_exits_and_named_red_class(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='native-receipt-controls-') as temporary:
            directory = Path(temporary)
            log = directory / 'stderr.log'
            relative = log.relative_to(ROOT).as_posix()
            log.write_text('Ran 21 tests in 0.1s\n\nOK\n')
            good = {'stderr': relative, 'returncode': 0}
            self.assertEqual(recipe.verify_native(ROOT, good, 21, red=False)['tests'], 21)
            for receipt, count in [({**good, 'returncode': 1}, 21), (good, 32)]:
                with self.assertRaises(ValueError):
                    recipe.verify_native(ROOT, receipt, count, red=False)
            failures = ''.join(f'FAIL: case (tests.AdmissionMentionTests.case_{i})\n' for i in range(20))
            error = 'ERROR: test_literal_routes_and_modules_are_not_registered_source (tests.AdmissionMentionTests.literal)\n'
            text = failures + error + 'Ran 32 tests in 0.1s\nFAILED (failures=20, errors=1)\n'
            log.write_text(text)
            self.assertEqual(len(recipe.verify_native(ROOT, {**good, 'returncode': 1}, 32, red=True)['failures']), 20)
            log.write_text(text.replace('AdmissionMentionTests', 'UnrelatedTests', 1))
            with self.assertRaises(ValueError):
                recipe.verify_native(ROOT, {**good, 'returncode': 1}, 32, red=True)


if __name__ == '__main__':
    unittest.main()
