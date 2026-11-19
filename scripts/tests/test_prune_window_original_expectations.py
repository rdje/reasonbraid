"""Source and pre-native custody controls for prune_window_original_expectations.py."""
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_original_expectations as expectations
import prune_window_checkpoint as checkpoint


class OriginalWindowExpectations(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='window-expectations-test-')
        try:
            cls.work = Path(cls.temporary.name)
            cls.receipt = expectations.prepare(ROOT, (cls.work / 'source.json').relative_to(ROOT))
            cls.values = expectations.verified(ROOT, cls.receipt)
        except BaseException:
            cls.temporary.cleanup()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def bank(self):
        # Controlled metadata only: these placeholders never establish runtime
        # input identities. The original collector still checks every real pin.
        return {'expected_source': self.receipt,
                'expected_suites': [{'suite': 'node_inbox', 'named_results': self.values}],
                'producers': expectations.producer_files(ROOT, self.receipt),
                'inputs': {'controlled-runtime': {'bytes': 1, 'sha256': '0' * 64}},
                'historical_producers': {'controlled-history': {'bytes': 1, 'sha256': '0' * 64}}}

    def test_actual_source_pair_complete_bridges_and_typed_bank_binding(self):
        self.assertEqual(len(self.values), 19)
        self.assertEqual(len(self.receipt['producer_inputs']), 19)
        self.assertEqual(len(expectations.producer_files(ROOT, self.receipt)), 22)
        self.assertEqual(expectations.verify_bank(ROOT, self.bank()), self.values)
        self.assertFalse(self.receipt['native_qualification'])
        self.assertEqual([name for name, value in self.values.items() if value == 'FAILED'],
                         list(expectations.registries.PROFILES['window-original']['failures']))
        self.assertTrue(self.receipt['source_contract']['collector']['complete_original_module_ast'])
        self.assertTrue(self.receipt['source_contract']['checkpoint']['complete_original_module_ast'])
        self.assertEqual(len(self.receipt['source_contract']['reader']['copied_faults']), 15)

    def test_whole_collector_and_checkpoint_bridges_refuse_native_or_entry_drift(self):
        for label, path, check in (('collector', expectations.COLLECTOR, expectations.collector_contract),
                                   ('checkpoint', expectations.CHECKPOINT, expectations.checkpoint_contract)):
            source = self.receipt['source_contract'][label]['original']
            original = expectations.registries.GitSources(ROOT, source['revision']).read(path).decode()
            current = (ROOT / path).read_text()
            check(original, current)
            if label == 'collector':
                mutants = [
                    current.replace('expectations.verify_bank(ROOT, BANK)\n', ''),
                    current.replace('expectations.verify_bank(ROOT, BANK)', 'pass'),
                    current.replace('code = process.wait()', 'code = 0'),
                    current.replace("RB_DEMO='0'", "RB_DEMO='1'"),
                    current.replace('import time\n', 'import time\nimport time\n'),
                    current.replace('expectations.verify_bank(ROOT, BANK)\n', '')
                           + '\nexpectations.verify_bank(ROOT, BANK)\n',
                    current.replace('raise SystemExit(code if code else (1 if error else 0))', 'raise SystemExit(0)'),
                ]
            else:
                mutants = [
                    current.replace('    expectations.verify_bank(ROOT, bank)\n', ''),
                    current.replace("assert len(inputs) == 519", 'assert True'),
                    current.replace("assert not (OUT / 'inputs.json').exists()", 'assert True'),
                    current.replace("    return commands[args.command]() or 0", '    return 0'),
                    current.replace('else expectations.prepare(ROOT, args.expectations_only)', 'else seal()'),
                    current.replace("('apply', '--reverse', '--check')", "('apply', '--check')"),
                    current + '\nrestore = lambda: None\n',
                ]
            for changed in [*mutants, 'invalid python !']:
                self.assertNotEqual(changed, current)
                with self.subTest(label=label), self.assertRaises(ValueError):
                    check(original, changed)

    def test_receipt_source_contract_population_and_producer_faults_refuse(self):
        faults = []
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('scope', 'other'), ('producer_inputs', {}), ('source_contract', {}),
                             ('work', 'target/elsewhere'), ('receipt', 'target/missing-source.json')):
            bad = copy.deepcopy(self.receipt)
            bad[field] = value
            faults.append(bad)
        for field in ('source', 'producer_inputs', 'profile', 'qualified'):
            bad = copy.deepcopy(self.receipt)
            bad['expected_source'][field] = None
            faults.append(bad)
        bad = copy.deepcopy(self.receipt)
        bad['source_contract']['collector']['immediate_bank_guards'] = True
        faults.append(bad)
        for bad in faults:
            with self.assertRaises(ValueError):
                expectations.verified(ROOT, bad)
        bank = self.bank()
        for field, value in (('expected_source', None), ('expected_suites', []),
                             ('expected_suites', [{'suite': 'node_inbox'}]), ('producers', {}),
                             ('inputs', {}), ('historical_producers', [])):
            with self.subTest(field=field), self.assertRaises(ValueError):
                expectations.verify_bank(ROOT, dict(bank, **{field: value}))
        for field in ('inputs', 'historical_producers', 'producers'):
            for value in (None, [], {}):
                with self.assertRaises(ValueError):
                    expectations.verify_bank(ROOT, dict(bank, **{field: value}))
        bad = copy.deepcopy(bank)
        bad['expected_suites'][0]['named_results']['prune_window::e_duration_overflow'] = 'ok'
        with self.assertRaises(ValueError):
            expectations.verify_bank(ROOT, bad)
        bad = copy.deepcopy(bank)
        bad['producers'].pop(expectations.COLLECTOR)
        with self.assertRaises(ValueError):
            expectations.verify_bank(ROOT, bad)

    def test_all_three_outputs_and_existing_destinations_refuse(self):
        for name in (self.receipt['receipt'], self.receipt['expected_source']['receipt'],
                     self.receipt['expected_source']['result']['path']):
            path = ROOT / name
            before = path.read_bytes()
            try:
                path.write_bytes(before + b' ')
                with self.subTest(path=name), self.assertRaises(ValueError):
                    expectations.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(before)
        with self.assertRaises(ValueError):
            expectations.prepare(ROOT, self.receipt['receipt'])
        with self.assertRaises(ValueError):
            expectations.prepare(ROOT, 'docs/invalid-original-window.json')

    def test_old_native_banks_refuse_before_reader_restore_setup_or_writes(self):
        output = self.work / 'old-bank'
        output.mkdir()
        (output / 'inputs.json').write_text('{}\n')
        with patch.object(checkpoint, 'OUT', output), patch.object(checkpoint, 'check_current') as check, \
                self.assertRaisesRegex(ValueError, 'qualified original-window'):
            checkpoint.restore()
        check.assert_not_called()
        with patch.object(expectations.retained.reader, 'OUT', output), \
                patch.object(expectations.retained.reader, 'run_controls') as controls, \
                self.assertRaisesRegex(ValueError, 'qualified original-window'):
            expectations.retained.reader.legacy_main()
        controls.assert_not_called()
        with patch.object(checkpoint, 'OUT', output), patch.object(checkpoint, 'original') as original, \
                patch.object(expectations, 'prepare') as prepare, \
                self.assertRaisesRegex(AssertionError, 'preserve existing native bank'):
            checkpoint.seal()
        original.assert_not_called()
        prepare.assert_not_called()
        read_text = Path.read_text
        def read(path, *args, **kwargs):
            if path == ROOT / 'target/peer_prune_window_r0758/original/inputs.json':
                return '{}'
            if path.name == 'before_runs.json':
                raise AssertionError('read setup before checking source custody')
            return read_text(path, *args, **kwargs)
        with patch.object(Path, 'read_text', read), self.assertRaisesRegex(ValueError, 'qualified original-window'):
            runpy.run_path(str(ROOT / expectations.COLLECTOR))
        self.assertEqual(sorted(path.name for path in output.iterdir()), ['inputs.json'])

    def test_partial_or_late_failure_cannot_qualify_and_modes_stay_separate(self):
        destination = self.work / 'late-source.json'
        before = expectations.producer_inputs(ROOT)
        with patch.object(expectations, 'producer_inputs', side_effect=[before, before, {}]), \
                self.assertRaisesRegex(ValueError, 'producers changed'):
            expectations.prepare(ROOT, destination.relative_to(ROOT))
        failed = json.loads(destination.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])
        with patch.object(checkpoint, 'seal', side_effect=AssertionError('unexpected native seal')), \
                patch.object(expectations, 'prepare', return_value={'qualified': True}) as prepare, \
                redirect_stdout(io.StringIO()):
            self.assertEqual(checkpoint.main(['--expectations-only', 'target/FRESH/source.json']), 0)
        prepare.assert_called_once_with(ROOT, 'target/FRESH/source.json')
        for arguments in (['--expectations-only'], ['seal', '--expectations-only', 'target/fresh.json'],
                          ['--expectations-only', 'target/a.json', '--source-only', 'target/b.json']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as usage:
                checkpoint.main(arguments)
            self.assertEqual(usage.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
