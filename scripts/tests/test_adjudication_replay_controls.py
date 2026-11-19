"""Copied replay and target custody controls for adjudication_replay_controls.py."""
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
import adjudication_replay_controls as controls


class AdjudicationReplayControls(unittest.TestCase):
    def test_actual_scoped_controls_run_seven_git_operations_and_preserve_all_faults(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-replay-control-') as name:
            output = Path(name) / 'controls.json'
            receipt = controls.source_only(output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertIn('no old native bank', receipt['scope'])
            self.assertEqual(receipt['archive_source']['archive']['bytes'], 25267)
            self.assertEqual(receipt['replay']['public_git_operations'], 7)
            self.assertEqual([row['refused'] for row in receipt['replay']['cases']],
                [None, 'changed_module', 'missing_module', 'git_refusal'])
            work = ROOT / receipt['work'] / 'controls'
            operations = json.loads((work / 'git_operations.json').read_text())
            self.assertEqual([row['returncode'] for row in operations], [0] * 6 + [128])
            for index, operation in enumerate(operations, 1):
                for stream in ('stdout', 'stderr'):
                    self.assertEqual(controls.pin((work / f'git-{index}.{stream}.log').read_bytes()), operation[stream])
            reconstruction = receipt['archive_source']['source_reconstruction']
            self.assertEqual([row['returncode'] for row in reconstruction['mechanics']], [0] * 6)
            saved = output.read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh copied replay receipt'):
                controls.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), saved)

    def test_module_binding_refuses_before_any_git_command(self):
        with patch.object(controls, 'run_git') as run, self.assertRaisesRegex(AssertionError, 'exact candidate module'):
            controls.copied_replays(Path('unused'), b'', b'changed', b'',
                {'inputs': {controls.MODULE: controls.pin(b'original')}})
        run.assert_not_called()

    def test_authentication_refuses_missing_changed_and_linked_source(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-replay-auth-') as name:
            tree = Path(name)
            candidate = {'inputs': {controls.MAIN: controls.pin(b'main'), controls.MODULE: controls.pin(b'module')}}
            self.assertEqual(controls.authentication_error(tree, candidate), 'missing_main')
            main, module = tree / controls.MAIN, tree / controls.MODULE
            main.parent.mkdir(parents=True)
            main.write_bytes(b'main')
            self.assertEqual(controls.authentication_error(tree, candidate), 'missing_module')
            module.parent.mkdir()
            module.write_bytes(b'changed')
            self.assertEqual(controls.authentication_error(tree, candidate), 'changed_module')
            module.unlink()
            module.symlink_to(main)
            self.assertEqual(controls.authentication_error(tree, candidate), 'unowned_module')
            module.unlink()
            module.write_bytes(b'module')
            self.assertIsNone(controls.authentication_error(tree, candidate))

    def test_restored_bank_checks_target_archive_and_exact_pin(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-replay-bank-') as name:
            path = Path(name) / 'archive.patch'
            path.write_bytes(b'controlled archive')
            original = {'base': controls.BASE, 'inputs': {}}
            candidate = {'base': controls.BASE, 'historical_producers': {}, 'producers': {},
                'archive': {'path': path.relative_to(ROOT).as_posix(), **controls.pin(path.read_bytes())}}
            controls.verify_restored(original, candidate)
            changed = copy.deepcopy(candidate)
            changed['archive']['bytes'] += 1
            with self.assertRaises(ValueError):
                controls.verify_restored(original, changed)
            changed['archive']['path'] = 'docs/source.patch'
            with self.assertRaises(ValueError):
                controls.verify_restored(original, changed)

    def test_failed_replay_keeps_unqualified_receipt_and_cli_modes_stay_separate(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-replay-failure-') as name:
            output = Path(name) / 'controls.json'
            with patch.object(controls, 'run_git', return_value=1), self.assertRaises(AssertionError):
                controls.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
        with patch.object(controls, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(controls, 'historical_controls') as historical, redirect_stdout(io.StringIO()):
            self.assertEqual(controls.main(['--source-only', 'target/fresh.json']), 0)
            prepare.assert_called_once_with('target/fresh.json')
            historical.assert_not_called()
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            controls.main(['--source-only'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
