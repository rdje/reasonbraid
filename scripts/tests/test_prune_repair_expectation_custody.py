"""Controls for prune_repair_expectation_custody.py, prune_repair_prepare.py,
prune_repair_run_and_collect.py and prune_qualify_repair.py.
"""
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_repair_expectation_custody as custody
import prune_repair_prepare as preparer
import prune_qualify_repair as qualifier


class PruneRepairExpectationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-repair-custody-control-')
        try:
            cls.work = Path(cls.temporary.name)
            cls.receipt = custody.prepare(ROOT, (cls.work / 'source.json').relative_to(ROOT))
            cls.values = custody.verified(ROOT, cls.receipt)
            cls.files = custody.producer_files(ROOT, cls.receipt)
            cls.bank = {'expected_source': cls.receipt, 'producers': cls.files,
                        'expected_suites': [{'suite': 'administrative_effects',
                                            'named_results': cls.values['repaired']}]}
        except BaseException:
            cls.temporary.cleanup()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_real_source_pair_preserves_original_failures_and_repaired_population(self):
        self.assertEqual(custody.verify_bank(ROOT, self.bank), self.values)
        self.assertEqual(len(self.values['original']), 84)
        self.assertEqual(list(self.values['original'].values()).count('FAILED'), 2)
        self.assertEqual(len(self.values['repaired']), 87)
        self.assertEqual(set(self.values['repaired'].values()), {'ok'})
        self.assertEqual(len(self.receipt['producer_inputs']), 22)
        self.assertEqual(len(self.files), 27)
        self.assertFalse(self.receipt['native_qualification'])
        self.assertTrue(self.receipt['collector_source']['complete_original_module_ast'])
        for label, size in (('original', 6383), ('repaired', 6632)):
            source = self.receipt['registries'][label]
            self.assertEqual(source['result']['bytes'], size)
            self.assertFalse(source['native_qualification'])
        for name, expected in self.files.items():
            self.assertEqual(custody.registries.pin((ROOT / name).read_bytes()), expected)

    def test_outer_nested_source_and_collector_faults_refuse(self):
        faults = []
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('producer_inputs', {}), ('scope', 'other'), ('work', 'target/unrelated'),
                             ('receipt', 'target/missing-prune-custody.json'), ('collector_source', {})):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            faults.append(changed)
        for label in ('original', 'repaired'):
            for field in ('qualified', 'producer_inputs', 'source', 'profile'):
                changed = copy.deepcopy(self.receipt)
                changed['registries'][label][field] = None
                faults.append(changed)
        changed = copy.deepcopy(self.receipt)
        changed['unexpected'] = True
        faults.append(changed)
        for changed in faults:
            with self.assertRaises(ValueError):
                custody.verified(ROOT, changed)

    def test_every_generated_data_and_receipt_file_refuses_tampering(self):
        names = [self.receipt['receipt']]
        for source in self.receipt['registries'].values():
            names.extend((source['result']['path'], source['receipt']))
        for name in names:
            path = ROOT / name
            before = path.read_bytes()
            try:
                path.write_bytes(before + b' ')
                with self.subTest(path=name), self.assertRaises(ValueError):
                    custody.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(before)
        self.assertEqual(custody.verified(ROOT, self.receipt), self.values)

    def test_bank_requires_exact_suite_and_all_custody_pins(self):
        faults = [None, {}, {'expected_source': self.receipt, 'expected_suites': []}]
        changed = copy.deepcopy(self.bank)
        changed['expected_suites'][0]['named_results'].pop(next(iter(self.values['repaired'])))
        faults.append(changed)
        changed = copy.deepcopy(self.bank)
        changed['expected_suites'][0]['suite'] = 'other'
        faults.append(changed)
        for name in (custody.SOURCE_FILES[0], self.receipt['receipt'],
                     self.receipt['registries']['original']['receipt'],
                     self.receipt['registries']['repaired']['result']['path']):
            changed = copy.deepcopy(self.bank)
            del changed['producers'][name]
            faults.append(changed)
        changed = copy.deepcopy(self.bank)
        changed['producers'][self.receipt['receipt']]['sha256'] = '0' * 64
        faults.append(changed)
        for changed in faults:
            with self.assertRaises(ValueError):
                custody.verify_bank(ROOT, changed)

    def test_complete_collector_contract_refuses_guard_body_and_entry_mutations(self):
        report = self.receipt['collector_source']
        original = custody.registries.GitSources(ROOT, report['original']['revision']).read(custody.COLLECTOR).decode()
        current = (ROOT / custody.COLLECTOR).read_text()
        self.assertTrue(custody.collector_contract(original, current)['complete_original_module_ast'])
        mutants = [
            current.replace('expectations.verify_bank(ROOT, BANK)', 'pass'),
            current.replace('expectations.verify_bank(ROOT, BANK)', 'if False:\n    expectations.verify_bank(ROOT, BANK)'),
            current.replace("command = ['bash', 'scripts/run_pg_tests.sh',", "command = ['true',"),
            current.replace('raise SystemExit(code if code else (1 if error else 0))', 'raise SystemExit(0)'),
            current.replace('process = subprocess.Popen(command,', 'process = subprocess.Popen(["true"],'),
            current + '\nraise SystemExit(0)\n',
        ]
        for changed in mutants:
            self.assertNotEqual(changed, current)
            with self.assertRaises(ValueError):
                custody.collector_contract(original, changed)

    def test_qualifier_checks_custody_before_any_native_input_or_output(self):
        with patch.object(qualifier.expectations, 'verify_bank', side_effect=ValueError('controlled input refusal')), \
                patch.object(qualifier.runpy, 'run_path') as reader, \
                self.assertRaisesRegex(ValueError, 'controlled input refusal'):
            qualifier.qualify({}, {}, {})
        reader.assert_not_called()

    def test_bounded_cli_bypasses_native_build_and_modes_are_exclusive(self):
        with patch.object(preparer, 'expectations_only', return_value={'qualified': True}) as prepare, \
                patch.object(preparer, 'build') as build, redirect_stdout(io.StringIO()) as output:
            preparer.main(['--expectations-only', 'target/FRESH/source.json'])
            prepare.assert_called_once_with('target/FRESH/source.json')
            build.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        for other in ('--check-existing', '--source-only'):
            arguments = [other] if other == '--check-existing' else [other, 'target/FRESH/archive.json']
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                preparer.main([*arguments, '--expectations-only', 'target/FRESH/source.json'])
            self.assertEqual(refused.exception.code, 2)

    def test_existing_paths_and_failed_source_keep_outputs_intact_and_unqualified(self):
        path = ROOT / self.receipt['receipt']
        before = path.read_bytes()
        with self.assertRaises(ValueError):
            custody.prepare(ROOT, self.receipt['receipt'])
        self.assertEqual(path.read_bytes(), before)
        with self.assertRaises(ValueError):
            custody.prepare(ROOT, Path('docs/invalid-custody.json'))
        destination = self.work / 'failed.json'
        with patch.object(custody.registries, 'generate', side_effect=ValueError('controlled registry failure')), \
                self.assertRaisesRegex(ValueError, 'controlled registry failure'):
            custody.prepare(ROOT, destination.relative_to(ROOT))
        failed = json.loads(destination.read_text())
        self.assertFalse(failed['qualified'])
        self.assertFalse(failed['native_qualification'])
        self.assertEqual(failed['error'], 'controlled registry failure')


if __name__ == '__main__':
    unittest.main()
