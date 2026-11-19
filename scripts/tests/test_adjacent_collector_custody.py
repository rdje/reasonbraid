"""Controls for adjacent_collector_custody.py and prune_adjacent_run_and_collect.py.

Explicit prior metadata fixtures establish no native outcome. No test invokes
PostgreSQL, a native observer, Cargo or the collector's native body successfully.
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
import adjacent_collector_custody as custody
import prune_adjacent_run_and_collect as collector
import test_prune_adjacent_expected_sources as fixtures


class AdjacentCollectorCustodyControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.AdjacentExpectedSourceControls.setUpClass()
        cls.fixture = fixtures.AdjacentExpectedSourceControls
        cls.work = cls.fixture.work
        try:
            cls.receipt = custody.prepare(ROOT, (cls.work / 'collector.json').relative_to(ROOT), cls.fixture.receipt)
            cls.bank = {'expected_source': cls.fixture.receipt, 'collector_source': cls.receipt,
                'expected_suites': cls.fixture.rows, 'expected_manifest': cls.fixture.receipt['result'],
                'producers': custody.producer_files(ROOT, cls.receipt)}
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def sources(self):
        registry = custody.plans.registry
        original = registry.GitSources(ROOT, registry.resolve(ROOT, custody.plans.UNIT)).read(custody.COLLECTOR).decode()
        return original, (ROOT / custody.COLLECTOR).read_bytes().decode()

    def test_complete_native_body_source_custody_and_import_safety(self):
        self.assertEqual(custody.verify_bank(ROOT, self.bank), self.fixture.rows)
        self.assertEqual(len(self.receipt['source_inputs']), 18)
        self.assertEqual(len(custody.producer_files(ROOT, self.receipt)), 30)
        contract = self.receipt['collector_source']
        self.assertEqual(contract['native_statements'], 17)
        self.assertEqual(contract['helpers'], ['pin', 'save'])
        self.assertEqual(contract['expectation_guards'], 1)
        self.assertEqual(contract['terminal_raise_to_return'], 1)
        self.assertFalse(self.receipt['native_qualification'])
        actual = Path.read_text
        def no_native_reads(path, *args, **options):
            self.assertNotIn(path.name, ('inputs.json', 'before_runs.json'))
            return actual(path, *args, **options)
        with patch.object(Path, 'read_text', no_native_reads), patch.object(collector.subprocess, 'Popen') as launch:
            namespace = runpy.run_path(str(ROOT / custody.COLLECTOR))
        launch.assert_not_called()
        self.assertNotIn('BANK', namespace)
        self.assertIn('run', namespace)

    def test_body_guard_declaration_import_and_binding_changes_refuse(self):
        original, current = self.sources()
        line = '    expectations.verify_native_bank(ROOT, BANK)\n'
        faults = [current.replace(line, '', 1), current.replace(line, line + line, 1),
            current.replace(line, '', 1).replace(
                "    streams = {}", line + '    streams = {}', 1),
            current.replace('code = process.wait()', 'code = 0', 1),
            current.replace("BANK['historical_producers']", "BANK['inputs']", 1),
            current.replace("streams[path.name] = path.open('rb')", "streams[path.name] = path.open('wb')", 1),
            current.replace('def pin(path):', '@altered\ndef pin(path):', 1),
            current.replace('def save(name, value):', '@altered\ndef save(name, value):', 1),
            current + '\nimport os as pin\n', current + '\nimport os\n',
            current.replace('import time\n', '', 1),
            current.replace('return expectations.entry(ROOT, run, arguments)', 'return 0', 1),
            current.replace('import adjacent_collector_custody as expectations', 'import os as expectations', 1),
            current.replace('def run():', 'def run(unchecked=None):', 1),
            current + '\nrun()\n', current + '\ndef pin(path):\n    return {}\n',
            current + '\nasync def main():\n    pass\n']
        for changed in faults:
            self.assertNotEqual(changed, current)
            with self.assertRaises(ValueError): custody.collector_contract(original, changed)
        with self.assertRaises(ValueError): custody.collector_contract(original, 'not valid Python !')
        parse = ast.parse
        def older_fields(text, *args, **options):
            options['feature_version'] = (3, 11)
            tree = parse(text, *args, **options)
            for node in ast.walk(tree):
                if isinstance(node, ast.FunctionDef) and hasattr(node, 'type_params'): del node.type_params
            return tree
        with patch.object(custody.ast, 'parse', side_effect=older_fields):
            self.assertEqual(custody.collector_contract(original, current)['native_statements'], 17)

    def test_source_receipt_nested_plan_and_native_bank_faults_refuse(self):
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('scope', 'other'), ('receipt', 'target/missing.json'), ('source_inputs', {}),
                             ('collector_source', {}), ('expected_source', {})):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): custody.verified(ROOT, changed)
        path = ROOT / self.receipt['receipt']
        raw = path.read_bytes()
        try:
            path.write_bytes(raw + b' ')
            with self.assertRaises(ValueError): custody.verified(ROOT, self.receipt)
        finally:
            path.write_bytes(raw)
        with self.assertRaisesRegex(ValueError, 'fresh adjacent collector'):
            custody.prepare(ROOT, self.receipt['receipt'], self.fixture.receipt)
        self.assertEqual(path.read_bytes(), raw)
        for field, value in (('collector_source', {}), ('expected_suites', []), ('producers', {})):
            changed = copy.deepcopy(self.bank)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): custody.verify_bank(ROOT, changed)
        other = custody.plans.generate(ROOT, (self.work / 'other-plan.json').relative_to(ROOT))
        changed = copy.deepcopy(self.bank)
        changed['expected_source'] = other
        changed['expected_manifest'] = other['result']
        changed['producers'].update(custody.plans.producer_files(ROOT, other))
        with self.assertRaisesRegex(ValueError, 'plan must match'):
            custody.verify_bank(ROOT, changed)

    def test_invalid_custody_refuses_before_before_runs_or_native_setup(self):
        faults = [{}, copy.deepcopy(self.bank)]
        for field, value in (('collector_source', {}), ('expected_suites', []), ('producers', {})):
            changed = copy.deepcopy(self.bank)
            changed[field] = value
            faults.append(changed)
        for index, bank in enumerate(faults):
            directory = self.work / f'blocked-native-{index}'
            directory.mkdir()
            (directory / 'inputs.json').write_text(json.dumps(bank))
            actual = collector.subprocess.Popen
            launches = []
            def only_git(command, *args, **options):
                if command[0] != 'git':
                    launches.append(command)
                    raise AssertionError('native setup must not start')
                return actual(command, *args, **options)
            with patch.object(collector, 'OUT', directory), patch.object(collector.subprocess, 'Popen', side_effect=only_git), \
                    patch.object(collector, 'pin') as pin, self.assertRaises(ValueError):
                collector.run()
            self.assertEqual(launches, [])
            pin.assert_not_called()
            self.assertEqual({p.name for p in directory.iterdir()}, {'inputs.json'})

    def test_failed_or_late_preparation_stays_unqualified(self):
        output = self.work / 'source-refusal.json'
        with patch.object(custody, 'collector_source', side_effect=ValueError('controlled source refusal')), \
                self.assertRaisesRegex(ValueError, 'controlled source refusal'):
            custody.prepare(ROOT, output.relative_to(ROOT), self.fixture.receipt)
        self.assertFalse(json.loads(output.read_text())['qualified'])
        output = self.work / 'missing-plan.json'
        with patch.object(custody.plans, 'generate', side_effect=ValueError('controlled missing raw')), \
                self.assertRaisesRegex(ValueError, 'controlled missing raw'):
            custody.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertNotIn('expected_source', failed)
        output = self.work / 'late-source.json'
        before = custody.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after[custody.COLLECTOR]['sha256'] = '0' * 64
        with patch.object(custody, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'changed during preparation'):
            custody.prepare(ROOT, output.relative_to(ROOT), self.fixture.receipt)
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])

    def test_loaded_dependencies_and_bounded_cli_only_use_git(self):
        loaded, pending = set(), [custody, collector]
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
        self.assertFalse(loaded - set(custody.SOURCE_FILES))
        actual = custody.subprocess.Popen
        def only_git(command, *args, **options):
            self.assertEqual(command[0], 'git')
            return actual(command, *args, **options)
        output = self.work / 'command-collector.json'
        with patch.object(custody.subprocess, 'Popen', side_effect=only_git), patch.object(collector, 'run') as native, \
                redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(collector.main(['--expectations-only', output.relative_to(ROOT).as_posix()]), 0)
        native.assert_not_called()
        receipt = json.loads(stdout.getvalue())
        self.assertEqual(receipt, json.loads(output.read_text()))
        self.assertEqual(custody.verified(ROOT, receipt), self.fixture.rows)
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            collector.main(['--unknown'])
        self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(collector.main(['--expectations-only', 'docs/forbidden.json']), 1)


if __name__ == '__main__':
    unittest.main()
