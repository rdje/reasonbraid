"""Custody controls for adjudication_archive_source.py and adjudication_repair_prepare.py."""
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
import adjudication_archive_source as source
import adjudication_repair_prepare as consumer


class AdjudicationArchiveControls(unittest.TestCase):
    def test_actual_capture_regenerates_exact_archive_and_preserves_existing_files(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-archive-control-') as name:
            work = Path(name)
            receipt = consumer.source_only((work / 'source.json').relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['source_reconstruction']['published_patch'], {'bytes': 25267,
                'sha256': 'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0'})
            original = source.archive_path(ROOT, receipt['archive']).read_bytes()
            destination = (work / 'bank.patch').relative_to(ROOT)
            entry = source.materialize(ROOT, destination, receipt)
            self.assertEqual((ROOT / destination).read_bytes(), original)
            self.assertEqual(source.materialize(ROOT, destination, receipt), entry)
            (ROOT / destination).write_bytes(b'previous output')
            with self.assertRaisesRegex(ValueError, 'retain it without overwrite'):
                source.materialize(ROOT, destination, receipt)
            self.assertEqual((ROOT / destination).read_bytes(), b'previous output')

    def test_broken_receipts_linked_paths_and_changed_archive_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-archive-custody-') as name:
            work = Path(name)
            receipt = source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            destination = (work / 'bank.patch').relative_to(ROOT)
            mutations = []
            changed = copy.deepcopy(receipt)
            changed['qualified'] = False
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['mechanics'][-1]['returncode'] = 1
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['producer_inputs'].clear()
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['archive']['bytes'] += 1
            mutations.append(changed)
            for changed in mutations:
                with self.assertRaises(ValueError):
                    source.materialize(ROOT, destination, changed)
            original = ROOT / receipt['archive']['path']
            linked = work / 'linked.patch'
            linked.symlink_to(original)
            with self.assertRaises(ValueError):
                source.materialize(ROOT, linked.relative_to(ROOT), receipt)
            changed = copy.deepcopy(receipt)
            changed['archive']['path'] = linked.relative_to(ROOT).as_posix()
            with self.assertRaises(ValueError):
                source.materialize(ROOT, destination, changed)
            with self.assertRaises(ValueError):
                source.archive_path(ROOT, dict(receipt['archive'], path='docs/baseline.patch'))
            original.write_bytes(original.read_bytes() + b'changed')
            with self.assertRaisesRegex(ValueError, 'identity changed'):
                source.archive_path(ROOT, receipt['archive'])
            with self.assertRaises(ValueError):
                source.materialize(ROOT, destination, receipt)
            self.assertFalse((ROOT / destination).exists())

    def test_failed_reconstruction_retains_unqualified_receipt_without_overwrite(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-archive-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(source.recipe, 'generate', side_effect=ValueError('controlled source failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled source failure'):
                source.prepare(ROOT, output.relative_to(ROOT))
            raw = output.read_bytes()
            receipt = json.loads(raw)
            self.assertFalse(receipt['qualified'])
            self.assertIn('producer_inputs', receipt)
            with self.assertRaises(ValueError):
                source.prepare(ROOT, output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), raw)

    def test_source_cli_bypasses_full_bank_and_bad_usage_refuses(self):
        with patch.object(consumer, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(consumer, 'prepare_full_bank') as full, redirect_stdout(io.StringIO()) as output:
            consumer.main(['--source-only', 'target/FRESH/source.json'])
            prepare.assert_called_once_with('target/FRESH/source.json')
            full.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            consumer.main(['--source-only'])
        self.assertEqual(refused.exception.code, 2)

    def test_historical_transport_never_reads_the_specific_adjudication_blob(self):
        prior = {consumer.ART + f'/previous-{index}.patch': f'previous-{index}\n'.encode() for index in range(21)}
        retired = consumer.ART + '/admin_adjudication_retirement_baseline.patch'
        calls = []

        def git(*arguments):
            if arguments[0] == 'ls-tree':
                return ('\0'.join([*prior, retired]) + '\0').encode()
            self.assertEqual(arguments[0], 'show')
            name = arguments[1].removeprefix(consumer.BASE + ':')
            self.assertIn(name, prior, 'the generated adjudication blob must never be requested')
            calls.append(name)
            return prior[name]

        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-historical-control-') as name:
            work = Path(name)
            for path, body in prior.items():
                output = work / path
                output.parent.mkdir(parents=True, exist_ok=True)
                output.write_bytes(body)
            with patch.object(consumer, 'ROOT', work), patch.object(consumer, 'git', side_effect=git):
                historical = consumer.historical_inputs()
            self.assertEqual(calls, list(prior))
            self.assertEqual(historical, {path: consumer.pin(body) for path, body in prior.items()})
            self.assertNotIn(retired, historical)

    def test_wrong_or_duplicate_historical_membership_refuses_before_reads(self):
        for paths in (['older.patch'] * 22, [f'older-{index}.patch' for index in range(22)]):
            with patch.object(consumer, 'git', return_value=('\0'.join(paths) + '\0').encode()), \
                    self.assertRaisesRegex(AssertionError, 'twenty-two historical archive names'):
                consumer.historical_inputs()


if __name__ == '__main__':
    unittest.main()
