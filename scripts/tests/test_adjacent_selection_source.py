"""Controls for adjacent_selection_source.py; synthetic prior metadata only.

No test reads an old native bank or starts a compiler, observer or PG process.
"""
import ast
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
from types import ModuleType
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjacent_selection_source as source
import test_prune_adjacent_expected_sources as fixtures


class AdjacentSelectionControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.AdjacentExpectedSourceControls.setUpClass()
        cls.fixture = fixtures.AdjacentExpectedSourceControls
        cls.work = cls.fixture.work
        try:
            cls.receipt = source.prepare(ROOT, (cls.work / 'selection.json').relative_to(ROOT), cls.fixture.receipt)
            cls.expected = [dict(suite=row['suite'], named_results=row['named_results']) for row in cls.fixture.rows[:9]]
            cls.bank = {'selection_source': cls.receipt, 'expected_suites': cls.expected,
                'producers': source.producer_files(ROOT, cls.receipt)}
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def test_exact_existing_suite_order_projection_and_complete_custody(self):
        self.assertEqual(source.verified(ROOT, self.receipt), self.expected)
        self.assertEqual(source.verified(ROOT, dict(reversed(list(self.receipt.items())))), self.expected)
        self.assertEqual(source.verify_bank(ROOT, self.bank), self.expected)
        self.assertEqual(len(self.expected), 9)
        self.assertEqual(sum(len(row['named_results']) for row in self.expected), 220)
        self.assertEqual(len(self.receipt['source_inputs']), 20)
        self.assertEqual(len(self.bank['producers']), 32)
        self.assertFalse(self.receipt['native_qualification'])
        for name in ('prune_window_confirmation_pg_prepare.py', 'adjudication_adjacent_prepare.py'):
            tree = ast.parse((ROOT / 'docs/tasks/artifacts/peer-collab' / name).read_text())
            declarations = [node.value for node in tree.body if isinstance(node, ast.Assign)
                and any(isinstance(target, ast.Name) and target.id == 'SUITES' for target in node.targets)]
            self.assertEqual(len(declarations), 1)
            self.assertEqual(tuple(ast.literal_eval(declarations[0])), source.SUITES)
        for suites in (tuple(reversed(source.SUITES)), source.SUITES[:-1], (*source.SUITES, 'node_inbox')):
            with patch.object(source, 'SUITES', suites), self.assertRaises(ValueError):
                source.selection(ROOT, self.fixture.receipt)

    def test_receipt_schema_map_source_pair_raw_and_canonical_self_faults_refuse(self):
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('scope', 'other'), ('receipt', 'target/missing.json'), ('source_inputs', {}),
                             ('source_contracts', {}), ('expected_source', {}), ('expected_suites', [])):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): source.verified(ROOT, changed)
        changed = copy.deepcopy(self.receipt)
        name = next(iter(changed['expected_suites'][0]['named_results']))
        changed['expected_suites'][0]['named_results'][name] = 'FAILED'
        with self.assertRaises(ValueError): source.verified(ROOT, changed)
        for name in (self.receipt['receipt'], self.fixture.receipt['result']['path'],
                     self.fixture.receipt['receipt'], self.fixture.rows[0]['previous_raw']['path']):
            path = ROOT / name
            raw = path.read_bytes()
            try:
                path.write_bytes(raw + b' ')
                with self.assertRaises(ValueError): source.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(raw)

    def test_native_bank_requires_the_checked_map_and_every_producer(self):
        for value in (None, [], {}, {'selection_source': self.receipt}):
            with self.subTest(value=type(value).__name__), self.assertRaises(ValueError):
                source.verify_bank(ROOT, value)
        for field, value in (('selection_source', {}), ('expected_suites', []), ('producers', {}), ('producers', [])):
            changed = copy.deepcopy(self.bank)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): source.verify_bank(ROOT, changed)
        for name in (source.MODULE, self.receipt['receipt'], self.fixture.receipt['result']['path']):
            changed = copy.deepcopy(self.bank)
            changed['producers'].pop(name)
            with self.assertRaises(ValueError): source.verify_bank(ROOT, changed)

    def test_partial_and_late_failures_stay_unqualified_without_overwrite(self):
        output = self.work / 'failed.json'
        with patch.object(source, 'selection', side_effect=ValueError('controlled failed selection')), \
                self.assertRaisesRegex(ValueError, 'failed selection'):
            source.prepare(ROOT, output.relative_to(ROOT), self.fixture.receipt)
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])
        before = source.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after[source.MODULE]['sha256'] = '0' * 64
        output = self.work / 'late.json'
        with patch.object(source, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'sources changed'):
            source.prepare(ROOT, output.relative_to(ROOT), self.fixture.receipt)
        self.assertFalse(json.loads(output.read_text())['qualified'])
        path = ROOT / self.receipt['receipt']
        raw = path.read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh adjacent selection'):
            source.prepare(ROOT, self.receipt['receipt'])
        self.assertEqual(path.read_bytes(), raw)
        link = self.work / 'linked.json'
        link.symlink_to(path)
        with self.assertRaises(ValueError): source.prepare(ROOT, link.relative_to(ROOT))
        self.assertEqual(path.read_bytes(), raw)

    def test_import_and_loaded_dependency_closure_need_no_native_bank(self):
        actual = Path.read_text
        def no_native(path, *arguments, **options):
            self.assertNotIn(path.name, ('inputs.json', 'inputs_qualified.json', 'final_verified.json'))
            return actual(path, *arguments, **options)
        with patch.object(Path, 'read_text', no_native), patch.object(source.subprocess, 'Popen') as launch:
            namespace = runpy.run_path(str(ROOT / source.MODULE))
        launch.assert_not_called()
        self.assertIn('prepare', namespace)
        loaded, pending = set(), [source]
        while pending:
            module = pending.pop()
            path = Path(module.__file__).resolve()
            if not path.is_relative_to(ROOT): continue
            name = path.relative_to(ROOT).as_posix()
            if name in loaded: continue
            loaded.add(name)
            for value in vars(module).values():
                dependency = value if isinstance(value, ModuleType) else sys.modules.get(getattr(value, '__module__', ''))
                if dependency is not None and getattr(dependency, '__file__', None): pending.append(dependency)
        self.assertFalse(loaded - set(source.SOURCE_FILES))

    def test_actual_cli_uses_only_git_and_refuses_invalid_or_existing_outputs(self):
        actual = source.subprocess.Popen
        def only_git(command, *arguments, **options):
            self.assertEqual(command[0], 'git')
            return actual(command, *arguments, **options)
        output = (self.work / 'command.json').relative_to(ROOT).as_posix()
        with patch.object(source.subprocess, 'Popen', side_effect=only_git), redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(source.main([output]), 0)
        receipt = json.loads(stdout.getvalue())
        self.assertEqual(receipt, json.loads((ROOT / output).read_text()))
        self.assertEqual(source.verified(ROOT, receipt), self.expected)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(source.main([output]), 1)
            self.assertEqual(source.main(['docs/forbidden.json']), 1)
            self.assertEqual(source.main([(self.work / 'bad.txt').relative_to(ROOT).as_posix()]), 1)
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            source.main(['--unknown'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
