"""Executed/published custody controls for prune_window_archive_source.py and checkpoint."""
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
import prune_window_archive_source as source
import prune_window_checkpoint as checkpoint


class PruneWindowArchiveControls(unittest.TestCase):
    def test_actual_checkpoint_checks_both_forms_and_materializes_exact_existing_bytes(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-archive-control-') as name:
            work = Path(name)
            receipt = checkpoint.source_only((work / 'source.json').relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual([row['returncode'] for row in receipt['source_reconstruction']['mechanics']], [0] * 6)
            self.assertEqual([row['returncode'] for row in receipt['executed_mechanics']], [0] * 6)
            for representation, size in (('executed', 7532), ('published', 7530)):
                entry = source.materialize(ROOT, (work / (representation + '.patch')).relative_to(ROOT), receipt, representation)
                self.assertEqual(entry['bytes'], size)
                self.assertEqual(checkpoint.archive_path({'archive': entry}).read_bytes(),
                    source.archive_path(ROOT, receipt['archives'][representation]).read_bytes())
                self.assertEqual(source.materialize(ROOT, Path(entry['path']), receipt, representation), entry)
            saved = (work / 'source.json').read_bytes()
            with self.assertRaises(ValueError):
                checkpoint.source_only((work / 'source.json').relative_to(ROOT))
            self.assertEqual((work / 'source.json').read_bytes(), saved)

    def test_changed_producers_mechanics_and_archive_pins_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-archive-fault-') as name:
            work = Path(name)
            receipt = source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            faults = []
            for field in ('qualified', 'producer_inputs', 'executed_mechanics', 'source_reconstruction', 'archives'):
                changed = copy.deepcopy(receipt)
                if field == 'qualified': changed[field] = False
                elif field == 'producer_inputs': changed[field].clear()
                elif field == 'executed_mechanics': changed[field][-1]['returncode'] = 1
                elif field == 'source_reconstruction': changed[field]['mechanics'].pop()
                else: changed[field]['executed']['bytes'] += 1
                faults.append(changed)
            for changed in faults:
                with self.assertRaises(ValueError):
                    source.materialize(ROOT, (work / 'bank.patch').relative_to(ROOT), changed)
            self.assertFalse((work / 'bank.patch').exists())
            with self.assertRaises(ValueError):
                source.materialize(ROOT, (work / 'bank.patch').relative_to(ROOT), receipt, 'unknown')

    def test_linked_or_changed_files_refuse_without_overwrite(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-archive-path-') as name:
            work = Path(name)
            receipt = source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            entry = receipt['archives']['executed']
            linked = work / 'linked.patch'
            linked.symlink_to(ROOT / entry['path'])
            with self.assertRaises(ValueError):
                source.materialize(ROOT, linked.relative_to(ROOT), receipt)
            with self.assertRaises(ValueError):
                source.archive_path(ROOT, dict(entry, path=linked.relative_to(ROOT).as_posix()))
            with self.assertRaises(ValueError):
                checkpoint.archive_path({'archive': dict(entry, path='docs/source.patch')})
            destination = work / 'bank.patch'
            destination.write_bytes(b'previous output')
            with self.assertRaisesRegex(ValueError, 'without overwrite'):
                source.materialize(ROOT, destination.relative_to(ROOT), receipt)
            self.assertEqual(destination.read_bytes(), b'previous output')

    def test_failed_executed_mechanics_cannot_qualify_from_published_success(self):
        actual = source.recipe.driver.support.tree_apply_roundtrip
        calls = []
        def mechanics(*arguments):
            calls.append(arguments[0])
            if len(calls) == 2:
                raise ValueError('controlled executed mechanics failure')
            return actual(*arguments)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-archive-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(source.recipe.driver.support, 'tree_apply_roundtrip', side_effect=mechanics), \
                    self.assertRaisesRegex(ValueError, 'controlled executed mechanics failure'):
                source.prepare(ROOT, output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['source_reconstruction']['qualified'])
            self.assertEqual(len(calls), 2)
            self.assertEqual(receipt['error'], 'controlled executed mechanics failure')

    def test_clean_usage_and_source_mode_cannot_enter_native_checkpoint(self):
        for arguments in ([], ['unknown'], ['--source-only'], ['seal', '--source-only', 'target/fresh.json']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                checkpoint.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with patch.object(checkpoint, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(checkpoint, 'seal') as seal, redirect_stdout(io.StringIO()):
            self.assertEqual(checkpoint.main(['--source-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with('target/fresh.json')
            seal.assert_not_called()

    def test_existing_public_replay_refuses_before_new_archive_custody(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-seal-preserve-') as name:
            work = Path(name)
            output = work / 'bank'
            output.mkdir()
            (output / 'public_replay').mkdir()
            inputs = {checkpoint.TEST: checkpoint.pin(b'original main')}
            (output / 'original_inputs.json').write_text(json.dumps({'inputs': inputs, 'historical_producers': {}}))
            for path, body in ((checkpoint.TEST, b'candidate main'), (checkpoint.MODULE, b'candidate module')):
                target = work / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(body)
            with patch.object(checkpoint, 'ROOT', work), patch.object(checkpoint, 'OUT', output), \
                    patch.object(checkpoint, 'original', return_value=inputs), \
                    patch.object(source, 'prepare') as prepare, \
                    self.assertRaisesRegex(AssertionError, 'preserve existing public replay'):
                checkpoint.seal()
            prepare.assert_not_called()
            self.assertFalse((output / 'archive_source_regeneration.json').exists())


if __name__ == '__main__':
    unittest.main()
