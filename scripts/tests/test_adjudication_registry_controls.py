"""Controls for adjudication_repair_fixture.py and adjudication_repair_controls.py registry custody."""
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
import adjudication_repair_fixture as fixture
import adjudication_repair_controls as controls


class AdjudicationRegistryControls(unittest.TestCase):
    def test_actual_fixture_registry_entry_and_existing_pair_refusal(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-registry-control-') as name:
            output = Path(name) / 'expected.json'
            with redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(fixture.main(['--expected-only', output.relative_to(ROOT).as_posix()]), 0)
            receipt = json.loads(stdout.getvalue())
            values = fixture.registry.verified(ROOT, receipt, fixture.PROFILE)
            self.assertEqual(len(values), 94)
            self.assertEqual(set(values.values()), {'ok'})
            self.assertFalse(receipt['native_qualification'])
            self.assertEqual(receipt['result']['sha256'], '6fcb0444abea22e4c267f84030ba34897dccb2193310ddfc32ff3f6fafa2724a')
            saved = output.read_bytes()
            with redirect_stderr(io.StringIO()):
                self.assertEqual(fixture.main(['--expected-only', output.relative_to(ROOT).as_posix()]), 1)
            self.assertEqual(output.read_bytes(), saved)

    def test_full_fixture_refuses_existing_source_before_generation(self):
        with patch.object(fixture, 'expected_only') as generate, \
                redirect_stderr(io.StringIO()):
            self.assertEqual(fixture.main([]), 1)
            generate.assert_not_called()

    def test_usage_and_non_target_destinations_refuse(self):
        for module, arguments in ((fixture, ['--unknown']), (fixture, ['--expected-only']),
                                  (controls, ['--retained-controls']), (controls, ['--unknown'])):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                module.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        for module, flag in ((fixture, '--expected-only'), (controls, '--retained-controls')):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(module.main([flag, 'docs/forbidden.json']), 1)

    def test_default_consumer_requires_verified_pair_before_exercising_states(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-default-control-') as name:
            work = Path(name)
            baseline = work / 'baseline'
            baseline.mkdir()
            (baseline / 'verified.json').write_bytes(b'{}')
            output = work / 'expected.json'
            receipt = fixture.expected_only(output.relative_to(ROOT))
            for fault in ('data', 'receipt', 'producers'):
                proof = work / fault
                paired = output.with_suffix('.receipt.json')
                original_data, original_receipt = output.read_bytes(), paired.read_bytes()
                altered = copy.deepcopy(receipt)
                if fault == 'data':
                    output.write_bytes(original_data + b' ')
                elif fault == 'receipt':
                    paired.write_bytes(original_receipt + b' ')
                else:
                    altered['producer_inputs'].clear()
                    paired.write_text(json.dumps(altered))
                with self.subTest(fault=fault), patch.object(controls, 'PROOF', proof), \
                        patch.object(controls, 'BASELINE', baseline), \
                        patch.object(fixture, 'EXPECTED', output.relative_to(ROOT).as_posix()), \
                        patch.object(controls, 'exercise') as exercise, self.assertRaises(ValueError):
                    controls.prepare()
                exercise.assert_not_called()
                failed = json.loads((proof / 'verified.json').read_text())
                self.assertFalse(failed['qualified'])
                self.assertEqual(failed['returncode'], 1)
                output.write_bytes(original_data)
                paired.write_bytes(original_receipt)

    def test_retained_mode_checks_named_fixture_sources_and_preserves_old_directory(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-retained-control-') as name:
            work = Path(name)
            (work / 'verified.json').write_bytes(b'{}')
            proof = work / 'controls'
            with patch.object(controls, 'BASELINE', work), \
                    patch.object(controls, 'exercise', return_value={'returncode': 0}) as exercise:
                report = controls.prepare(proof.relative_to(ROOT))
                expected, source, original = exercise.call_args.args[1:]
                self.assertEqual(len(expected), 94)
                revision = report['fixture_source']['revision']
                self.assertEqual(source.encode(), fixture.registry.GitSources(ROOT, revision).read(fixture.MODULE))
                self.assertEqual(original, b'{}')
                self.assertTrue(report['qualified'])
                self.assertFalse(report['native_qualification'])
                saved = (proof / 'verified.json').read_bytes()
                exercise.reset_mock()
                with self.assertRaisesRegex(ValueError, 'fresh retained-state'):
                    controls.prepare(proof.relative_to(ROOT))
                exercise.assert_not_called()
                self.assertEqual((proof / 'verified.json').read_bytes(), saved)

    def test_late_source_or_retained_input_changes_leave_controls_unqualified(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-late-control-') as name:
            work = Path(name)
            baseline = work / 'verified.json'
            baseline.write_bytes(b'{}')
            for fault in ('source', 'baseline'):
                proof = work / fault
                sources = controls.source_inputs()
                altered = dict(sources)
                altered.pop('docs/tasks/artifacts/peer-collab/duplicate_replay_readbacks.py')
                def exercise(*_):
                    if fault == 'baseline':
                        baseline.write_bytes(b'{"changed":true}')
                    return {'returncode': 0}
                bank = [sources, altered] if fault == 'source' else [sources, sources]
                with self.subTest(fault=fault), patch.object(controls, 'BASELINE', work), \
                        patch.object(controls, 'source_inputs', side_effect=bank), \
                        patch.object(controls, 'exercise', side_effect=exercise), self.assertRaisesRegex(ValueError, 'changed during controls'):
                    controls.prepare(proof.relative_to(ROOT))
                report = json.loads((proof / 'verified.json').read_text())
                self.assertFalse(report['qualified'])
                self.assertFalse(report['native_qualification'])
                self.assertEqual(report['returncode'], 1)
                baseline.write_bytes(b'{}')

    def test_missing_or_linked_retained_input_and_linked_proof_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjudication-input-control-') as name:
            work = Path(name)
            baseline = work / 'baseline'
            baseline.mkdir()
            for fault in ('missing', 'linked'):
                if fault == 'linked':
                    source = work / 'source.json'
                    source.write_bytes(b'{}')
                    (baseline / 'verified.json').symlink_to(source)
                proof = work / fault
                with self.subTest(fault=fault), patch.object(controls, 'BASELINE', baseline), \
                        patch.object(fixture, 'expected_only') as generate, \
                        self.assertRaisesRegex(ValueError, 'regular same-volume retained baseline'):
                    controls.prepare(proof.relative_to(ROOT))
                generate.assert_not_called()
                self.assertFalse(json.loads((proof / 'verified.json').read_text())['qualified'])
            old = work / 'old'
            old.mkdir()
            saved = old / 'verified.json'
            saved.write_bytes(b'protected')
            linked = work / 'linked-proof'
            linked.symlink_to(old, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, 'fresh retained-state'):
                controls.prepare(linked.relative_to(ROOT))
            self.assertEqual(saved.read_bytes(), b'protected')


if __name__ == '__main__':
    unittest.main()
