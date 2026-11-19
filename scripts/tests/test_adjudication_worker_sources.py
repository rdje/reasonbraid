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


class AdjudicationWorkerControls(unittest.TestCase):
    def collector_sources(self):
        revision = worker.archive_source.recipe.driver.resolve(ROOT, worker.COLLECTOR_UNIT)
        original = worker.archive_source.recipe.driver.GitSources(ROOT, revision).read(worker.COLLECTOR).decode()
        return original, (ROOT / worker.COLLECTOR).read_text(), (ROOT / worker.WORKER).read_text()

    def test_actual_collectors_preserve_exact_four_functions_with_one_archive_guard(self):
        result = worker.collector_contract(*self.collector_sources())
        self.assertEqual(result['functions'], ['pin', 'run', 'save', 'verify'])
        self.assertEqual(result['archive_guard_replacements'], 1)
        self.assertEqual(worker.verify_collectors(ROOT)['original']['unit'], 'REASONBRAID-DOC-0305')

    def test_any_other_collector_change_or_missing_legacy_guard_refuses(self):
        original, current, repair = self.collector_sources()
        faults = [
            (original, current.replace('time.sleep(0.05)', 'time.sleep(0.1)'), repair),
            (original, current, repair.replace("'historical_producers', 'producers'", "'historical_producers'")),
            (original.replace(worker.LEGACY_ARCHIVE_GUARD, '    archive_path(bank)'), current, repair),
        ]
        for fault in faults:
            with self.subTest(fault=fault[0] == original), self.assertRaises(ValueError):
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


if __name__ == '__main__':
    unittest.main()
