"""Archive-free adjudication_baseline.py / adjudication_seal.py source controls."""
import copy
import io
import json
from contextlib import redirect_stderr
from pathlib import Path
import sys
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjudication_baseline as baseline
import adjudication_seal as seal
import adjudication_projection as projection
import admin_node_projection as preparation
import admin_node_recipe
import adjudication_baseline_outputs as outputs


class AdjudicationSourcePreparationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = admin_node_recipe.original_controls(ROOT)

    def test_four_original_orders_and_only_stored_adjudication_remain(self):
        candidate, report = projection.project(self.original.decode())
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertEqual(len(report['common_helpers']), 17)
        for number, suffix in enumerate(('live', 'fresh_retired', 'queued_retired', 'earlier_action'), 1):
            self.assertIn(f'async fn case_7_{number}_adjudicate_{suffix}()', candidate)
        self.assertIn('"verdict":"failed_known"', candidate)
        self.assertIn('ADMIN_ADJUDICATION_JSON', candidate)
        self.assertIn('assert!(new["closed_at"].is_null());', candidate)
        self.assertNotIn('Verb::', candidate)
        self.assertNotIn('original_reservation', candidate)

    def test_frozen_lexer_uses_logical_epoch_and_refuses_changed_complete_source(self):
        revision = outputs.recipe.driver.resolve(ROOT, outputs.recipe.CONFIGURATION['base_unit'])
        raw = outputs.recipe.driver.GitSources(ROOT, revision).read(projection.LEXER)
        moved = 'a' * 40
        view = Mock()
        view.read.return_value = raw
        with patch.object(projection, 'resolve', return_value=moved) as resolve, \
                patch.object(projection, 'GitSources', return_value=view) as sources:
            self.assertEqual(projection.lexer_source(), raw)
            resolve.assert_called_once_with(ROOT, outputs.recipe.CONFIGURATION['base_unit'])
            sources.assert_called_once_with(ROOT, moved)
            view.read.assert_called_once_with(projection.LEXER)
        view.read.return_value = raw + b'\n'
        with patch.object(projection, 'resolve', return_value=moved), \
                patch.object(projection, 'GitSources', return_value=view), \
                self.assertRaisesRegex(ValueError, 'complete frozen lexer identity'):
            projection.lexer_source()
        with patch.object(projection, 'resolve', side_effect=ValueError('absent epoch')), \
                patch.object(projection, 'GitSources') as sources, \
                self.assertRaisesRegex(ValueError, 'absent epoch'):
            projection.lexer_source()
        sources.assert_not_called()

    def test_source_entry_point_uses_the_real_projector_and_bad_usage_refuses(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-output-control-') as name:
            destination = Path(name) / 'source.json'
            receipt = baseline.source_only(destination.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['formatted'], {'bytes': 23758,
                'sha256': 'f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c'})
            written = receipt['outputs']
            archive = outputs.archive_path(ROOT, written['archive'])
            self.assertEqual(baseline.archive_path({'archive': written['archive']}), archive)
            self.assertEqual(seal.helpers['archive_path']({'archive': written['archive']}), archive)
            self.assertEqual(written['archive']['bytes'], 25267)
            self.assertEqual(written['archive']['sha256'],
                'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0')
            self.assertTrue(archive.is_relative_to(ROOT / 'target'))
            self.assertEqual(written['native_diff']['returncode'], 1)
            self.assertEqual(json.loads((ROOT / written['native_receipt']['path']).read_text()), written['native_diff'])
            self.assertEqual(len(receipt['expected']), 91)
            self.assertEqual(list(receipt['expected'].values()).count('FAILED'), 2)
            source = receipt['predecessor_source']
            self.assertEqual(source['profile'], 'prune-repaired')
            self.assertFalse(source['native_qualification'])
            self.assertEqual(receipt['producer_inputs'], outputs.producer_inputs(ROOT, source))
            record = {'predecessor_source': source, 'producers': receipt['producer_inputs']}
            self.assertEqual(len(outputs.verify_predecessor(ROOT, record)), 87)
            with self.assertRaises(ValueError):
                outputs.verify_bank(ROOT, record)
            bank = dict(record, expected_suites=[{'suite': 'administrative_effects',
                                                'named_results': receipt['expected']}])
            self.assertEqual(outputs.verify_bank(ROOT, bank), receipt['expected'])
            self.assertEqual(len(receipt['output_mechanics']), 6)
            self.assertTrue(all(step['returncode'] == 0 for step in receipt['output_mechanics']))
            before = outputs.source_image(ROOT, written, 'before', baseline.MAIN).read_bytes()
            after = outputs.source_image(ROOT, written, 'after', baseline.MAIN).read_bytes()
            fixture = outputs.source_image(ROOT, written, 'after', baseline.MODULE).read_bytes()
            self.assertEqual(after, before + baseline.APPEND)
            self.assertEqual(outputs.identity(fixture), receipt['formatted'])
            raw = destination.read_bytes()
            with self.assertRaises(ValueError):
                baseline.source_only(destination.relative_to(ROOT))
            self.assertEqual(destination.read_bytes(), raw)
        for arguments in ([], ['unknown'], ['--source-only'], ['run', 'extra']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()) as error:
                self.assertEqual(baseline.main(arguments), 2)
                self.assertIn('usage:', error.getvalue())
        with patch.object(preparation, 'run_cli', return_value=0) as call:
            self.assertEqual(baseline.main(['--source-only', 'target/FRESH/source.json']), 0)
            call.assert_called_once_with(baseline.source_only, 'target/FRESH/source.json')

    def test_writer_and_archive_reader_refuse_source_paths_stale_outputs_and_wrong_identity(self):
        with self.assertRaises(ValueError):
            outputs.write_outputs(ROOT, Path('docs/baseline.patch'), b'', b'')
        with self.assertRaises(ValueError):
            outputs.expected_results({}, b'')
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-custody-control-') as name:
            path = Path(name) / 'baseline.patch'
            path.write_bytes(b'existing')
            with self.assertRaises(ValueError):
                outputs.write_outputs(ROOT, path.relative_to(ROOT), b'', b'')
            self.assertEqual(path.read_bytes(), b'existing')
            entry = outputs.pin_file(ROOT, path)
            self.assertEqual(outputs.archive_path(ROOT, entry), path)
            changed = dict(entry, bytes=entry['bytes'] + 1)
            with self.assertRaisesRegex(ValueError, 'identity changed'):
                outputs.archive_path(ROOT, changed)
            with self.assertRaises(ValueError):
                outputs.archive_path(ROOT, dict(entry, path='docs/baseline.patch'))
            linked = Path(name) / 'linked.patch'
            linked.symlink_to(path)
            with self.assertRaises(ValueError):
                outputs.archive_path(ROOT, dict(entry, path=linked.relative_to(ROOT).as_posix()))
            with self.assertRaises(ValueError):
                outputs.source_image(ROOT, {'source_trees': {'before': 'docs'}}, 'before', 'README.md')

    def test_failed_writer_cannot_qualify_after_successful_projection(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-writer-failure-') as name:
            output = Path(name) / 'failure.json'
            with patch.object(outputs, 'write_outputs', side_effect=ValueError('controlled archive failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled archive failure'):
                baseline.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['projection_receipt']['qualified'])
            self.assertEqual(receipt['error'], 'controlled archive failure')
            self.assertNotIn('output_mechanics', receipt)

    def test_predecessor_bank_pair_population_and_producer_faults_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-prior-custody-') as name:
            source = outputs.predecessor(ROOT, (Path(name) / 'prior.json').relative_to(ROOT))
            prior = outputs.predecessor_values(ROOT, source)
            expected = outputs.expected_results(prior, outputs.original_candidate(ROOT))
            record = {'predecessor_source': source, 'producers': outputs.producer_inputs(ROOT, source)}
            bank = dict(record, expected_suites=[{'suite': 'administrative_effects', 'named_results': expected}])
            self.assertEqual(outputs.verify_bank(ROOT, bank), expected)
            changed_name = dict(prior)
            changed_name['unexpected'] = changed_name.pop(next(iter(prior)))
            changed_result = dict(prior)
            changed_result[next(iter(prior))] = 'FAILED'
            for bad in ({**prior, 'unexpected': 'ok'}, changed_name, changed_result,
                        dict(reversed(list(prior.items())))):
                with self.assertRaises(ValueError):
                    outputs.expected_results(bad, outputs.original_candidate(ROOT))
            faults = [{}, record, dict(bank, expected_suites=[])]
            for field in ('qualified', 'producer_inputs', 'source', 'profile'):
                bad = copy.deepcopy(bank)
                bad['predecessor_source'][field] = None
                faults.append(bad)
            for name in (source['receipt'], source['result']['path'], outputs.SOURCE_FILES[0]):
                bad = copy.deepcopy(bank)
                del bad['producers'][name]
                faults.append(bad)
            bad = copy.deepcopy(bank)
            bad['expected_suites'][0]['named_results'].pop(next(iter(expected)))
            faults.append(bad)
            for bad in faults:
                with self.assertRaises(ValueError):
                    outputs.verify_bank(ROOT, bad)
            for name in (source['result']['path'], source['receipt']):
                path = ROOT / name
                before = path.read_bytes()
                try:
                    path.write_bytes(before + b' ')
                    with self.assertRaises(ValueError):
                        outputs.verify_bank(ROOT, bank)
                finally:
                    path.write_bytes(before)
            self.assertEqual(outputs.verify_bank(ROOT, bank), expected)

    def test_source_verification_refuses_empty_pin_collections_and_native_phase_requires_suites(self):
        # Controlled metadata only: these files are not historical/native evidence.
        reference = {'README.md': baseline.pin((ROOT / 'README.md').read_bytes())}
        for field in ('inputs', 'historical_producers', 'producers'):
            for bad_value in ({}, [], None):
                record = {name: dict(reference) for name in ('inputs', 'historical_producers', 'producers')}
                record[field] = bad_value
                with patch.object(outputs, 'verify_predecessor', return_value={}), \
                        self.assertRaisesRegex(ValueError, 'nonempty adjudication pin collection required'):
                    baseline.verify_inputs(record)
        for action in (baseline.verify, seal.helpers['verify']):
            with self.assertRaises(ValueError):
                action({'inputs': {}, 'historical_producers': {}, 'producers': {}})

    def test_native_entries_refuse_custody_before_archive_or_closure_writes(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-native-refusal-') as name:
            work = Path(name)
            (work / 'baseline_inputs.json').write_text('{}')
            for filename in ('result.json', 'tool_result.json', 'command-1.log'):
                (work / filename).write_text('{}')
            before = {p.name: p.read_bytes() for p in work.iterdir()}
            for action in (baseline.run, baseline.qualify, baseline.close):
                with patch.object(baseline, 'OUT', work), \
                        patch.object(baseline, 'archive_path') as archive, self.assertRaises(ValueError):
                    action()
                archive.assert_not_called()
                self.assertEqual({p.name: p.read_bytes() for p in work.iterdir()}, before)
            with patch.object(seal, 'OUT', work), self.assertRaises(ValueError):
                seal.main()
            self.assertEqual({p.name: p.read_bytes() for p in work.iterdir()}, before)

    def test_failed_native_diff_retains_actual_result_and_raw_logs(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-native-failure-') as name:
            output = Path(name) / 'baseline.patch'
            failed = subprocess.CompletedProcess([], 2, stdout=b'controlled output', stderr=b'controlled error')
            with patch.object(outputs.subprocess, 'run', return_value=failed), \
                    self.assertRaisesRegex(ValueError, 'native output retained'):
                outputs.write_outputs(ROOT, output.relative_to(ROOT), b'before\n', b'after\n')
            work, = Path(name).glob('adjudication-diff-*')
            self.assertEqual(json.loads((work / 'native_diff.json').read_text())['returncode'], 2)
            self.assertEqual((work / 'generated_raw.patch').read_bytes(), b'controlled output')
            self.assertEqual((work / 'diff.stderr.log').read_bytes(), b'controlled error')
            self.assertFalse(output.exists())

    def test_sealer_uses_the_same_source_identity_and_mechanics_contract(self):
        receipt = {'qualified': True, 'scope': 'Source reconstruction control',
                   'after': {preparation.ORIGINAL_MODULE: baseline.pin(self.original)},
                   'mechanics': [{'returncode': 0} for _ in range(6)]}
        seal.helpers['verify_original_source'](receipt, self.original)
        refused = copy.deepcopy(receipt)
        refused['qualified'] = False
        failed = copy.deepcopy(receipt)
        failed['mechanics'][1]['returncode'] = 1
        short = copy.deepcopy(receipt)
        short['mechanics'].pop()
        for saved, source in ((refused, self.original), (failed, self.original),
                              (short, self.original), (receipt, self.original + b'changed')):
            with self.assertRaises(AssertionError):
                seal.helpers['verify_original_source'](saved, source)


if __name__ == '__main__':
    unittest.main()
