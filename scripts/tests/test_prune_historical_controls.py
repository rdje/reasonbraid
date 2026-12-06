"""Source, retained-input and fresh-output controls for prune_historical_controls.py."""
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
import prune_historical_controls as controls


class PruneHistoricalControls(unittest.TestCase):
    def test_source_contract_keeps_complete_fault_body_and_adjudication_helpers(self):
        source = controls.source_contract()['original']
        original = controls.registries.GitSources(ROOT, source['revision']).read(controls.SELF).decode()
        current = (ROOT / controls.SELF).read_text()
        self.assertEqual(controls.control_contract(original, current)['original_main_statements'], 26)
        mutants = [
            current.replace("'quarantine_payload', 'quarantine_deleted'", "'quarantine_payload', 'missed_case'"),
            current.replace("reader['desired'](candidate)", 'pass'),
            current.replace("reader['unsafe_original'](row)", 'pass'),
            current.replace("raise AssertionError('missed copied protocol fault ' + label)", 'pass'),
            current.replace('return json.loads(v)', 'return None'),
            current.replace('return result\n\n\nSELF', 'return {}\n\n\nSELF'),
        ]
        for changed in mutants:
            self.assertNotEqual(changed, current)
            with self.assertRaises(ValueError):
                controls.control_contract(original, changed)
        # Adjudication loads these pure helpers through runpy; import must not execute controls.
        with patch.object(controls.registries, 'generate', side_effect=AssertionError('unexpected generation')):
            imported = runpy.run_path(str(ROOT / controls.SELF))
        self.assertIsNone(imported['reply']('None'))
        self.assertIsNone(imported['wait']('None'))
        self.assertEqual(imported['Parser']('Number(3)').parse(), 3)

    def test_missing_original_input_records_an_unqualified_receipt(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-missing-input-test-') as scratch:
            work = Path(scratch)
            master = {**controls.MASTER, 'path': (work / 'missing.json').relative_to(ROOT).as_posix()}
            destination = work / 'source.json'
            with patch.object(controls, 'MASTER', master), self.assertRaisesRegex(
                    ValueError, 'regular same-volume target registry required'):
                controls.prepare(destination.relative_to(ROOT))
            self.assertFalse(json.loads(destination.read_text())['qualified'])

    def test_cli_requires_fresh_destination_and_propagates_source_refusal(self):
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as missing:
            controls.main([])
        self.assertEqual(missing.exception.code, 2)
        with patch.object(controls, 'prepare', side_effect=ValueError('controlled refusal')), \
                redirect_stdout(io.StringIO()) as output, redirect_stderr(io.StringIO()) as error:
            self.assertEqual(controls.main(['--retained-controls', 'target/FRESH/source.json']), 1)
        self.assertEqual(output.getvalue(), '')
        self.assertIn('controlled refusal', error.getvalue())


class PruneHistoricalRetainedControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        for entry in (controls.MASTER, controls.READBACKS):
            try:
                (ROOT / entry['path']).lstat()
            except FileNotFoundError:
                continue
            break
        else:
            raise unittest.SkipTest('original prune proof and readbacks are absent')
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-retained-control-test-')
        try:
            cls.work = Path(cls.temporary.name)
            cls.receipt = controls.prepare((cls.work / 'source.json').relative_to(ROOT))
        except BaseException:
            cls.temporary.cleanup()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_actual_retained_states_faults_and_complete_custody(self):
        result = controls.verified(self.receipt)
        self.assertEqual(result['retained_prune_rows'], 4)
        self.assertEqual(result['desired_positives'], ['Live', 'FreshRetired'])
        self.assertEqual(result['qualified_unsafe_states'], ['QueuedRetired', 'EarlierAction'])
        self.assertEqual(len(result['copied_state_faults']), 12)
        self.assertEqual(len(result['synthetic_protocol_faults']), 6)
        self.assertEqual(len(self.receipt['source_inputs']), 16)
        files = controls.producer_files(self.receipt)
        self.assertEqual(len(files), 23)
        self.assertFalse(self.receipt['native_qualification'])
        for name, expected in files.items():
            self.assertEqual(controls.registries.pin((ROOT / name).read_bytes()), expected)

    def test_report_source_input_pair_outcome_and_self_faults_refuse(self):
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
        for field, value in (('returncode', False), ('copied_state_faults', []),
                             ('synthetic_protocol_faults', []), ('producer_sha256', '0' * 64)):
            bad = copy.deepcopy(self.receipt)
            bad['controls'][field] = value
            faults.append(bad)
        bad = copy.deepcopy(self.receipt)
        bad['controls']['extra'] = True
        faults.append(bad)
        for bad in faults:
            with self.assertRaises(ValueError):
                controls.verified(bad)

    def test_all_five_generated_outputs_refuse_changed_bytes_and_existing_paths(self):
        names = [self.receipt['receipt'], self.receipt['expected_source']['result']['path'],
                 self.receipt['expected_source']['receipt']]
        names.extend(entry['path'] for entry in self.receipt['outputs'].values())
        for name in names:
            path = ROOT / name
            before = path.read_bytes()
            try:
                path.write_bytes(before + b' ')
                with self.subTest(path=name), self.assertRaises(ValueError):
                    controls.verified(self.receipt)
            finally:
                path.write_bytes(before)
        path = ROOT / self.receipt['receipt']
        before = path.read_bytes()
        with self.assertRaises(ValueError):
            controls.prepare(self.receipt['receipt'])
        self.assertEqual(path.read_bytes(), before)
        with self.assertRaises(ValueError):
            controls.prepare(Path('docs/invalid-retained-controls.json'))

    def test_missing_retained_input_or_control_failure_never_qualifies(self):
        missing = dict(controls.READBACKS, path=(self.work / 'missing.json').relative_to(ROOT).as_posix())
        destination = self.work / 'missing-source.json'
        with patch.object(controls, 'READBACKS', missing), self.assertRaises(ValueError):
            controls.prepare(destination.relative_to(ROOT))
        self.assertFalse(json.loads(destination.read_text())['qualified'])
        destination = self.work / 'control-failure.json'
        with patch.object(controls, 'run_controls', side_effect=ValueError('controlled reader refusal')), \
                self.assertRaisesRegex(ValueError, 'controlled reader refusal'):
            controls.prepare(destination.relative_to(ROOT))
        failed = json.loads(destination.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])
        self.assertFalse(failed['native_qualification'])


if __name__ == '__main__':
    unittest.main()
