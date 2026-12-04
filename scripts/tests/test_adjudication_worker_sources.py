"""Source-only controls for adjudication_repair_pg.py collector and archive custody."""
import copy
import io
import json
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import adjudication_repair_pg as worker
import adjudication_repair_controls as controls


class AdjudicationWorkerControls(unittest.TestCase):
    def collector_sources(self):
        driver = worker.archive_source.recipe.driver
        revision = driver.resolve(ROOT, worker.COLLECTOR_UNIT)
        original = driver.GitSources(ROOT, revision).read(worker.COLLECTOR).decode()
        baseline = driver.GitSources(ROOT, worker.BASELINE_REVIEW_REVISION).read(worker.COLLECTOR).decode()
        return original, baseline, (ROOT / worker.COLLECTOR).read_text(), (ROOT / worker.WORKER).read_text()

    def test_actual_collectors_preserve_exact_four_functions_with_one_input_guard(self):
        result = worker.collector_contract(*self.collector_sources())
        self.assertEqual(result['functions'], ['pin', 'run', 'save', 'verify'])
        self.assertEqual(result['archive_guard_replacements'], 1)
        self.assertEqual(result['repair_guard'], 'archive and source-derived expected-registry custody')
        verified = worker.verify_collectors(ROOT)
        self.assertEqual(verified['original']['unit'], 'REASONBRAID-DOC-0305')
        self.assertEqual(verified['reviewed_baseline']['unit'], 'REASONBRAID-POLICY-0093')
        self.assertEqual(verified['reviewed_baseline']['revision'], worker.BASELINE_REVIEW_REVISION)

    def test_any_other_collector_change_or_missing_legacy_guard_refuses(self):
        original, baseline, current, repair = self.collector_sources()
        changed_baseline = baseline.replace('time.sleep(0.05)', 'time.sleep(0.1)')
        changed_current = current.replace('time.sleep(0.05)', 'time.sleep(0.1)')
        missing_predecessor = current.replace('    baseline_outputs.verify_predecessor(ROOT, bank)\n', '')
        faults = [
            (original, baseline, changed_current, repair),
            (original, changed_baseline, changed_current, repair),
            (original, baseline, missing_predecessor, repair),
            (original, baseline, current, repair.replace("'historical_producers', 'producers'", "'historical_producers'")),
            (original.replace(worker.LEGACY_ARCHIVE_GUARD, '    archive_path(bank)'), baseline, current, repair),
            (original, baseline, current, repair.replace('    check_custody(bank)\n', '    archive_path(bank)\n', 1)),
            (original, baseline, current, repair.replace('    check_custody(bank)\n', '    check_custody(bank)\n    registry_custody(bank)\n', 1)),
        ]
        for index, fault in enumerate(faults):
            with self.subTest(fault=index), self.assertRaises(ValueError):
                worker.collector_contract(*fault)

    def test_usage_refuses_cleanly_and_source_mode_cannot_launch_pg(self):
        for arguments in ([], ['unknown'], ['--source-only'], ['pg', '--source-only', 'target/fresh.json']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                worker.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with patch.object(worker, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(worker, 'run') as launch, redirect_stdout(io.StringIO()) as output:
            self.assertEqual(worker.main(['--source-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with('target/fresh.json')
            launch.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})

    def test_actual_worker_preflight_and_archive_capture_faults(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-worker-control-') as name:
            output = Path(name) / 'source.json'
            receipt = worker.source_only(output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertFalse(receipt['native_qualification'])
            self.assertEqual(receipt['expected_names'], 94)
            self.assertEqual(len(worker.REGISTRY.verified(ROOT, receipt['expected_source'], worker.fixture_source.PROFILE)), 94)
            self.assertIn('no PostgreSQL launch', receipt['scope'])
            archive = receipt['archive_source']
            self.assertEqual(archive['archive']['bytes'], 25267)
            self.assertEqual(archive['archive']['sha256'], 'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0')
            original = {'archive': archive['archive'], 'archive_source_inputs': archive['producer_inputs']}
            worker.verify_archive_capture(original, archive)
            faults = []
            changed = copy.deepcopy(original)
            changed['archive']['bytes'] += 1
            faults.append((changed, archive))
            changed = copy.deepcopy(original)
            changed['archive_source_inputs'].clear()
            faults.append((changed, archive))
            changed = copy.deepcopy(archive)
            changed['qualified'] = False
            faults.append((original, changed))
            for bank, regeneration in faults:
                with self.assertRaises((ValueError, AssertionError)):
                    worker.verify_archive_capture(bank, regeneration)
            saved = output.read_bytes()
            with self.assertRaises(ValueError):
                worker.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), saved)

    def test_failed_collector_retains_unqualified_outer_and_qualified_archive(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-worker-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(worker, 'verify_collectors', side_effect=ValueError('controlled collector failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled collector failure'):
                worker.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertIn(worker.WORKER, receipt['source_inputs'])
            self.assertEqual(receipt['error'], 'controlled collector failure')

    def test_registry_and_suite_faults_refuse_before_native_launch(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-worker-registry-') as name:
            work = Path(name)
            receipt = worker.source_only((work / 'source.json').relative_to(ROOT))
            expected = worker.REGISTRY.verified(ROOT, receipt['expected_source'], worker.fixture_source.PROFILE)
            bank = {'archive': receipt['archive_source']['archive'], 'expected_source': receipt['expected_source'],
                    'expected_suites': [{'suite': 'administrative_effects', 'named_results': expected}],
                    'inputs': {}, 'historical_producers': {}, 'producers': {}}
            self.assertEqual(worker.check_custody(bank), ROOT / bank['archive']['path'])
            faults = []
            for fault in ('missing', 'profile', 'unqualified', 'producers', 'suite', 'outcome', 'extra_suite'):
                changed = copy.deepcopy(bank)
                if fault == 'missing': changed.pop('expected_source')
                elif fault == 'profile': changed['expected_source']['profile'] = 'prune-repaired'
                elif fault == 'unqualified': changed['expected_source']['qualified'] = False
                elif fault == 'producers': changed['expected_source']['producer_inputs'].clear()
                elif fault == 'suite': changed['expected_suites'][0]['suite'] = 'other'
                elif fault == 'outcome': changed['expected_suites'][0]['named_results'][next(iter(expected))] = 'FAILED'
                else: changed['expected_suites'].append(changed['expected_suites'][0])
                faults.append((fault, changed))
            for fault, changed in faults:
                (work / 'baseline_inputs.json').write_text(json.dumps(changed))
                actual_popen = worker.subprocess.Popen
                native = ['bash', 'scripts/run_pg_tests.sh', 'administrative_effects']
                def only_source_commands(command, *arguments, **options):
                    if command == native:
                        self.fail('refused registry reached the PostgreSQL launch')
                    return actual_popen(command, *arguments, **options)
                with self.subTest(fault=fault), patch.object(worker, 'OUT', work), \
                        patch.object(worker.subprocess, 'Popen', side_effect=only_source_commands) as launch, \
                        self.assertRaises(ValueError):
                    worker.run()
                self.assertFalse(any(call.args[0] == native for call in launch.call_args_list))
                self.assertFalse((work / 'pg.log').exists())
            data = ROOT / receipt['expected_source']['result']['path']
            original = data.read_bytes()
            data.write_bytes(original + b' ')
            with self.assertRaises(ValueError):
                worker.check_custody(bank)
            data.write_bytes(original)
            paired = ROOT / receipt['expected_source']['receipt']
            paired.write_bytes(paired.read_bytes() + b' ')
            with self.assertRaises(ValueError):
                worker.check_custody(bank)

    def test_seal_registry_join_requires_current_full_preparation_controls(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-seal-registry-') as name:
            work = Path(name)
            (work / 'verified.json').write_bytes(b'controlled retained report')
            receipt = worker.fixture_source.expected_only((work / 'expected.json').relative_to(ROOT))
            generation = {'returncode': 0, 'expected_source': receipt}
            # This is metadata for the registry join only, not a native/control success receipt.
            metadata = {'returncode': 0, 'qualified': True, 'native_qualification': False,
                'expected_source': receipt, 'source_inputs': controls.source_inputs(),
                'fixture_source': {'path': worker.MODULE, **worker.pin((ROOT / worker.MODULE).read_bytes())},
                'baseline_qualified_report': worker.pin((work / 'verified.json').read_bytes())}
            with patch.object(worker, 'BASELINE', work):
                source, expected, producers = worker.verify_registry_preparation(generation, metadata)
                self.assertEqual(source, receipt)
                self.assertEqual(len(expected), 94)
                self.assertEqual(producers, controls.source_inputs())
                for field in ('returncode', 'qualified', 'native_qualification', 'expected_source',
                              'source_inputs', 'fixture_source', 'baseline_qualified_report'):
                    changed = copy.deepcopy(metadata)
                    if field == 'returncode': changed[field] = 1
                    elif field in ('qualified', 'native_qualification'): changed[field] = not changed[field]
                    else: changed[field] = {}
                    with self.subTest(field=field), self.assertRaises(AssertionError):
                        worker.verify_registry_preparation(generation, changed)
                wrong_generation = dict(generation, returncode=1)
                with self.assertRaises(AssertionError):
                    worker.verify_registry_preparation(wrong_generation, metadata)
                for first, second in ((dict(generation, returncode=False), metadata),
                                      (generation, dict(metadata, returncode=False))):
                    with self.assertRaises(AssertionError):
                        worker.verify_registry_preparation(first, second)
                changed = copy.deepcopy(metadata)
                changed['fixture_source']['revision'] = 'named-source-only'
                with self.assertRaises(AssertionError):
                    worker.verify_registry_preparation(generation, changed)

    def test_post_native_joins_refuse_missing_registry_before_reading_raw_or_observers(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-worker-join-') as name:
            work = Path(name)
            for filename in ('result.json', 'pg_tool_result.json', 'command-1.log'):
                (work / filename).write_bytes(b'controlled prerequisite marker')
            bank = {'inputs': {}, 'historical_producers': {}, 'producers': {}}
            # Archive custody is independent; isolate the missing-registry check here.
            with patch.object(worker, 'OUT', work), patch.object(worker, 'archive_path'), \
                    patch.object(worker, 'read', return_value=bank) as read, self.assertRaises(ValueError):
                worker.qualify()
            read.assert_called_once_with('baseline_inputs.json')
            values = {'pg_verified.json': {'returncode': 0},
                'qualification_tool_result.json': {'exit_code': 0, 'consumed': True},
                'baseline_inputs.json': bank}
            with patch.object(worker, 'OUT', work), patch.object(worker, 'archive_path'), \
                    patch.object(worker, 'read', side_effect=values.__getitem__) as read, \
                    self.assertRaises(ValueError):
                worker.close()
            self.assertEqual([call.args[0] for call in read.call_args_list], list(values))
            self.assertFalse((work / 'pg_verified.json').exists())
            self.assertFalse((work / 'pg_native_closed.json').exists())

    def test_late_registry_dependency_change_cannot_qualify_worker_preflight(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-worker-late-') as name:
            output = Path(name) / 'source.json'
            sources = worker.worker_source_inputs(ROOT)
            self.assertIn('docs/tasks/artifacts/peer-collab/expected_registry_sources.py', sources)
            self.assertIn('docs/tasks/artifacts/peer-collab/adjudication_repair_fixture.py', sources)
            changed = copy.deepcopy(sources)
            changed['docs/tasks/artifacts/peer-collab/expected_registry_sources.py']['sha256'] = '0' * 64
            with patch.object(worker, 'worker_source_inputs', side_effect=[sources, changed]), \
                    self.assertRaisesRegex(ValueError, 'source inputs changed'):
                worker.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertTrue(receipt['expected_source']['qualified'])
            self.assertFalse(receipt['native_qualification'])


if __name__ == '__main__':
    unittest.main()
