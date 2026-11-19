"""Source/publication and preservation controls for prune_window_final.py."""
from copy import deepcopy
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
import prune_window_final as final


class PruneWindowFinalControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-final-controls-')
        cls.work = Path(cls.temporary.name)
        cls.output = cls.work / 'preflight.json'
        cls.receipt = final.source_only(cls.output.relative_to(ROOT))
        cls.publication = cls.receipt['publication']['publication']
        cls.frozen = final.observer_sources.load(ROOT)

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_actual_preflight_checks_real_publication_and_four_frozen_forms(self):
        receipt = self.receipt
        self.assertTrue(receipt['qualified'])
        self.assertFalse(receipt['native_final_join'])
        self.assertEqual(len(receipt['producer_inputs']), 14)
        source = receipt['publication']['archive_source']
        operations = source['source_reconstruction']['mechanics'] + source['executed_mechanics']
        operations += self.publication['public_git_operations']
        self.assertEqual([row['returncode'] for row in operations], [0] * 18)
        self.assertEqual(self.publication['published_archive']['bytes'], 7530)
        self.assertEqual(self.publication['executed_archive']['bytes'], 7532)
        self.assertEqual(sum(map(len, receipt['frozen_observers']['observers'].values())), 4)
        final.check_observers(receipt['frozen_observers'], self.frozen)
        saved = self.output.read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh final source'):
            final.source_only(self.output.relative_to(ROOT))
        self.assertEqual(self.output.read_bytes(), saved)

    def test_damaged_publication_metadata_and_archive_custody_refuse(self):
        for field, value in [('returncode', 1), ('candidate_payload_exact', False), ('removed_bytes', 1),
                             ('zero_based_context_positions', [7]), ('copied_faults', [])]:
            with self.subTest(field=field), self.assertRaises(AssertionError):
                report = deepcopy(self.publication)
                report[field] = value
                final.check_publication(report['published_archive'], report['executed_archive'], report)
        report = deepcopy(self.publication)
        report['public_git_operations'][0]['returncode'] = 1
        with self.assertRaises(AssertionError):
            final.check_publication(report['published_archive'], report['executed_archive'], report)
        for field, value in [('path', 'docs/legacy.patch'), ('bytes', 1), ('sha256', '0' * 64)]:
            with self.subTest(custody=field), self.assertRaises(ValueError):
                report = deepcopy(self.publication)
                report['published_archive'][field] = value
                final.check_publication(report['published_archive'], report['executed_archive'], report)

    def test_frozen_contract_metadata_images_and_links_refuse(self):
        for field, value in [('qualified', False), ('revision', '0' * 40), ('reader_state_prefix_exact', False),
                             ('authored_sources', {}), ('transformation_literals', {}), ('producer_inputs', {}),
                             ('copied_faults', []), ('observers', {})]:
            with self.subTest(field=field), self.assertRaises(AssertionError):
                receipt = deepcopy(self.receipt['frozen_observers'])
                receipt[field] = value
                final.check_observers(receipt, self.frozen)
        receipt = deepcopy(self.receipt['frozen_observers'])
        entry = receipt['observers']['v1'][final.observer_sources.READER]
        linked = self.work / 'linked-reader.py'
        linked.symlink_to(ROOT / entry['path'])
        entry['path'] = linked.relative_to(ROOT).as_posix()
        with self.assertRaisesRegex(ValueError, 'regular same-volume'):
            final.check_observers(receipt, self.frozen)
        entry['path'] = self.receipt['frozen_observers']['observers']['v2'][final.observer_sources.READER]['path']
        with self.assertRaisesRegex(ValueError, 'identity changed'):
            final.check_observers(receipt, self.frozen)

    def test_publication_backup_source_bytes_and_complete_extent_are_checked(self):
        work = self.work / 'publication-copies'
        work.mkdir()
        executed = self.publication['executed_archive']
        original = final.archive_source.archive_path(ROOT, executed).read_bytes()
        backup = work / 'archive_v1.patch'
        backup.write_bytes(original)
        source = self.receipt['publication']['archive_source']
        _, after = final.publisher.source_images(source)
        for name, body in after.items():
            path = work / 'public_replay' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(body)
        inputs = source['source_reconstruction']['after']
        final.check_publication_copies(work, executed, inputs)
        backup.write_bytes(b'changed executed copy')
        with self.assertRaisesRegex(ValueError, 'identity changed'):
            final.check_publication_copies(work, executed, inputs)
        backup.write_bytes(original)
        extra = work / 'public_replay/extra.rs'
        extra.write_bytes(b'extra source')
        with self.assertRaises(AssertionError):
            final.check_publication_copies(work, executed, inputs)
        extra.unlink()
        (work / 'public_replay' / final.archive_source.recipe.FIXTURE).write_bytes(b'changed candidate')
        with self.assertRaisesRegex(ValueError, 'identity changed'):
            final.check_publication_copies(work, executed, inputs)

    def test_frozen_inverse_requires_original_producer_and_retained_copy(self):
        out = self.work / 'inverse-only'
        copies = out / 'observer_revision'
        copies.mkdir(parents=True)
        for name, body in self.frozen['v1'].items():
            (copies / Path(name).name).write_bytes(body)
        actual = {'producers': {name: final.pin(body) for name, body in self.frozen['v1'].items()}}
        with patch.object(final, 'OUT', out):
            final.check_frozen_inverse(actual, self.frozen)
            changed = deepcopy(actual)
            changed['producers'][final.observer_sources.READER]['sha256'] = '0' * 64
            with self.assertRaises(AssertionError):
                final.check_frozen_inverse(changed, self.frozen)
            (copies / Path(final.observer_sources.CHECKPOINT).name).write_bytes(b'changed retained V1')
            with self.assertRaisesRegex(ValueError, 'identity changed'):
                final.check_frozen_inverse(actual, self.frozen)

    def test_outer_failure_stays_unqualified_after_successful_inner_controls(self):
        output = self.work / 'failed.json'
        with patch.object(final, 'check_observers', side_effect=ValueError('controlled final binding refusal')), \
                self.assertRaisesRegex(ValueError, 'controlled final binding refusal'):
            final.source_only(output.relative_to(ROOT))
        receipt = json.loads(output.read_text())
        self.assertFalse(receipt['qualified'])
        self.assertFalse(receipt['native_final_join'])
        self.assertTrue(receipt['publication']['qualified'])
        self.assertTrue(receipt['frozen_observers']['qualified'])
        self.assertEqual(receipt['error'], 'controlled final binding refusal')

    def test_existing_native_final_evidence_refuses_before_bank_read_or_execution(self):
        out = self.work / 'completed-final'
        out.mkdir()
        saved = out / 'final_verified.json'
        saved.write_bytes(b'preserved final evidence')
        with patch.object(final, 'OUT', out), patch.object(final.runpy, 'run_path') as execute, \
                redirect_stderr(io.StringIO()) as error:
            self.assertEqual(final.main([]), 1)
        self.assertIn('preserve existing final evidence', error.getvalue())
        execute.assert_not_called()
        self.assertEqual(saved.read_bytes(), b'preserved final evidence')
        self.assertEqual(list(out.iterdir()), [saved])
        absent = self.work / 'missing-native'
        with patch.object(final, 'OUT', absent), redirect_stderr(io.StringIO()) as error:
            self.assertEqual(final.main([]), 1)
        self.assertIn('existing native custody required', error.getvalue())
        self.assertFalse(absent.exists())

    def test_legacy_native_completion_closure_and_six_fault_guards_are_preserved(self):
        view = final.archive_source.recipe.driver
        original = view.GitSources(ROOT, view.resolve(ROOT, 'REASONBRAID-DOC-0302')).read(final.ART + 'prune_window_final.py').decode()
        current = Path(final.__file__).read_text()
        start, end = "    assert closed['returncode']", '\n\ndef '
        self.assertEqual(current.split(start, 1)[1].split(end, 1)[0], original.split(start, 1)[1].split(end, 1)[0])
        start, end = "    result = json.loads", '    # Reconstruct V1'
        # Population custody moves before remaining native-bank reads; the complete
        # completion/report join below that input stays byte-exact.
        self.assertEqual(current.split(start, 1)[1].split('    check_frozen_inverse', 1)[0],
                         original.split(start, 1)[1].split(end, 1)[0])
        start, end = '    faults = []', '    report = dict('
        self.assertEqual(current.split(start, 1)[1].split(end, 1)[0], original.split(start, 1)[1].split(end, 1)[0])

    def test_cli_modes_are_separate_and_missing_output_is_usage_two(self):
        with patch.object(final, 'source_only', return_value={'qualified': True, 'native_final_join': False}) as source, \
                patch.object(final, 'legacy_main') as legacy, redirect_stdout(io.StringIO()) as output:
            self.assertEqual(final.main(['--source-only', 'target/fresh.json']), 0)
            source.assert_called_once_with('target/fresh.json')
            legacy.assert_not_called()
            self.assertFalse(json.loads(output.getvalue())['native_final_join'])
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            final.main(['--source-only'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
