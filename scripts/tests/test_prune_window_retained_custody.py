"""Source, retained-input and fresh-output controls for prune_window_readbacks.py."""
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
import prune_window_retained_custody as custody


class PruneWindowSourceControls(unittest.TestCase):
    def test_complete_source_contract_rejects_predicate_fault_body_and_entry_changes(self):
        frozen = custody.observers.load(ROOT)
        original = frozen['v2'][custody.observers.READER].decode()
        current = (ROOT / custody.observers.READER).read_text()
        contract = custody.control_contract(original, current)
        self.assertEqual(len(contract['predicates']), 7)
        self.assertEqual(custody.registries.pin(original.encode()), {
            'bytes': 12790, 'sha256': '5f95e9e59a141bf90ccece819c369d7429be77d4f5f80d988917d9691f8a1f81'})
        mutants = [
            current.replace('assert results == expected', 'assert True'),
            current.replace('for row in rows: state(row)', 'for row in rows: pass'),
            current.replace("raise AssertionError('missed native diagnostic fault ' + label)", 'pass'),
            current.replace("'date_caller_attribution'", "'missing_date_fault'"),
            current.replace('return report', 'return {}'),
            current.replace('    legacy_main()\n', '    return 0\n'),
            current.replace('custody.prepare(args.retained_controls)', 'legacy_main()'),
            current + '\nnative = lambda *args: {}\n',
            current + '\ndef completed(*args): return {}\n',
            current.replace('def state(row):', '@unknown\ndef state(row):'),
            current.replace("    assert case in CASES", "    assert  case in CASES"),
            'invalid python !',
        ]
        for changed in mutants:
            self.assertNotEqual(changed, current)
            with self.subTest(change=changed[-60:]), self.assertRaises(ValueError):
                custody.control_contract(original, changed)
        with patch.object(custody, 'prepare', side_effect=AssertionError('unexpected controls')):
            imported = runpy.run_path(str(ROOT / custody.observers.READER))
        self.assertTrue(callable(imported['completed']))

    def test_cli_preserves_dispatch(self):
        with patch.object(custody.reader, 'legacy_main') as legacy:
            self.assertEqual(custody.reader.main([]), 0)
        legacy.assert_called_once_with()
        with patch.object(custody.reader, 'legacy_main', side_effect=AssertionError('unexpected historical reader')), \
                patch.object(custody, 'prepare', side_effect=ValueError('controlled refusal')), \
                redirect_stdout(io.StringIO()) as output, redirect_stderr(io.StringIO()) as error:
            self.assertEqual(custody.reader.main(['--retained-controls', 'target/FRESH/source.json']), 1)
        self.assertEqual(output.getvalue(), '')
        self.assertIn('controlled refusal', error.getvalue())
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as usage:
            custody.reader.main(['--retained-controls'])
        self.assertEqual(usage.exception.code, 2)


class PruneWindowRetainedCustody(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        try:
            (ROOT / 'target/peer_prune_window_r0758').lstat()
        except FileNotFoundError:
            raise unittest.SkipTest('original prune window evidence is absent') from None
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='window-retained-test-')
        try:
            cls.work = Path(cls.temporary.name)
            cls.receipt = custody.prepare((cls.work / 'source.json').relative_to(ROOT))
        except BaseException:
            cls.temporary.cleanup()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_actual_seven_states_fifteen_faults_and_complete_custody(self):
        report = custody.verified(self.receipt)
        self.assertEqual(report['cases'], custody.reader.CASES)
        self.assertEqual(len(report['backends']), 7)
        self.assertEqual(report['summary'], ['FAILED', '16', '3', '0', '0', '0'])
        self.assertEqual(len(report['copied_faults']), 15)
        self.assertEqual(report['copied_faults'], self.receipt['source_contract']['copied_faults'])
        self.assertEqual(report['consumed_exit'], 101)
        self.assertEqual(len(self.receipt['source_inputs']), 16)
        self.assertEqual(len(self.receipt['retained_inputs']), 4)
        files = custody.producer_files(self.receipt)
        self.assertEqual(len(files), 24)
        self.assertFalse(self.receipt['native_qualification'])
        expected = custody.registries.verified(ROOT, self.receipt['expected_source'], 'window-original')
        self.assertEqual(len(expected), 19)
        self.assertEqual([name for name, value in expected.items() if value == 'FAILED'],
                         list(custody.registries.PROFILES['window-original']['failures']))
        for name, fingerprint in files.items():
            self.assertEqual(custody.registries.pin((ROOT / name).read_bytes()), fingerprint)

    def test_receipt_source_map_report_and_self_faults_refuse(self):
        faults = []
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('source_inputs', {}), ('retained_inputs', {}), ('source_contract', {}),
                             ('scope', 'other'), ('work', 'target/other'), ('receipt', 'target/missing.json')):
            bad = copy.deepcopy(self.receipt)
            bad[field] = value
            faults.append(bad)
        for field in ('qualified', 'source', 'producer_inputs', 'profile'):
            bad = copy.deepcopy(self.receipt)
            bad['expected_source'][field] = None
            faults.append(bad)
        bad = copy.deepcopy(self.receipt)
        bad['extra'] = True
        faults.append(bad)
        for bad in faults:
            with self.assertRaises(ValueError):
                custody.verified(bad)
        report_path = ROOT / self.receipt['report']['path']
        before = report_path.read_bytes()
        try:
            for field, value in (('returncode', False), ('copied_faults', []),
                                 ('consumed_exit', 0), ('summary', []), ('cases', [])):
                report = json.loads(before)
                report[field] = value
                report_path.write_text(json.dumps(report, indent=2) + '\n')
                bad = copy.deepcopy(self.receipt)
                bad['report'].update(custody.registries.pin(report_path.read_bytes()))
                with self.subTest(field=field), self.assertRaisesRegex(ValueError, 'complete original window report'):
                    custody.verified(bad)
        finally:
            report_path.write_bytes(before)

    def test_all_generated_outputs_refuse_changes_links_and_existing_destinations(self):
        names = [self.receipt['receipt'], self.receipt['expected_source']['result']['path'],
                 self.receipt['expected_source']['receipt'], self.receipt['report']['path']]
        for name in names:
            path = ROOT / name
            before = path.read_bytes()
            try:
                path.write_bytes(before + b' ')
                with self.subTest(path=name), self.assertRaises(ValueError):
                    custody.verified(self.receipt)
            finally:
                path.write_bytes(before)
        with self.assertRaises(ValueError):
            custody.prepare(self.receipt['receipt'])
        with self.assertRaises(ValueError):
            custody.prepare('docs/invalid-window-controls.json')
        linked = self.work / 'linked.json'
        linked.symlink_to(ROOT / self.receipt['report']['path'])
        bad = copy.deepcopy(self.receipt)
        bad['report']['path'] = linked.relative_to(ROOT).as_posix()
        with self.assertRaises(ValueError):
            custody.verified(bad)

    def test_all_retained_input_identities_and_partial_failure_remain_unqualified(self):
        for name in custody.RETAINED:
            bad = copy.deepcopy(custody.RETAINED)
            bad[name]['sha256'] = '0' * 64
            destination = self.work / (name.replace('.', '-') + '-failure.json')
            with patch.object(custody, 'RETAINED', bad), self.assertRaises(ValueError):
                custody.prepare(destination.relative_to(ROOT))
            self.assertFalse(json.loads(destination.read_text())['qualified'])
        destination = self.work / 'control-failure.json'
        with patch.object(custody, 'run_controls', side_effect=ValueError('controlled reader refusal')), \
                self.assertRaisesRegex(ValueError, 'controlled reader refusal'):
            custody.prepare(destination.relative_to(ROOT))
        failed = json.loads(destination.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])
        self.assertFalse(failed['native_qualification'])

    def test_late_producer_drift_cannot_qualify(self):
        destination = self.work / 'late-producer.json'
        before = custody.source_inputs()
        with patch.object(custody, 'source_inputs', side_effect=[before, before, {}]), \
                self.assertRaisesRegex(ValueError, 'sources or inputs changed'):
            custody.prepare(destination.relative_to(ROOT))
        self.assertFalse(json.loads(destination.read_text())['qualified'])


if __name__ == '__main__':
    unittest.main()
