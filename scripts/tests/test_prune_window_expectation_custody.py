"""Controls for prune_window_expectation_custody.py, prune_window_repair_prepare.py and prune_window_repair_verify.py.

Metadata positives use an explicitly controlled prior corpus, never fabricated
historical evidence. Actual retained-input replay is checked separately.
"""
import ast
import copy
from contextlib import ExitStack, redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
from types import ModuleType
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_expectation_custody as custody
import prune_window_repair_prepare as writer
import prune_window_repair_verify as qualifier
import adjudication_repair_rust as shared_rust


class PruneWindowCustodyControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.stack = ExitStack()
        try:
            cls.work = Path(cls.stack.enter_context(tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-custody-control-')))
            raw_path = cls.work / 'controlled-prior.log'
            cases = {f'controlled::{index}': 'ignored' if index < 4 else 'ok' for index in range(297)}
            raw = (''.join(f'test {name} ... {value}\n' for name, value in cases.items())
                   + 'test result: ok. 293 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out;\n').encode()
            raw_path.write_bytes(raw)
            declared = {'path': raw_path.relative_to(ROOT).as_posix(), **custody.sources.registry.pin(raw)}
            cases[custody.sources.RANGE_UNIT] = 'ok'
            expected = {'named_results': cases, 'new_unit': custody.sources.RANGE_UNIT, 'prior_native': declared}
            encoded = (json.dumps(expected, indent=2) + '\n').encode()
            profiles = copy.deepcopy(custody.sources.PROFILES)
            profiles['library'].update(custody.sources.registry.pin(encoded))
            cls.stack.enter_context(patch.object(custody.sources, 'PRIOR_NATIVE', declared))
            cls.stack.enter_context(patch.object(custody.sources, 'PROFILES', profiles))
            cls.receipt = custody.prepare(ROOT, (cls.work / 'positive.json').relative_to(ROOT))
            cls.values = custody.verified(ROOT, cls.receipt)
            cls.bank = {'expected_source': cls.receipt, 'expected_suites': cls.values['pg']}
        except BaseException:
            cls.stack.close()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.stack.close()

    def test_actual_metadata_path_joins_all_three_populations_and_full_file_bank(self):
        self.assertEqual(custody.verify_bank(ROOT, self.bank), self.values)
        self.assertEqual(sum(len(row['named_results']) for row in self.values['pg']), 136)
        self.assertEqual(len(self.values['library']['named_results']), 298)
        self.assertEqual(len(self.values['original']), 19)
        self.assertEqual(list(self.values['original'].values()).count('FAILED'), 3)
        self.assertEqual(len(self.receipt['source_inputs']), 21)
        self.assertFalse(self.receipt['native_qualification'])
        files = custody.producer_files(ROOT, self.receipt)
        self.assertEqual(len(files), 30)
        for name, expected in files.items():
            self.assertEqual(custody.sources.registry.pin((ROOT / name).read_bytes()), expected)

    def test_receipt_and_nested_source_or_writer_faults_refuse(self):
        faults = []
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('scope', 'other'), ('source_inputs', {}), ('work', 'target/unrelated'),
                             ('receipt', 'target/missing-custody.json')):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            faults.append(changed)
        for field in ('qualified', 'source_inputs', 'expectations', 'scope'):
            changed = copy.deepcopy(self.receipt)
            changed['writer'][field] = False if field == 'qualified' else {}
            faults.append(changed)
        changed = copy.deepcopy(self.receipt)
        changed['original']['qualified'] = False
        faults.append(changed)
        for changed in faults:
            with self.assertRaises(ValueError):
                custody.verified(ROOT, changed)

    def test_bank_cannot_drop_or_change_the_checked_suite(self):
        faults = [{}, {'expected_source': self.receipt, 'expected_suites': []}]
        changed = copy.deepcopy(self.bank)
        changed['expected_suites'][0]['suite'] = 'other'
        faults.append(changed)
        changed = copy.deepcopy(self.bank)
        changed['expected_suites'][0]['named_results'].pop(next(iter(changed['expected_suites'][0]['named_results'])))
        faults.append(changed)
        for changed in faults:
            with self.assertRaises(ValueError):
                custody.verify_bank(ROOT, changed)

    def test_data_and_every_receipt_layer_refuse_tampering_without_overwrite(self):
        entries = [self.receipt['writer']['expectations']['pg']['result']['path'],
            self.receipt['writer']['expectations']['library']['receipt'],
            self.receipt['original']['result']['path'], self.receipt['writer']['work'] + '/receipt.json',
            self.receipt['receipt']]
        for name in entries:
            path = ROOT / name
            before = path.read_bytes()
            try:
                path.write_bytes(before + b' ')
                with self.subTest(path=name), self.assertRaises(ValueError):
                    custody.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(before)
        saved = (ROOT / self.receipt['receipt']).read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh expectation-custody'):
            custody.prepare(ROOT, self.receipt['receipt'])
        self.assertEqual((ROOT / self.receipt['receipt']).read_bytes(), saved)

    def test_missing_retained_input_and_late_producer_change_keep_outer_unqualified(self):
        output = self.work / 'missing-native.json'
        missing = dict(custody.sources.PRIOR_NATIVE, path=(self.work / 'missing.log').relative_to(ROOT).as_posix())
        with patch.object(custody.sources, 'PRIOR_NATIVE', missing), self.assertRaises(ValueError):
            custody.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        inner = json.loads((ROOT / failed['work'] / 'expected/receipt.json').read_text())
        self.assertFalse(inner['qualified'])
        self.assertTrue(inner['expectations']['pg']['qualified'])
        output = self.work / 'late-source.json'
        before = custody.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after['docs/tasks/artifacts/peer-collab/prune_window_repair_verify.py']['sha256'] = '0' * 64
        with patch.object(custody, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'changed during preparation'):
            custody.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['writer']['qualified'])
        self.assertTrue(failed['original']['qualified'])

    def test_existing_native_bank_refuses_before_any_expectation_preparation(self):
        old = self.work / 'old-native'
        old.mkdir()
        (old / 'inputs.json').write_bytes(b'protected native bank')
        with patch.object(writer, 'OUT', old), patch.object(custody, 'prepare') as prepare, \
                self.assertRaisesRegex(AssertionError, 'preserve the existing native input bank'):
            writer.seal()
        prepare.assert_not_called()
        self.assertEqual((old / 'inputs.json').read_bytes(), b'protected native bank')

    def test_native_qualifier_refuses_missing_expectations_before_readback(self):
        output = self.work / 'native-qualifier'
        output.mkdir()
        files = ['native/result.json', 'pg_tool_result.json', 'native/pg.log',
                 'native/command-1.log', 'native/command-2.log', 'native/command-3.log',
                 'rust_tool_result.json', 'rust_gates.json', 'strict_clippy.log', 'library.log', 'fmt.log']
        for name in files:
            path = output / name
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(b'controlled prerequisite marker')
        bank = {'inputs': {}, 'historical_producers': {}, 'producers': {}}
        (output / 'inputs.json').write_text(json.dumps(bank))
        for arguments in ([], ['--rust-only']):
            with self.subTest(arguments=arguments), patch.object(qualifier, 'OUT', output), \
                    patch.object(qualifier.runpy, 'run_path') as readback, self.assertRaises(ValueError):
                qualifier.main(arguments)
            readback.assert_not_called()
        self.assertFalse((output / 'focused_verified.json').exists())
        self.assertFalse((output / 'rust_verified.json').exists())

    def test_original_completion_and_rust_predicates_and_shared_gate_copy_are_preserved(self):
        registry = custody.sources.registry
        revision = registry.resolve(ROOT, 'REASONBRAID-REPAIR-0758')
        old = registry.GitSources(ROOT, revision).read('docs/tasks/artifacts/peer-collab/prune_window_repair_verify.py').decode()
        current = (ROOT / 'docs/tasks/artifacts/peer-collab/prune_window_repair_verify.py').read_text()
        def functions(text):
            return {node.name: node for node in ast.parse(text).body if isinstance(node, ast.FunctionDef)}
        before, after = functions(old), functions(current)
        self.assertEqual(ast.get_source_segment(old, before['completed']), ast.get_source_segment(current, after['completed']))
        removed = [node for node in before['rust'].body if isinstance(node, ast.Assign)
                   and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name) and node.targets[0].id == 'expected']
        self.assertEqual(len(removed), 1)
        self.assertEqual(ast.get_source_segment(old, removed[0]),
            "expected = json.loads((ART / 'prune_window_repair_library_expected.json').read_text())")
        before['rust'].body.remove(removed[0])
        self.assertEqual(ast.dump(ast.Module(body=before['rust'].body, type_ignores=[])),
                         ast.dump(ast.Module(body=after['rust'].body, type_ignores=[])))
        self.assertEqual([arg.arg for arg in after['rust'].args.args], ['bank', 'reader', 'expected'])
        self.assertEqual(shared_rust.copied_functions(), ['main', 'pin', 'verify'])
        self.assertEqual(custody.sources.reader.calendar_controls(), 48)

    def test_loaded_owned_dependencies_and_bounded_dispatch_usage(self):
        loaded, pending = set(), [custody, writer, qualifier]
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
        self.assertFalse(loaded - set(custody.producer_inputs(ROOT)))
        for module, arguments in ((writer, ['--expectations-only']),
            (writer, ['seal', '--expectations-only', 'target/fresh.json']),
            (qualifier, ['--rust-only', '--expectations-only', 'target/fresh.json']),
            (qualifier, ['--final', '--rust-only'])):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                module.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with patch.object(custody, 'prepare', return_value={'qualified': True}) as prepare, \
                patch.object(writer, 'seal') as seal, redirect_stdout(io.StringIO()):
            self.assertEqual(writer.main(['--expectations-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with(ROOT, 'target/fresh.json')
            seal.assert_not_called()
        with patch.object(custody, 'prepare', return_value={'qualified': True}) as prepare, \
                patch.object(qualifier, 'rust') as rust, redirect_stdout(io.StringIO()):
            self.assertEqual(qualifier.main(['--expectations-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with(ROOT, 'target/fresh.json')
            rust.assert_not_called()


if __name__ == '__main__':
    unittest.main()
