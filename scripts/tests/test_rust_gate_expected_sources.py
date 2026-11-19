"""Controls for rust_gate_expected_sources.py shared source/library custody.

Controlled prior fixtures test metadata only. Real historical-input generation
is measured separately, without invoking either Rust controller.
"""
import copy
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
from types import ModuleType
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import rust_gate_expected_sources as source
import adjudication_repair_rust as current
import test_prune_window_expectation_custody as fixtures


class RustGateSourceControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.PruneWindowCustodyControls.setUpClass()
        cls.fixture = fixtures.PruneWindowCustodyControls
        cls.work = cls.fixture.work
        try:
            cls.receipt = source.prepare(ROOT, (cls.work / 'rust-source.json').relative_to(ROOT))
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def sources(self):
        revision = source.library.registry.resolve(ROOT, source.UNIT)
        original = source.library.registry.GitSources(ROOT, revision).read(source.PRIOR).decode()
        return original, (ROOT / source.PRIOR).read_bytes().decode(), (ROOT / source.CURRENT).read_bytes().decode()

    def test_complete_current_source_contract_library_and_bound_files(self):
        values = source.verified(ROOT, self.receipt)
        self.assertEqual(len(values['named_results']), 298)
        self.assertEqual(list(values['named_results'].values()).count('ignored'), 4)
        self.assertEqual(len(self.receipt['source_inputs']), 27)
        self.assertFalse(self.receipt['native_qualification'])
        self.assertEqual(self.receipt['controller_source']['functions'], ['main', 'pin', 'verify'])
        self.assertEqual(self.receipt['controller_source']['entry_bridge'], source.library.registry.pin(source.GUARDED_ENTRY.encode()))
        self.assertEqual(self.receipt['controller_source'], source.controller_source(ROOT))
        files = source.producer_files(ROOT, self.receipt)
        self.assertEqual(len(files), 31)
        for name, expected in files.items():
            self.assertEqual(source.library.registry.pin((ROOT / name).read_bytes()), expected)
        self.assertEqual(current.copied_functions(), ['main', 'pin', 'verify'])

    def test_whole_prior_and_all_copied_functions_refuse_changes_and_duplicate_definitions(self):
        original, prior, copied = self.sources()
        self.assertEqual(prior, original[:-len(source.ORIGINAL_ENTRY)] + source.GUARDED_ENTRY)
        faults = [
            (original, prior + '# changed source\n', copied),
            (original, prior.replace('expectations.window_entry(ROOT, OUT, main)', 'main()'), copied),
            (original, prior.replace('\n', '\r\n'), copied),
            (original, original, copied),
            (original, prior.replace('import rust_gate_expected_sources as expectations', 'import os as expectations'), copied),
            (original, prior, copied.replace('code = child.wait()', 'code = 0', 1)),
            (original, prior, copied.replace("'historical_producers', 'producers'", "'historical_producers'", 1)),
            (original, prior, copied.replace('data = path.read_bytes()', "data = b''", 1)),
            (original, prior, copied + '\ndef pin(path):\n    return {}\n'),
            (original, prior, copied.replace('def main():', '@altered\ndef main():', 1)),
            (original, prior, copied + '\nasync def main():\n    pass\n'),
            (original, prior, copied + '\nclass main:\n    pass\n'),
            (original, prior, copied + '\nmain = lambda: 0\n'),
            (original, prior, copied + '\nfrom unrelated import main\n'),
            (original, prior, copied.replace('def main():', 'def missing_main():', 1)),
            (original, prior, copied.replace('\n', '\r\n')),
            (original, prior, 'not Python !'),
        ]
        for arguments in faults:
            with self.assertRaises(ValueError):
                source.controller_contract(*arguments)

    def test_metadata_source_library_data_and_paired_receipt_faults_refuse(self):
        for field, value in (('format_version', True), ('format_version', 1), ('qualified', 1), ('native_qualification', True),
                             ('source_inputs', {}), ('controller_source', {}), ('library_source', {}),
                             ('scope', 'other'), ('work', 'target/unrelated'), ('receipt', 'target/missing.json')):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                source.verified(ROOT, changed)
        for name in (self.receipt['receipt'], self.receipt['library_source']['result']['path'],
                     self.receipt['library_source']['receipt']):
            path = ROOT / name
            raw = path.read_bytes()
            try:
                path.write_bytes(raw + b' ')
                with self.assertRaises(ValueError):
                    source.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(raw)
        saved = (ROOT / self.receipt['receipt']).read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh shared Rust'):
            source.prepare(ROOT, self.receipt['receipt'])
        self.assertEqual((ROOT / self.receipt['receipt']).read_bytes(), saved)

    def test_missing_retained_or_controller_source_and_late_change_stay_unqualified(self):
        output = self.work / 'missing-rust-library.json'
        missing = dict(source.library.PRIOR_NATIVE, path=(self.work / 'missing-prior.log').relative_to(ROOT).as_posix())
        with patch.object(source.library, 'PRIOR_NATIVE', missing), self.assertRaises(ValueError):
            source.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertNotIn('library_source', failed)
        output = self.work / 'bad-controller.json'
        with patch.object(source, 'controller_source', side_effect=ValueError('controlled source refusal')), \
                self.assertRaisesRegex(ValueError, 'controlled source refusal'):
            source.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertNotIn('library_source', failed)
        output = self.work / 'late-controller.json'
        before = source.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after[source.CURRENT]['sha256'] = '0' * 64
        with patch.object(source, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'changed during preparation'):
            source.prepare(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(failed['library_source']['qualified'])
        with self.assertRaises(ValueError):
            source.verified(ROOT, failed)

    def test_loaded_source_closure_and_standalone_cli_never_invoke_a_controller(self):
        loaded, pending = set(), [source]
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
        actual_popen = source.subprocess.Popen
        def only_git(command, *arguments, **options):
            self.assertEqual(command[0], 'git', 'source/library generation may not invoke a controller or Cargo')
            return actual_popen(command, *arguments, **options)
        output = self.work / 'command-source.json'
        with patch.object(source.subprocess, 'Popen', side_effect=only_git), redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(source.main([output.relative_to(ROOT).as_posix()]), 0)
        self.assertEqual(json.loads(stdout.getvalue()), json.loads(output.read_text()))
        for arguments in ([], ['--unknown']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                source.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(source.main(['docs/forbidden.json']), 1)


if __name__ == '__main__':
    unittest.main()
