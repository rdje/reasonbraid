"""Controls for prune_window_repair_run.py, prune_window_repair_retry_verify.py and prune_window_expectation_custody.py.

Reuse controlled metadata setup only; no historical native success is invented
and no PG process is launched by these controls.
"""
import ast
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_expectation_custody as custody
import prune_window_repair_run as collector
import prune_window_repair_retry_verify as retry
import test_prune_window_expectation_custody as fixtures


class PruneWindowCollectorControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Reuse the setup, without inheriting or rerunning its custody tests.
        fixtures.PruneWindowCustodyControls.setUpClass()
        cls.fixture = fixtures.PruneWindowCustodyControls
        cls.work, cls.receipt, cls.bank = cls.fixture.work, cls.fixture.receipt, cls.fixture.bank

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def sources(self):
        registry = custody.sources.registry
        revision = registry.resolve(ROOT, custody.COLLECTOR_UNIT)
        original = registry.GitSources(ROOT, revision).read(custody.COLLECTOR).decode()
        return original, (ROOT / custody.COLLECTOR).read_text()

    def test_complete_collector_and_import_safety_contract(self):
        contract = custody.collector_source(ROOT)
        self.assertEqual(contract['helpers'], ['pin', 'save'])
        self.assertEqual(contract['native_statements'], 18)
        self.assertEqual(contract['expectation_guards'], 1)
        self.assertEqual(contract['terminal_raise_to_return'], 1)
        self.assertEqual(contract['entry_delegate'], 'expectations.entry(ROOT, run, arguments)')
        self.assertEqual(self.receipt['format_version'], 2)
        self.assertEqual(self.receipt['collector_source'], contract)
        self.assertEqual(len(self.receipt['source_inputs']), 24)
        original = Path.read_text
        def read(path, *arguments, **options):
            self.assertNotIn(path.name, ('inputs.json', 'inputs_qualified.json', 'before_runs.json'))
            return original(path, *arguments, **options)
        with patch.object(Path, 'read_text', read), patch.object(collector.subprocess, 'Popen') as launch:
            namespace = runpy.run_path(str(ROOT / custody.COLLECTOR))
        launch.assert_not_called()
        self.assertIn('run', namespace)

    def test_copied_collector_changes_missing_or_moved_guard_and_import_jobs_refuse(self):
        original, current = self.sources()
        line = '    expectations.verify_bank(ROOT, BANK)\n'
        faults = [current.replace(line, '', 1), current.replace(line, line + line, 1),
            current.replace(line, '', 1).replace('    BEFORE =', line + '    BEFORE =', 1),
            current.replace('time.sleep(0.05)', 'time.sleep(0.1)', 1),
            current.replace("BANK['historical_producers']", "BANK['inputs']", 1),
            current.replace("data = path.read_bytes()", "data = b''", 1),
            current.replace('def pin(path):', '@altered\ndef pin(path):', 1),
            current.replace('def save(name, value):', '@altered\ndef save(name, value):', 1),
            current + '\nimport os as pin\n',
            current + '\nfrom pathlib import Path as save\n',
            current + '\nimport os\n',
            current.replace('import time\n', '', 1),
            current.replace('import prune_window_expectation_custody as expectations', 'import os as expectations', 1),
            current + '\nrun()\n', current + '\n' + "def pin(path):\n    return {}\n",
            current.replace('def run():', 'def run(unchecked=None):', 1),
            current.replace('return expectations.entry(ROOT, run, arguments)', 'return 0', 1),
            current.replace('return expectations.entry(ROOT, run, arguments)', 'return run()', 1),
            current.replace('return expectations.entry(ROOT, run, arguments)',
                            'run()\n    return expectations.entry(ROOT, run, arguments)', 1),
            current.replace('def main(arguments=None):', '@altered\ndef main(arguments=None):', 1),
            current.replace('def main(arguments=None):', 'def main(arguments=None, unchecked=True):', 1),
            current + '\nasync def main():\n    pass\n']
        for changed in faults:
            self.assertNotEqual(changed, current)
            with self.assertRaises(ValueError):
                custody.collector_contract(original, changed)
        with self.assertRaises(ValueError):
            custody.collector_contract(original, 'not valid Python !')

    def test_python311_grammar_and_missing_newer_ast_fields_are_supported(self):
        original, current = self.sources()
        parse = ast.parse
        def older_fields(text, *arguments, **options):
            options['feature_version'] = (3, 11)
            tree = parse(text, *arguments, **options)
            for node in ast.walk(tree):
                if isinstance(node, ast.FunctionDef) and hasattr(node, 'type_params'):
                    del node.type_params
            return tree
        with patch.object(custody.ast, 'parse', side_effect=older_fields):
            self.assertEqual(custody.collector_contract(original, current)['native_statements'], 18)

    def test_missing_wrong_or_changed_expectations_refuse_before_run_setup_or_pg_launch(self):
        output = self.work / 'collector'
        output.mkdir()
        native = output / 'native'
        native.mkdir()
        base = dict(copy.deepcopy(self.bank), inputs={}, historical_producers={}, producers={})
        faults = []
        missing = copy.deepcopy(base)
        missing.pop('expected_source')
        faults.append(missing)
        changed = copy.deepcopy(base)
        changed['expected_source']['qualified'] = False
        faults.append(changed)
        changed = copy.deepcopy(base)
        changed['expected_suites'][0]['suite'] = 'other'
        faults.append(changed)
        changed = copy.deepcopy(base)
        changed['expected_source']['collector_source']['native_statements'] = 0
        faults.append(changed)
        actual_popen = collector.subprocess.Popen
        def only_sources(command, *arguments, **options):
            if command and command[:2] == ['bash', 'scripts/run_pg_tests.sh']:
                self.fail('refused expectation custody reached PG')
            return actual_popen(command, *arguments, **options)
        for changed in faults:
            (output / 'inputs.json').write_text(json.dumps(changed))
            with patch.object(collector, 'OUT', native), \
                    patch.object(collector.subprocess, 'Popen', side_effect=only_sources), \
                    self.assertRaises(ValueError):
                collector.run()
            self.assertFalse((native / 'pg.log').exists())
            self.assertFalse((native / 'started.json').exists())
        bank = copy.deepcopy(base)
        (output / 'inputs.json').write_text(json.dumps(bank))
        data = ROOT / self.receipt['writer']['expectations']['pg']['result']['path']
        saved = data.read_bytes()
        try:
            data.write_bytes(saved + b' ')
            with patch.object(collector, 'OUT', native), \
                    patch.object(collector.subprocess, 'Popen', side_effect=only_sources), \
                    self.assertRaises(ValueError):
                collector.run()
        finally:
            data.write_bytes(saved)
        self.assertFalse((native / 'pg.log').exists())

    def test_retry_requires_same_checked_expectation_receipt_before_lifecycle_reads(self):
        output = self.work / 'retry'
        output.mkdir()
        old = dict(copy.deepcopy(self.bank), inputs={}, original_inputs={}, historical_producers={},
                   source_identity={}, original_native={})
        changed = copy.deepcopy(old)
        changed.pop('expected_source')
        (output / 'inputs.json').write_text(json.dumps(old))
        (output / 'inputs_qualified.json').write_text(json.dumps(changed))
        with patch.object(retry, 'OUT', output), patch.object(retry.runpy, 'run_path') as producer, self.assertRaises(ValueError):
            retry.main([])
        producer.assert_not_called()
        source = {'returncode': 0, 'inverse_exact': True, 'no_lint_verdict_from_attempt1': True,
                  'interrupted_tool': {'consumed': True, 'exit_code': 130}}
        changed = copy.deepcopy(old)
        changed['expected_source']['work'] += '-other'
        with self.assertRaisesRegex(AssertionError, 'expected_source'):
            retry.check(changed, old, source, {}, {}, {}, {})
        registry = custody.sources.registry
        revision = registry.resolve(ROOT, custody.COLLECTOR_UNIT)
        text = registry.GitSources(ROOT, revision).read('docs/tasks/artifacts/peer-collab/prune_window_repair_retry_verify.py').decode()
        def check_node(text):
            return next(node for node in ast.parse(text).body if isinstance(node, ast.FunctionDef) and node.name == 'check')
        before = check_node(text)
        after = check_node((ROOT / 'docs/tasks/artifacts/peer-collab/prune_window_repair_retry_verify.py').read_text())
        loops = [node for node in after.body if isinstance(node, ast.For) and isinstance(node.target, ast.Name) and node.target.id == 'field']
        self.assertEqual(len(loops), 1)
        fields = loops[0].iter.elts
        self.assertEqual(sum(isinstance(node, ast.Constant) and node.value == 'expected_source' for node in fields), 1)
        loops[0].iter.elts = [node for node in fields if node.value != 'expected_source']
        self.assertEqual(ast.dump(before), ast.dump(after))

    def test_actual_scoped_entry_dispatch_and_usage_are_bounded(self):
        with patch.object(collector, 'run', return_value=7) as launch, patch.object(custody, 'prepare') as prepare:
            self.assertEqual(collector.main([]), 7)
        launch.assert_called_once_with()
        prepare.assert_not_called()
        for module, arguments in ((collector, ['--expectations-only']), (collector, ['unknown']),
                                  (retry, ['--register', '--expectations-only', 'target/fresh.json'])):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                module.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        for module in (collector, retry):
            with patch.object(custody, 'prepare', return_value={'qualified': True}) as prepare, \
                    patch.object(collector, 'run') as launch, \
                    redirect_stdout(io.StringIO()):
                self.assertEqual(module.main(['--expectations-only', 'target/fresh.json']), 0)
                prepare.assert_called_once_with(ROOT, 'target/fresh.json')
                launch.assert_not_called()
            with redirect_stderr(io.StringIO()):
                self.assertEqual(module.main(['--expectations-only', 'docs/forbidden.json']), 1)


if __name__ == '__main__':
    unittest.main()
