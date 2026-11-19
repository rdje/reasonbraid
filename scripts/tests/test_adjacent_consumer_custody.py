"""Controls for downstream adjacent preparers, collectors and qualifiers.

Explicit synthetic prior metadata never establishes a native outcome. Full
preparation/reconsumption is not completed; native entries only test refusals.
"""
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjacent_selection_source as source
import prune_window_confirmation_pg_prepare as window
import adjudication_adjacent_prepare as adjudication
import prune_window_confirmation_pg_verify as window_reader
import adjudication_adjacent_verify as adjudication_reader
import test_prune_adjacent_expected_sources as fixtures


class AdjacentConsumerCustody(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.AdjacentExpectedSourceControls.setUpClass()
        cls.fixture = fixtures.AdjacentExpectedSourceControls
        cls.work = cls.fixture.work
        try:
            cls.receipt = source.prepare(ROOT, (cls.work / 'consumers.json').relative_to(ROOT), cls.fixture.receipt)
            cls.bank = {'selection_source': cls.receipt, 'expected_suites': cls.receipt['expected_suites'],
                'producers': source.producer_files(ROOT, cls.receipt)}
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def test_four_complete_source_bridges_and_exact_adjudication_scope_inverses(self):
        self.assertEqual(self.receipt['format_version'], 2)
        self.assertEqual(len(self.receipt['source_inputs']), 20)
        self.assertEqual(len(self.bank['producers']), 32)
        self.assertEqual(source.verify_bank(ROOT, self.bank), self.bank['expected_suites'])
        contracts = self.receipt['source_contracts']
        self.assertEqual(set(contracts), {name for _, name, _ in source.NATIVE_SOURCES})
        for _, name, entry in source.NATIVE_SOURCES:
            self.assertEqual(contracts[name]['bridge']['guards'], 1)
            self.assertEqual(contracts[name]['bridge']['guard_scope'], entry or 'module')
            if entry is None:
                self.assertEqual(contracts[name]['bridge']['guarded_statements'], 18)
        self.assertEqual(adjudication.copied_sources(), ['run_scope_inverse', 'close_scope_inverse', 'completed_controls_exact'])
        path = ROOT / 'docs/tasks/artifacts/peer-collab/adjudication_adjacent_run.py'
        actual = Path.read_text
        def changed(candidate, *arguments, **options):
            text = actual(candidate, *arguments, **options)
            return text + '\n# changed scope copy\n' if candidate == path else text
        with patch.object(Path, 'read_text', changed), self.assertRaises(AssertionError):
            adjudication.copied_sources()

    def test_whole_module_body_declaration_import_entry_and_guard_faults_refuse(self):
        views = {}
        for unit, name, entry in source.NATIVE_SOURCES:
            if unit not in views:
                views[unit] = source.plans.registry.GitSources(ROOT, source.plans.registry.resolve(ROOT, unit))
            original = views[unit].read(name).decode()
            current = (ROOT / name).read_text()
            bank, indent = ('BANK', '') if entry is None else ('bank', '    ')
            line = indent + f'selection.verify_bank(ROOT, {bank})\n'
            faults = [current.replace(line, '', 1), current.replace(line, line + line, 1),
                current.replace(line, '', 1).replace('import hashlib\n', line + 'import hashlib\n', 1),
                current.replace('import adjacent_selection_source as selection', 'import os as selection', 1),
                current + '\nimport os as selection\n',
                current.replace('import time\n' if entry is None else 'import re\n', '', 1),
                current.replace('def pin(', '@altered\ndef pin(', 1),
                current + f'\n{bank} = {{}}\n', current + '\nraise SystemExit(0)\n']
            if entry is None:
                faults += [current.replace('code = process.wait()', 'code = 0', 1),
                    current.replace("BANK['historical_producers']", "BANK['inputs']", 1),
                    current.replace("streams[path.name] = path.open('rb')", "streams[path.name] = path.open('wb')", 1)]
            else:
                faults += [current.replace('if missing:', 'if False:', 1),
                    current.replace('return parsed', 'return []', 1),
                    current.replace('def main():', 'def main(unchecked=True):', 1),
                    current + '\nasync def main():\n    pass\n']
            for changed in faults:
                self.assertNotEqual(changed, current)
                with self.subTest(source=name), self.assertRaises(ValueError):
                    source.bridge_contract(original, changed, entry)
            with self.assertRaises(ValueError): source.bridge_contract(original, 'not Python !', entry)

    def test_native_collectors_refuse_bad_custody_before_environment_or_before_runs(self):
        faults = [{}]
        for field, value in (('selection_source', {}), ('expected_suites', []), ('producers', {})):
            bank = copy.deepcopy(self.bank)
            bank[field] = value
            faults.append(bank)
        actual_read, actual_launch = Path.read_text, source.subprocess.Popen
        for _, name, entry in source.NATIVE_SOURCES:
            if entry is not None: continue
            for bank in faults:
                reads, launches = [], []
                def read(path, *arguments, **options):
                    reads.append(path.name)
                    if path.name in ('inputs.json', 'inputs_qualified.json'): return json.dumps(bank)
                    self.assertNotEqual(path.name, 'before_runs.json')
                    return actual_read(path, *arguments, **options)
                def launch(command, *arguments, **options):
                    if command[0] != 'git':
                        launches.append(command)
                        raise AssertionError('native launch must not start')
                    return actual_launch(command, *arguments, **options)
                with patch.object(Path, 'read_text', read), patch.object(source.subprocess, 'Popen', side_effect=launch), \
                        self.assertRaises(ValueError):
                    runpy.run_path(str(ROOT / name))
                self.assertNotIn('before_runs.json', reads)
                self.assertEqual(launches, [])

    def test_qualifiers_and_full_preparers_refuse_before_old_evidence_or_new_writes(self):
        for index, reader in enumerate((window_reader, adjudication_reader)):
            directory = self.work / f'blocked-qualification-{index}'
            (directory / 'native').mkdir(parents=True)
            for name in ('inputs.json', 'pg_tool_result.json', 'native/result.json', 'native/pg.log'):
                (directory / name).write_text('{}')
            with patch.object(reader, 'OUT', directory), patch.object(sys, 'argv', ['qualifier']), \
                    patch.object(source.subprocess, 'Popen') as launch, self.assertRaises(ValueError):
                reader.main()
            launch.assert_not_called()
            self.assertEqual({path.name for path in directory.iterdir()}, {'inputs.json', 'pg_tool_result.json', 'native'})
        for module in (window, adjudication):
            with patch.object(module, 'git', return_value=b'wrong-base\n'), \
                    patch.object(source, 'prepare') as prepare, self.assertRaises(AssertionError):
                module.prepare_full_bank()
            prepare.assert_not_called()
            with patch.object(module, 'git', return_value=(module.BASE + '\n').encode()), \
                    patch.object(module, 'OUT', self.work), patch.object(source, 'prepare') as prepare, \
                    self.assertRaises(AssertionError):
                module.prepare_full_bank()
            prepare.assert_not_called()

    def test_repair_reconsumption_requires_independent_rust_custody(self):
        bank = {'controlled': 'not native proof'}
        verify = Mock()
        custody = Mock(side_effect=ValueError('controlled missing Rust custody'))
        with patch.object(adjudication.runpy, 'run_path', return_value={'verify': verify, 'custody': custody}), \
                patch.object(adjudication, 'read', return_value=bank) as read, \
                self.assertRaisesRegex(ValueError, 'missing Rust custody'):
            adjudication.repair_evidence()
        verify.assert_called_once_with(bank)
        custody.assert_called_once_with(bank)
        read.assert_called_once_with(adjudication.REPAIR / 'rust/inputs.json')

    def test_bounded_preparers_use_only_git_without_old_banks_or_full_callbacks(self):
        actual_launch, actual_text, actual_bytes = source.subprocess.Popen, Path.read_text, Path.read_bytes
        def launch(command, *arguments, **options):
            self.assertEqual(command[0], 'git')
            return actual_launch(command, *arguments, **options)
        def text(path, *arguments, **options):
            self.assertNotIn(path.name, ('inputs.json', 'inputs_qualified.json', 'final_verified.json'))
            return actual_text(path, *arguments, **options)
        def binary(path, *arguments, **options):
            self.assertNotIn(path.name, ('inputs.json', 'inputs_qualified.json', 'final_verified.json'))
            return actual_bytes(path, *arguments, **options)
        for index, module in enumerate((window, adjudication)):
            output = (self.work / f'bounded-{index}.json').relative_to(ROOT).as_posix()
            with patch.object(source.subprocess, 'Popen', side_effect=launch), \
                    patch.object(Path, 'read_text', text), patch.object(Path, 'read_bytes', binary), \
                    patch.object(module, 'prepare_full_bank') as full, redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(module.main(['--expectations-only', output]), 0)
            full.assert_not_called()
            receipt = json.loads(stdout.getvalue())
            self.assertEqual(receipt, json.loads((ROOT / output).read_text()))
            self.assertEqual(source.verified(ROOT, receipt), self.bank['expected_suites'])
            with redirect_stderr(io.StringIO()):
                self.assertEqual(module.main(['--expectations-only', output]), 1)
                self.assertEqual(module.main(['--expectations-only', 'docs/forbidden.json']), 1)
                with self.assertRaises(SystemExit) as refused: module.main(['--unknown'])
            self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            adjudication.main(['--source-only', 'target/unused.json', '--expectations-only', 'target/unused2.json'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
