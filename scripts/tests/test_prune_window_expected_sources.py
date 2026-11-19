"""Controls for prune_window_expected_sources.py and prune_window_repair_prepare.py expectations."""
import copy
import io
import json
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from types import ModuleType
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_expected_sources as source
import prune_window_repair_prepare as writer


class PruneWindowExpectationControls(unittest.TestCase):
    def test_actual_source_pg_profile_preserves_original_order_and_complete_pin(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-pg-source-') as name:
            paths = []
            original = source.registry.GitSources.read
            def read(view, path):
                paths.append(path)
                self.assertTrue(path.endswith('.rs'), 'old generated JSON must not be a source')
                return original(view, path)
            with patch.object(source.registry.GitSources, 'read', read):
                receipt = source.generate(ROOT, (Path(name) / 'pg.json').relative_to(ROOT), 'pg')
            values = source.verified(ROOT, receipt, 'pg')
            self.assertTrue(paths)
            self.assertEqual([row['suite'] for row in values], ['node_inbox', 'node_work', 'administrative_effects'])
            self.assertEqual([len(row['named_results']) for row in values], [21, 28, 87])
            self.assertTrue(all(set(row['named_results'].values()) == {'ok'} for row in values))
            self.assertEqual(list(values[0]['named_results'])[-2:], list(source.ADDED_WINDOW_CASES))
            self.assertEqual(receipt['result']['sha256'], 'b4f9e66a9f4ed5d5bf527e5e0d4f115d85a07efcfe676ae7ca318d4018fd6b85')
            self.assertEqual(receipt['retained_inputs'], {})
            self.assertEqual(len(receipt['producer_inputs']), 18)
            self.assertFalse(receipt['native_qualification'])

    def test_controlled_prior_library_framing_and_original_new_unit_rule(self):
        # Synthetic parser fixtures never claim the actual retained input pin.
        rows = [(f'controlled::{index}', 'ignored' if index < 4 else 'ok') for index in range(297)]
        def encoded(values, summary='ok. 293 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out;'):
            return (''.join(f'test {name} ... {result}\n' for name, result in values)
                    + 'test result: ' + summary + '\n').encode()
        raw = encoded(rows)
        values = source.library_population(raw)
        self.assertEqual(len(values['named_results']), 298)
        self.assertEqual(list(values['named_results'])[-1], source.RANGE_UNIT)
        self.assertEqual(list(values['named_results'].values()).count('ignored'), 4)
        faults = [encoded(rows[:-1]), encoded([*rows, rows[0]]), raw + raw,
                  encoded([(source.RANGE_UNIT, rows[0][1]), *rows[1:]]),
                  encoded(rows, 'ok. 294 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out;'),
                  b'warning: controlled warning\n' + raw]
        for changed in faults:
            with self.subTest(changed=changed[:70]), self.assertRaises((ValueError, AssertionError)):
                source.library_population(changed)

    def test_range_unit_binding_refuses_wrong_missing_or_additional_declarations(self):
        name = source.RANGE_UNIT.rsplit('::', 1)[1]
        good = '#[cfg(test)]\nmod prune_window_tests {\n#[test]\nfn ' + name + '() {}\n}\n'
        source.range_unit(good)
        faults = [good.replace('#[cfg(test)]', ''), good.replace(name, 'wrong'),
                  good.replace('fn ' + name, '#[ignore]\nfn ' + name),
                  good.replace('\n}\n', '\n#[test]\nfn extra() {}\n}\n'),
                  '// ' + good.replace('\n', '\n// '),
                  'const FAKE: &str = r#"' + good + '"#;']
        for changed in faults:
            with self.subTest(changed=changed[:70]), self.assertRaises((ValueError, AssertionError)):
                source.range_unit(changed)

    def test_missing_changed_or_linked_retained_raw_refuses_without_data(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-input-source-') as name:
            work = Path(name)
            for fault in ('missing', 'changed', 'linked'):
                raw = work / (fault + '.log')
                if fault == 'changed': raw.write_bytes(b'not the declared native corpus')
                elif fault == 'linked': raw.symlink_to(work / 'changed.log')
                declared = dict(source.PRIOR_NATIVE, path=raw.relative_to(ROOT).as_posix())
                output = work / (fault + '.json')
                with self.subTest(fault=fault), patch.object(source, 'PRIOR_NATIVE', declared), \
                        self.assertRaises((ValueError, OSError)):
                    source.generate(ROOT, output.relative_to(ROOT), 'library')
                self.assertFalse(output.exists())
                self.assertFalse(json.loads(output.with_suffix('.receipt.json').read_text())['qualified'])

    def test_receipt_schema_source_producer_and_result_custody_faults_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-receipt-source-') as name:
            output = Path(name) / 'pg.json'
            receipt = source.generate(ROOT, output.relative_to(ROOT), 'pg')
            faults = []
            for key, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                               ('profile', 'library'), ('original_filename', 'other'), ('scope', 'other'),
                               ('producer_inputs', {}), ('source', {}), ('retained_inputs', {'unqualified': {}}),
                               ('receipt', 'target/unrelated.json'), ('result', {})):
                changed = copy.deepcopy(receipt)
                changed[key] = value
                faults.append(changed)
            for changed in faults:
                with self.assertRaises(ValueError):
                    source.verified(ROOT, changed, 'pg')
            paired = output.with_suffix('.receipt.json')
            before = output.read_bytes(), paired.read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh expectation'):
                source.generate(ROOT, output.relative_to(ROOT), 'pg')
            self.assertEqual((output.read_bytes(), paired.read_bytes()), before)
            output.write_bytes(before[0] + b' ')
            with self.assertRaises(ValueError):
                source.verified(ROOT, receipt, 'pg')
            output.write_bytes(before[0])
            paired.write_bytes(before[1] + b' ')
            with self.assertRaises(ValueError):
                source.verified(ROOT, receipt, 'pg')

    def test_missing_revision_or_late_producer_change_retains_unqualified_receipt(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-failed-source-') as name:
            work = Path(name)
            output = work / 'missing.json'
            with patch.object(source.registry, 'resolve', side_effect=ValueError('controlled missing revision')), \
                    self.assertRaisesRegex(ValueError, 'controlled missing revision'):
                source.generate(ROOT, output.relative_to(ROOT), 'pg')
            self.assertFalse(output.exists())
            self.assertFalse(json.loads(output.with_suffix('.receipt.json').read_text())['qualified'])
            sources = source.producer_inputs(ROOT)
            altered = copy.deepcopy(sources)
            altered['docs/tasks/artifacts/peer-collab/prune_window_repair_readbacks.py']['sha256'] = '0' * 64
            output = work / 'changed.json'
            with patch.object(source, 'producer_inputs', side_effect=[sources, altered]), \
                    self.assertRaisesRegex(ValueError, 'changed during generation'):
                source.generate(ROOT, output.relative_to(ROOT), 'pg')
            self.assertTrue(output.exists())
            self.assertFalse(json.loads(output.with_suffix('.receipt.json').read_text())['qualified'])

    def test_actual_writer_preserves_qualified_pg_but_refuses_missing_library_and_existing_directory(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-writer-source-') as name:
            work = Path(name)
            output = work / 'expectations'
            declared = dict(source.PRIOR_NATIVE, path=(work / 'missing.log').relative_to(ROOT).as_posix())
            with patch.object(source, 'PRIOR_NATIVE', declared), self.assertRaises((ValueError, OSError)):
                writer.expected_only(output.relative_to(ROOT))
            report = json.loads((output / 'receipt.json').read_text())
            self.assertFalse(report['qualified'])
            self.assertFalse(report['native_qualification'])
            self.assertTrue(report['expectations']['pg']['qualified'])
            self.assertFalse(json.loads((output / 'library.receipt.json').read_text())['qualified'])
            saved = (output / 'receipt.json').read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh expectation directory'):
                writer.expected_only(output.relative_to(ROOT))
            self.assertEqual((output / 'receipt.json').read_bytes(), saved)

    def test_actual_writer_loaded_dependency_graph_and_late_archive_dependency_change(self):
        loaded, pending = set(), [source, writer]
        while pending:
            module = pending.pop()
            path = Path(module.__file__).resolve()
            if not path.is_relative_to(ROOT):
                continue
            name = path.relative_to(ROOT).as_posix()
            if name in loaded:
                continue
            loaded.add(name)
            for value in vars(module).values():
                dependency = value if isinstance(value, ModuleType) else sys.modules.get(getattr(value, '__module__', ''))
                if dependency is not None and getattr(dependency, '__file__', None):
                    pending.append(dependency)
        self.assertFalse(loaded - set(source.producer_inputs(ROOT)))
        self.assertIn('docs/tasks/artifacts/peer-collab/prune_window_archive_source.py', loaded)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-loaded-source-') as name:
            output = Path(name) / 'pg.json'
            before = source.producer_inputs(ROOT)
            after = copy.deepcopy(before)
            after['docs/tasks/artifacts/peer-collab/prune_window_archive_source.py']['sha256'] = '0' * 64
            with patch.object(source, 'producer_inputs', side_effect=[before, after]), \
                    self.assertRaisesRegex(ValueError, 'changed during generation'):
                source.generate(ROOT, output.relative_to(ROOT), 'pg')
            failed = json.loads(output.with_suffix('.receipt.json').read_text())
            self.assertFalse(failed['qualified'])
            self.assertTrue(output.exists())

    def test_cli_usage_and_bounded_mode_cannot_enter_full_preparation(self):
        for module, arguments in ((source, []), (source, ['wrong', 'target/x.json']),
            (writer, ['--expected-only']), (writer, ['seal', '--expected-only', 'target/x']),
            (writer, ['--source-only', 'target/x.json', '--expected-only', 'target/y'])):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                module.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-command-source-') as name:
            output = Path(name) / 'pg.json'
            with redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(source.main(['pg', output.relative_to(ROOT).as_posix()]), 0)
            self.assertEqual(json.loads(stdout.getvalue()), json.loads(output.with_suffix('.receipt.json').read_text()))
        with patch.object(writer, 'expected_only', return_value={'qualified': True}) as expected, \
                patch.object(writer, 'freeze') as freeze, patch.object(writer, 'seal') as seal, \
                redirect_stdout(io.StringIO()):
            self.assertEqual(writer.main(['--expected-only', 'target/fresh']), 0)
            expected.assert_called_once_with('target/fresh')
            freeze.assert_not_called()
            seal.assert_not_called()
        for module, arguments in ((source, ['pg', 'docs/forbidden.json']),
                                  (writer, ['--expected-only', 'docs/forbidden'])):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(module.main(arguments), 1)


if __name__ == '__main__':
    unittest.main()
