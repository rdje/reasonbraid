"""Controls for shared Rust custody, adjudication_repair_rust.py and prune_window_repair_rust_gates.py.

Synthetic prior framing exercises predicates only; actual retained logs are
checked separately. No test invokes Cargo, an observer or a native controller.
"""
import ast
import copy
from contextlib import ExitStack, redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import rust_gate_expected_sources as source
import adjudication_repair_rust as current
import test_prune_window_expectation_custody as fixtures


class SharedRustCustodyControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.PruneWindowCustodyControls.setUpClass()
        cls.fixture = fixtures.PruneWindowCustodyControls
        cls.work = cls.fixture.work
        try:
            cls.receipt = source.prepare(ROOT, (cls.work / 'shared.json').relative_to(ROOT))
            cls.values = source.verified(ROOT, cls.receipt)
            cls.bank = dict(cls.fixture.bank, rust_expected_source=cls.receipt,
                            rust_expected=cls.values['named_results'], producers=source.producer_files(ROOT, cls.receipt))
            prior = cls.work / 'controlled-rust-prior'
            prior.mkdir()
            logs = {'strict_clippy': b'    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.1s\n',
                    'library': (''.join(f'test {name} ... {value}\n' for name, value in cls.values['named_results'].items())
                        + 'test result: ok. 294 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out;\n').encode(),
                    'fmt': b''}
            gates = []
            for name, command in current.COMMANDS:
                path = prior / (name + '.log')
                path.write_bytes(logs[name])
                gates.append(dict(gate=name, argv=command, environment={'CARGO_BUILD_JOBS': '1'},
                    state='completed', returncode=0, started_at='2026-01-01T00:00:00+00:00',
                    finished_at='2026-01-01T00:00:01+00:00', elapsed_seconds=1,
                    output=dict(path=path.relative_to(ROOT).as_posix(), **current.pin(path))))
            for index, row in enumerate(gates):
                row['started_at'] = f'2026-01-01T00:00:0{index * 2}+00:00'
                row['finished_at'] = f'2026-01-01T00:00:0{index * 2 + 1}+00:00'
            (prior / 'rust_gates.json').write_text(json.dumps(gates))
            (prior / 'rust_verified.json').write_text(json.dumps(dict(returncode=0, library=cls.values, gates=gates)))
            cls.prior = prior
            cls.retained = {name: current.pin(prior / name) for name in current.RETAINED}
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def controlled_prior(self):
        stack = ExitStack()
        stack.enter_context(patch.object(current, 'PRIOR', self.prior))
        stack.enter_context(patch.object(current, 'RETAINED', self.retained))
        return stack

    def test_complete_frozen_functions_and_fifteen_predicates_stay_exact(self):
        registry = source.library.registry
        revision = registry.resolve(ROOT, 'REASONBRAID-REPAIR-0759')
        old = registry.GitSources(ROOT, revision).read(source.CURRENT).decode()
        new = (ROOT / source.CURRENT).read_bytes().decode()
        def selected(text):
            return {node.name: ast.get_source_segment(text, node) for node in ast.parse(text).body
                    if isinstance(node, ast.FunctionDef)}
        original, actual = selected(old), selected(new)
        for name in ('pin', 'verify', 'main', 'check', 'falsify'):
            self.assertEqual(actual[name], original[name], name)
        self.assertEqual(current.copied_functions(), ['main', 'pin', 'verify'])
        self.assertEqual(source.verify_bank(ROOT, self.bank), self.values)
        self.assertEqual(len(self.bank['producers']), 31)

    def test_missing_changed_receipt_suite_or_producer_refuses_before_controller(self):
        faults = [{}]
        for field, value in (('rust_expected_source', {}), ('rust_expected', {}), ('producers', {})):
            changed = copy.deepcopy(self.bank)
            changed[field] = value
            faults.append(changed)
        changed = copy.deepcopy(self.bank)
        changed['rust_expected_source']['format_version'] = 1
        faults.append(changed)
        for index, bank in enumerate(faults):
            directory = self.work / f'window-refusal-{index}'
            directory.mkdir()
            (directory / 'inputs.json').write_text(json.dumps(bank))
            controller = Mock(side_effect=AssertionError('native controller must not start'))
            with redirect_stderr(io.StringIO()):
                self.assertEqual(source.window_entry(ROOT, directory, controller, []), 1)
            controller.assert_not_called()
        directory = self.work / 'window-accepted'
        directory.mkdir()
        (directory / 'inputs.json').write_text(json.dumps(self.bank))
        controller = Mock(return_value=7)
        self.assertEqual(source.window_entry(ROOT, directory, controller, []), 7)
        controller.assert_called_once_with()
        # The callback here is only a mock, never a native success.
        changed = copy.deepcopy(self.bank)
        changed['expected_suites'] = []
        (directory / 'inputs.json').write_text(json.dumps(changed))
        controller.reset_mock()
        with redirect_stderr(io.StringIO()):
            self.assertEqual(source.window_entry(ROOT, directory, controller, []), 1)
        controller.assert_not_called()

    def test_adjudication_guards_run_before_observer_and_all_native_readbacks(self):
        bad = {'rust_expected_source': {}}
        for function in (current.run, current.close, current.final):
            with patch.object(current, 'read', return_value=bad), patch.object(current, 'processes') as observer, \
                    patch.object(current, 'verify') as generic, self.assertRaises(ValueError):
                function()
            observer.assert_not_called()
            generic.assert_not_called()
        with patch.object(current, 'read', return_value=bad), patch.object(Path, 'is_file', return_value=True), \
                patch.object(current, 'verify') as generic, self.assertRaises(ValueError):
            current.qualify()
        generic.assert_not_called()
        with patch.object(current, 'OUT', self.work), patch.object(current, 'copied_functions') as copied, \
                self.assertRaisesRegex(AssertionError, 'preserve existing'):
            current.seal()
        copied.assert_not_called()
        # A valid library bank still cannot bypass adjudication's independent PG custody.
        required = Mock(side_effect=ValueError('controlled missing PG custody'))
        with patch.object(current.runpy, 'run_path', return_value={'check_custody': required}), \
                self.assertRaisesRegex(ValueError, 'missing PG custody'):
            current.custody(self.bank)
        required.assert_called_once_with(self.bank)

    def test_retained_controls_preserve_all_fifteen_faults_and_bind_custody(self):
        directory = self.work / 'retained-positive'
        with self.controlled_prior(), redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(current.controls(directory.relative_to(ROOT)), 0)
            report = json.loads((directory / 'verified.json').read_text())
            self.assertEqual(json.loads(stdout.getvalue()), report)
            self.assertEqual(current.verify_controls(json.loads(stdout.getvalue())), self.values['named_results'])
            reordered = dict(reversed(list(report.items())))
            self.assertEqual(current.verify_controls(reordered), self.values['named_results'])
            self.assertEqual(current.verify_controls(report), self.values['named_results'])
            self.assertEqual(len(report['copied_faults']), 15)
            self.assertEqual(report['copied_faults'][-5:], ['library_name', 'library_ignore', 'library_summary', 'fmt_output', 'lint_warning'])
            self.assertFalse(report['native_qualification'])
            self.assertEqual(len(report['producer_inputs']), 27)
            for field, value in (('qualified', 1), ('returncode', False), ('native_qualification', True),
                                 ('expected_source', {}), ('retained_inputs', {}), ('copied_faults', []),
                                 ('producer_inputs', {}), ('copied_functions', [])):
                changed = copy.deepcopy(report)
                changed[field] = value
                with self.subTest(field=field), self.assertRaises((ValueError, AssertionError)):
                    current.verify_controls(changed)
            for path in (directory / 'verified.json', directory / 'producer.py', directory / 'synthetic_gate_rows.json', self.prior / 'library.log'):
                raw = path.read_bytes()
                try:
                    path.write_bytes(raw + b' ')
                    with self.assertRaises((ValueError, AssertionError)):
                        current.verify_controls(report)
                finally:
                    path.write_bytes(raw)
            before = (directory / 'verified.json').read_bytes()
            with self.assertRaisesRegex(ValueError, 'fresh retained'):
                current.controls(directory.relative_to(ROOT))
            self.assertEqual(before, (directory / 'verified.json').read_bytes())

    def test_failed_controls_retain_unqualified_receipt_and_no_native_launch(self):
        directory = self.work / 'retained-missing'
        altered = copy.deepcopy(self.retained)
        altered['library.log']['sha256'] = '0' * 64
        with self.controlled_prior(), patch.object(current, 'RETAINED', altered), self.assertRaises(ValueError):
            current.controls(directory.relative_to(ROOT))
        failed = json.loads((directory / 'verified.json').read_text())
        self.assertFalse(failed['qualified'])
        self.assertEqual(failed['returncode'], 1)
        directory = self.work / 'retained-late'
        actual = current.control_contents
        def fail_late(report):
            actual(report)
            raise ValueError('controlled late input drift')
        with self.controlled_prior(), patch.object(current, 'control_contents', side_effect=fail_late), \
                self.assertRaisesRegex(ValueError, 'late input drift'):
            current.controls(directory.relative_to(ROOT))
        failed = json.loads((directory / 'verified.json').read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['expected_source']['qualified'])

    def test_bounded_dispatch_never_reads_native_bank_or_invokes_cargo(self):
        actual = source.subprocess.Popen
        def only_git(command, *args, **kwargs):
            self.assertEqual(command[0], 'git')
            return actual(command, *args, **kwargs)
        output = self.work / 'adjudication-preflight.json'
        with patch.object(source.subprocess, 'Popen', side_effect=only_git), patch.object(current, 'run') as native, \
                redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(current.dispatch(['--expectations-only', output.relative_to(ROOT).as_posix()]), 0)
        native.assert_not_called()
        self.assertEqual(json.loads(stdout.getvalue()), json.loads(output.read_text()))
        controller = Mock()
        output = self.work / 'window-preflight.json'
        with redirect_stdout(io.StringIO()):
            self.assertEqual(source.window_entry(ROOT, self.work / 'no-bank', controller,
                ['--expectations-only', output.relative_to(ROOT).as_posix()]), 0)
        controller.assert_not_called()
        for arguments in ([], ['--unknown'], ['run', '--expectations-only', 'target/conflict.json']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                current.dispatch(arguments)
            self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(current.dispatch(['--expectations-only', 'docs/forbidden.json']), 1)


if __name__ == '__main__':
    unittest.main()
