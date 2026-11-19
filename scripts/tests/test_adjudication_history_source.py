"""Archive transport controls for adjudication_history_source.py and both preparers."""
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
import adjudication_history_source as history
import adjudication_adjacent_prepare as adjacent
import adjudication_reference_prepare as reference


class AdjudicationHistoryControls(unittest.TestCase):
    def test_actual_both_consumers_materialize_exact_checked_target_archive(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-history-control-') as name:
            work = Path(name)
            for consumer in (adjacent, reference):
                output = work / (consumer.__name__ + '.json')
                receipt = consumer.source_only(output.relative_to(ROOT))
                self.assertTrue(receipt['qualified'])
                self.assertIn('no complete historical bank', receipt['scope'])
                self.assertIn(receipt['consumer'], receipt['source_inputs'])
                entry = receipt['bank_archive']
                self.assertEqual(entry['bytes'], 25267)
                self.assertEqual(entry['sha256'], 'b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0')
                self.assertEqual(history.source.archive_path(ROOT, entry).read_bytes(),
                    history.source.archive_path(ROOT, receipt['archive_source']['archive']).read_bytes())
                self.assertEqual([row['returncode'] for row in receipt['archive_source']['source_reconstruction']['mechanics']], [0] * 6)
                saved = output.read_bytes()
                with self.assertRaises(ValueError):
                    consumer.source_only(output.relative_to(ROOT))
                self.assertEqual(output.read_bytes(), saved)

    def test_other_twenty_one_archives_remain_exact_and_selected_blob_is_never_read(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-history-transport-') as name:
            work = Path(name)
            archive = work / history.ARCHIVE_NAME
            archive.write_bytes(b'controlled selected archive')
            entry = {'path': archive.relative_to(ROOT).as_posix(), **history.source.identity(archive.read_bytes())}
            previous = {}
            for index in range(21):
                path = work / f'previous-{index}.patch'
                path.write_bytes(f'controlled previous {index}\n'.encode())
                previous[path.relative_to(ROOT).as_posix()] = path.read_bytes()
            selected = 'docs/tasks/artifacts/peer-collab/' + history.ARCHIVE_NAME
            historical = {key: history.source.identity(raw) for key, raw in previous.items()}
            historical[selected] = history.source.identity(archive.read_bytes())
            calls = []

            def git(command, name):
                self.assertEqual(command, 'show')
                key = name.removeprefix('controlled-base:')
                self.assertIn(key, previous, 'the generated selected blob must never be requested')
                calls.append(key)
                return previous[key]

            result = history.historical_inputs(ROOT, historical, 'controlled-base', git, entry)
            self.assertEqual(calls, list(previous))
            self.assertEqual(len(result), 22)
            self.assertNotIn(selected, result)
            self.assertEqual(result[entry['path']], historical[selected])
            calls.clear()
            changed = dict(historical, **{selected: {'bytes': 0, 'sha256': '0' * 64}})
            with self.assertRaisesRegex(ValueError, 'historical adjudication identity'):
                history.historical_inputs(ROOT, changed, 'controlled-base', git, entry)
            self.assertEqual(calls, [])
            path = ROOT / next(iter(previous))
            path.write_bytes(b'changed current archive')
            with self.assertRaisesRegex(ValueError, 'other historical archive changed'):
                history.historical_inputs(ROOT, historical, 'controlled-base', git, entry)
            path.write_bytes(previous[path.relative_to(ROOT).as_posix()])
            with self.assertRaisesRegex(ValueError, 'other historical archive changed'):
                history.historical_inputs(ROOT, historical, 'controlled-base', lambda *_: b'changed Git blob', entry)

    def test_wrong_archive_membership_refuses_before_git_or_source_reads(self):
        selected = 'docs/' + history.ARCHIVE_NAME
        for names in ([f'previous-{index}.patch' for index in range(22)],
                      [f'previous-{index}.patch' for index in range(20)] + [selected, 'target/' + history.ARCHIVE_NAME]):
            with patch.object(history.source, 'archive_path') as source, patch.object(history, 'prepare_archive') as prepare, \
                    self.assertRaisesRegex(ValueError, 'twenty-two historical archives'):
                history.historical_inputs(ROOT, dict.fromkeys(names), 'unused', None, {})
            source.assert_not_called()
            prepare.assert_not_called()

    def test_failed_preparation_keeps_unqualified_receipt(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-history-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(history, 'prepare_archive', side_effect=ValueError('controlled reconstruction failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled reconstruction failure'):
                adjacent.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertIn(receipt['consumer'], receipt['source_inputs'])
            self.assertEqual(receipt['error'], 'controlled reconstruction failure')

    def test_cli_source_modes_bypass_full_preparation_and_bad_usage_refuses(self):
        for consumer in (adjacent, reference):
            with patch.object(consumer, 'source_only', return_value={'qualified': True}) as prepare, \
                    patch.object(consumer, 'prepare_full_bank') as full, redirect_stdout(io.StringIO()):
                self.assertEqual(consumer.main(['--source-only', 'target/fresh.json']), 0)
                prepare.assert_called_once_with('target/fresh.json')
                full.assert_not_called()
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                consumer.main(['--source-only'])
            self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
