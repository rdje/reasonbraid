"""Controls for prune_adjacent_reader_controls.py and full-control native joins.

Prior logs and full-focused positives are explicit metadata fixtures; full
positives mock source/focused dependencies and establish no historical proof.
No test invokes PG, a native observer or a successful collector native body.
"""
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import runpy
import sys
from types import ModuleType
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_adjacent_reader_controls as controls
import adjacent_collector_custody as collector
import test_prune_adjacent_expected_sources as fixtures


class AdjacentReaderControlCustody(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.AdjacentExpectedSourceControls.setUpClass()
        cls.fixture = fixtures.AdjacentExpectedSourceControls
        cls.work = cls.fixture.work
        try:
            with patch.object(controls.reader, 'focused', side_effect=AssertionError('retained mode must not read old focused bank')):
                cls.report = controls.prepare(ROOT, (cls.work / 'retained.json').relative_to(ROOT), 'retained')
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def test_retained_controls_preserve_all_eight_faults_and_full_mode_barrier(self):
        with patch.object(controls.reader, 'focused') as focused:
            self.assertEqual(controls.verified(ROOT, self.report), self.fixture.rows)
            self.assertEqual(controls.verified(ROOT, dict(reversed(list(self.report.items())))), self.fixture.rows)
            with self.assertRaisesRegex(ValueError, 'full focused controls'):
                controls.verified(ROOT, self.report, full=True)
        focused.assert_not_called()
        self.assertEqual(self.report['copied_faults'], ['missing_name', 'renamed_name', 'failed_status',
            'ignored_status', 'missing_summary', 'duplicate_summary', 'wrong_count', 'warning'])
        self.assertEqual(self.report['synthetic_populations'], [{'suite': 'node_inbox', 'count': 12}, {'suite': 'node_work', 'count': 28}])
        self.assertEqual(len(self.report['source_inputs']), 16)
        self.assertEqual(len(self.report['retained_inputs']), 9)
        self.assertEqual(self.report['source_contract']['falsifier_statements'], 5)
        self.assertIsNone(self.report['focused_reused'])
        self.assertFalse(self.report['native_qualification'])
        self.assertEqual(len(controls.producer_files(ROOT, self.report)), 28)

    def test_exact_original_falsifiers_alias_and_reader_declarations_refuse_changes(self):
        module = ROOT / controls.MODULE
        reader = ROOT / controls.READER
        text = module.read_bytes()
        reader_text = reader.read_bytes()
        actual = Path.read_bytes
        faults = [(module, text.replace(b'999 passed', b'998 passed', 1)),
            (module, text.replace(b"('warning',", b"('other_warning',", 1)),
            (module, text.replace(b'parse = reader.native', b'parse = lambda *args: None', 1)),
            (module, text.replace(b'def falsify(text, row):', b'@altered\ndef falsify(text, row):', 1)),
            (reader, reader_text.replace(b'def native(text, expected):', b'@altered\ndef native(text, expected):', 1)),
            (reader, reader_text + b'\nasync def focused():\n    pass\n')]
        for path, changed in faults:
            self.assertNotEqual(changed, actual(path))
            def copy_source(candidate, selected=path, raw=changed):
                return raw if candidate == selected else actual(candidate)
            with patch.object(Path, 'read_bytes', copy_source), self.assertRaises(ValueError):
                controls.source_contract(ROOT)

    def test_receipt_input_pair_and_framing_metadata_faults_refuse(self):
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('mode', 'unknown'), ('scope', 'other'), ('receipt', 'target/missing.json'),
                             ('work', 'target/unrelated'), ('source_inputs', {}), ('source_contract', {}),
                             ('expected_source', {}), ('retained_inputs', []), ('synthetic_populations', []),
                             ('copied_faults', []), ('focused_reused', {})):
            changed = copy.deepcopy(self.report)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): controls.verified(ROOT, changed)
        for name in (self.report['receipt'], self.report['expected_source']['result']['path'],
                     self.report['expected_source']['receipt'], self.report['retained_inputs'][0]['path']):
            path = ROOT / name
            raw = path.read_bytes()
            try:
                path.write_bytes(raw + b' ')
                with self.assertRaises(ValueError): controls.verified(ROOT, self.report)
            finally:
                path.write_bytes(raw)
        before = (ROOT / self.report['receipt']).read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh adjacent control'):
            controls.prepare(ROOT, self.report['receipt'], 'retained')
        self.assertEqual(before, (ROOT / self.report['receipt']).read_bytes())

    def test_full_prerequisite_refusal_and_failed_or_late_preparation_stay_unqualified(self):
        output = self.work / 'no-current-sources.json'
        with patch.object(controls, 'current_population_sources', side_effect=ValueError('controlled source mismatch')), \
                patch.object(controls.reader, 'focused') as focused, self.assertRaisesRegex(ValueError, 'source mismatch'):
            controls.prepare(ROOT, output.relative_to(ROOT), 'full')
        focused.assert_not_called()
        self.assertFalse(json.loads(output.read_text())['qualified'])
        output = self.work / 'no-focused.json'
        with patch.object(controls, 'current_population_sources'), \
                patch.object(controls.reader, 'focused', side_effect=ValueError('controlled missing focused bank')), \
                self.assertRaisesRegex(ValueError, 'missing focused bank'):
            controls.prepare(ROOT, output.relative_to(ROOT), 'full')
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])
        before = controls.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after[controls.MODULE]['sha256'] = '0' * 64
        output = self.work / 'late-controls.json'
        with patch.object(controls, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'changed during preparation'):
            controls.prepare(ROOT, output.relative_to(ROOT), 'retained')
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])

    def test_native_join_requires_full_same_plan_and_bound_control_report(self):
        def bank(report, label):
            source = collector.prepare(ROOT, (self.work / (label + '.json')).relative_to(ROOT), report['expected_source'])
            return {'expected_source': report['expected_source'], 'collector_source': source,
                'controls_source': report, 'expected_suites': self.fixture.rows,
                'expected_manifest': report['expected_source']['result'],
                'producers': {**collector.producer_files(ROOT, source), **controls.producer_files(ROOT, report)}}
        retained_bank = bank(self.report, 'retained-native-source')
        with patch.object(controls.reader, 'focused') as focused, self.assertRaisesRegex(ValueError, 'full focused controls'):
            collector.verify_native_bank(ROOT, retained_bank)
        focused.assert_not_called()
        # Controlled full prerequisite is metadata-only, never a native result.
        focused_fixture = {'summary': ['ok', '87', '0', '0', '0', '0'], 'source_inputs': 519}
        with patch.object(controls, 'current_population_sources'), patch.object(controls.reader, 'focused', return_value=focused_fixture):
            full = controls.prepare(ROOT, (self.work / 'controlled-full.json').relative_to(ROOT), 'full')
            current = bank(full, 'full-native-source')
            self.assertEqual(collector.verify_native_bank(ROOT, current), self.fixture.rows)
            # Final qualifier joins metadata fixtures only; verify() is mocked.
            directory = self.work / 'controlled-final'
            directory.mkdir()
            for name in ('result.json', 'pg_tool_result.json', 'verified.json'):
                (directory / name).write_text('{}')
            (directory / 'inputs.json').write_text(json.dumps(current))
            (directory / 'reader_controls_verified.json').write_text(json.dumps(full))
            closure = {'returncode': 0, 'remaining': [], 'own_ps_visible': True,
                'known_repo_file_visible': True, 'ps_returncode': 0, 'lsof_returncode': 0,
                'cluster_removed': True, 'cluster': (directory / 'absent-cluster').relative_to(ROOT).as_posix(),
                'port_connect_ex': controls.reader.errno.ECONNREFUSED}
            for name in ('metadata_closed.json', 'native_closed.json'):
                (directory / name).write_text(json.dumps(closure))
            with patch.object(controls.reader, 'OUT', directory), \
                    patch.object(controls.reader, 'verify', side_effect=lambda: {}), redirect_stdout(io.StringIO()):
                self.assertEqual(controls.reader.main(['--final']), 0)
                final = json.loads((directory / 'final_verified.json').read_text())
                self.assertEqual(final['reader_controls'], full)
                (directory / 'reader_controls_verified.json').write_text(json.dumps(self.report))
                with self.assertRaisesRegex(AssertionError, 'bound full report'):
                    controls.reader.main(['--final'])
                self.assertEqual(final, json.loads((directory / 'final_verified.json').read_text()))
                (directory / 'inputs.json').write_text(json.dumps(retained_bank))
                with self.assertRaisesRegex(ValueError, 'full focused controls'):
                    controls.reader.main(['--final'])
                self.assertEqual(final, json.loads((directory / 'final_verified.json').read_text()))

            changed = copy.deepcopy(current)
            changed['producers'].pop(full['receipt'])
            with self.assertRaisesRegex(ValueError, 'full control custody'):
                collector.verify_native_bank(ROOT, changed)
            other = copy.deepcopy(retained_bank)
            other['controls_source'] = full
            other['producers'].update(controls.producer_files(ROOT, full, full=True))
            with self.assertRaisesRegex(ValueError, 'plan must match full'):
                collector.verify_native_bank(ROOT, other)

    def test_import_safety_loaded_source_closure_and_bounded_cli_only_use_git(self):
        actual_read = Path.read_text
        def no_bank_reads(path, *args, **options):
            self.assertNotIn(path.name, ('inputs.json', 'inputs_qualified.json', 'prior_suites.json', 'reader_controls_verified.json'))
            return actual_read(path, *args, **options)
        with patch.object(Path, 'read_text', no_bank_reads), patch.object(controls.reader, 'focused') as focused, \
                patch.object(controls.subprocess, 'Popen') as launch:
            namespace = runpy.run_path(str(ROOT / controls.MODULE))
        focused.assert_not_called()
        launch.assert_not_called()
        self.assertIn('falsify', namespace)
        loaded, pending = set(), [controls]
        while pending:
            module = pending.pop()
            path = Path(module.__file__).resolve()
            if not path.is_relative_to(ROOT): continue
            name = path.relative_to(ROOT).as_posix()
            if name in loaded: continue
            loaded.add(name)
            for value in vars(module).values():
                dependency = value if isinstance(value, ModuleType) else sys.modules.get(getattr(value, '__module__', ''))
                if dependency is not None and getattr(dependency, '__file__', None): pending.append(dependency)
        self.assertFalse(loaded - set(controls.SOURCE_FILES))
        actual = controls.subprocess.Popen
        def only_git(command, *args, **options):
            self.assertEqual(command[0], 'git')
            return actual(command, *args, **options)
        directory = self.work / 'command-controls'
        with patch.object(controls.subprocess, 'Popen', side_effect=only_git), \
                patch.object(controls.reader, 'focused') as focused, redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(controls.main(['--retained-controls', directory.relative_to(ROOT).as_posix()]), 0)
        focused.assert_not_called()
        report = json.loads(stdout.getvalue())
        self.assertEqual(report, json.loads((directory / 'verified.json').read_text()))
        self.assertEqual(controls.verified(ROOT, report), self.fixture.rows)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(controls.main(['--retained-controls', directory.relative_to(ROOT).as_posix()]), 1)
            self.assertEqual(controls.main(['--retained-controls', 'docs/forbidden']), 1)
        default = self.work / 'existing-native-controls'
        default.mkdir()
        path = default / 'reader_controls_verified.json'
        path.write_bytes(b'preserve original control proof')
        with patch.object(controls, 'OUT', default), patch.object(controls, 'focused') as focused, redirect_stderr(io.StringIO()):
            self.assertEqual(controls.main([]), 1)
        focused.assert_not_called()
        self.assertEqual(path.read_bytes(), b'preserve original control proof')
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            controls.main(['--unknown'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
