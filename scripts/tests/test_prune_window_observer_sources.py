"""Frozen-source controls for prune_window_observer_sources.py and qualifier."""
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
import prune_window_observer_sources as sources
import prune_window_qualify_observer as observer


class PruneWindowObserverControls(unittest.TestCase):
    def test_actual_frozen_versions_exact_inverses_and_all_five_faults(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-observer-control-') as name:
            receipt = observer.source_only((Path(name) / 'source.json').relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertTrue(receipt['reader_state_prefix_exact'])
            self.assertEqual(receipt['unit'], 'REASONBRAID-DOC-0302')
            self.assertEqual(receipt['copied_faults'], ['reader_frame', 'checkpoint_bank', 'duplicate_literal',
                'nontext_literal', 'authored_source_pin'])
            expected = {
                ('v1', sources.READER): (12492, 'd0fadb2cb3bb9cc340b16660ab19bf2883f1afbeb3779bc5343772360ecc3ab2'),
                ('v2', sources.READER): (12790, '5f95e9e59a141bf90ccece819c369d7429be77d4f5f80d988917d9691f8a1f81'),
                ('v1', sources.CHECKPOINT): (6000, '3cb9965d125c74d465b143f53ec9e70af76d387926872a9be692004fba37c69b'),
                ('v2', sources.CHECKPOINT): (6075, '6b0df81d3223198a90e9f7a597317af5ab1629b2547c00569ac6a923a0c7cb34'),
            }
            for (version, path), (size, digest) in expected.items():
                entry = receipt['observers'][version][path]
                self.assertEqual((entry['bytes'], entry['sha256']), (size, digest))
                self.assertEqual(sources.pin((ROOT / entry['path']).read_bytes()), {'bytes': size, 'sha256': digest})
            self.assertEqual(set(receipt['transformation_literals']), sources.LITERALS)
            self.assertEqual(len(receipt['producer_inputs']), 6)

    def test_literal_recovery_never_executes_appended_historical_code(self):
        frozen = sources.load(ROOT)
        raw = frozen['authored'][sources.QUALIFIER]
        self.assertEqual(sources.literals(raw + b'\nraise RuntimeError("must not execute")\n'), frozen['transforms'])

    def test_missing_ambiguous_or_changed_source_contract_refuses(self):
        frozen = sources.load(ROOT)
        changed = dict(frozen['authored'])
        changed[sources.READER] += b'\n# changed complete input\n'
        with self.assertRaisesRegex(ValueError, 'authored-source identities'):
            sources.recover(changed, frozen['authored_sources'])
        changed.pop(sources.CHECKPOINT)
        with self.assertRaises(ValueError):
            sources.recover(changed, frozen['authored_sources'])
        changed_literals = dict(frozen['transforms'])
        changed_literals.pop('old_bank')
        with self.assertRaisesRegex(ValueError, 'transformation names'):
            sources.inverse_observers(frozen['v2'], changed_literals)
        with self.assertRaises(ValueError):
            sources.literals(frozen['authored'][sources.QUALIFIER] + b'\nold_bank = "duplicate"\n')

    def test_failed_recovery_and_existing_receipt_are_preserved(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-observer-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(sources, 'load', side_effect=ValueError('controlled frozen-source refusal')), \
                    self.assertRaisesRegex(ValueError, 'controlled frozen-source refusal'):
                observer.source_only(output.relative_to(ROOT))
            saved = output.read_bytes()
            receipt = json.loads(saved)
            self.assertFalse(receipt['qualified'])
            self.assertIn('producer_inputs', receipt)
            self.assertEqual(receipt['error'], 'controlled frozen-source refusal')
            with self.assertRaisesRegex(ValueError, 'fresh frozen-observer'):
                observer.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), saved)

    def test_changed_producers_cannot_qualify_derived_source_images(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-observer-producers-') as name:
            output = Path(name) / 'source.json'
            consumer = Path(observer.__file__).relative_to(ROOT).as_posix()
            current = sources.producer_inputs(ROOT, consumer)
            with patch.object(sources, 'producer_inputs', side_effect=[current, {}]), \
                    self.assertRaisesRegex(ValueError, 'producers changed'):
                observer.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertIn('observers', receipt)

    def test_default_mode_refuses_later_source_before_native_bank_or_source_mutation(self):
        before = {name: (ROOT / name).read_bytes() for name in (sources.READER, sources.CHECKPOINT)}
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-observer-current-') as name:
            output = Path(name) / 'absent-native-custody'
            with patch.object(observer, 'OUT', output), patch.object(observer.runpy, 'run_path') as execute, \
                    redirect_stderr(io.StringIO()) as error:
                self.assertEqual(observer.main([]), 1)
            self.assertIn('exact frozen V1 source required', error.getvalue())
            execute.assert_not_called()
            self.assertFalse(output.exists())
        self.assertEqual({name: (ROOT / name).read_bytes() for name in before}, before)

    def test_cli_source_mode_cannot_enter_historical_mutation_and_bad_usage_refuses(self):
        with patch.object(observer, 'source_only', return_value={'qualified': True}) as source, \
                patch.object(observer, 'legacy_main') as legacy, redirect_stdout(io.StringIO()) as output:
            self.assertEqual(observer.main(['--source-only', 'target/fresh.json']), 0)
            source.assert_called_once_with('target/fresh.json')
            legacy.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            observer.main(['--source-only'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
