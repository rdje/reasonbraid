"""Custody controls for prune_adjacent_freeze.py and prune_adjacent_verify.py.

Explicit synthetic prior fixtures exercise metadata only. Actual retained-input
preflights are checked separately, without new native execution.
"""
import ast
import copy
import io
import json
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
import sys
import tempfile
from types import ModuleType
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_adjacent_freeze as freeze
import prune_adjacent_verify as verify
import test_prune_adjacent_expected_sources as fixtures


class PruneAdjacentOutputControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.AdjacentExpectedSourceControls.setUpClass()
        cls.fixture = fixtures.AdjacentExpectedSourceControls
        try:
            cls.plan_bytes = cls.fixture.encoded
            cls.plan = cls.fixture.rows
            cls.receipt = cls.fixture.receipt
            cls.collector_source = freeze.collector.prepare(ROOT, (cls.fixture.work / 'collector-source.json').relative_to(ROOT), cls.receipt)
            cls.bank = {'expected_source': cls.receipt, 'expected_manifest': cls.receipt['result'],
                        'expected_suites': cls.plan, 'collector_source': cls.collector_source,
                        'producers': freeze.producer_files(ROOT, cls.receipt, cls.collector_source)}
        except BaseException:
            cls.fixture.tearDownClass()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def test_real_preparation_writes_checked_plan_and_original_archive_custody(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-freeze-control-') as name:
            output = Path(name) / 'source.json'
            receipt = freeze.source_only(output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertFalse(receipt['native_qualification'])
            self.assertIn('no fresh native listing', receipt['scope'])
            self.assertEqual(len(receipt['source_inputs']), 20)
            self.assertNotIn(freeze.ORIGINAL_PLAN, receipt['source_inputs'])
            manifest = receipt['manifest']
            self.assertEqual(manifest, receipt['expected_source']['result'])
            self.assertEqual((ROOT / manifest['path']).read_bytes(), self.plan_bytes)
            verify.verify_manifest(ROOT, {'expected_source': receipt['expected_source'],
                'expected_manifest': manifest, 'expected_suites': self.plan,
                'producers': freeze.producer_files(ROOT, receipt['expected_source'], receipt['collector_source'])})
            archive_source = receipt['archive_source']
            source = {'archive': archive_source['archive'],
                'archive_source_inputs': archive_source['producer_inputs'],
                'historical_producers': {archive_source['archive']['path']:
                    {key: archive_source['archive'][key] for key in ('bytes', 'sha256')}}}
            self.assertEqual(freeze.bind_archive(ROOT, source), archive_source['archive'])
            for field in ('archive_source_inputs', 'archive'):
                changed = copy.deepcopy(source)
                if field == 'archive_source_inputs': changed[field].clear()
                else: changed[field]['bytes'] += 1
                with self.assertRaises(AssertionError):
                    freeze.bind_archive(ROOT, changed)
            raw = output.read_bytes()
            with self.assertRaises(ValueError): freeze.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), raw)

    def test_original_eight_observers_and_complete_source_bank_are_bound(self):
        registry = freeze.plans.registry
        original = registry.GitSources(ROOT, registry.resolve(ROOT, freeze.plans.UNIT))
        expected = {name for name in original.paths if name.startswith('docs/tasks/artifacts/peer-collab/prune_adjacent_') and name.endswith('.py')}
        self.assertEqual(set(freeze.OBSERVER_FILES), expected)
        self.assertEqual(len(freeze.OBSERVER_FILES), 8)
        helper = 'docs/tasks/artifacts/peer-collab/prune_adjacent_expected_sources.py'
        self.assertNotIn(helper, freeze.OBSERVER_FILES)
        self.assertIn(helper, self.bank['producers'])
        self.assertEqual(len(self.bank['producers']), 36)
        self.assertFalse(set(freeze.SOURCE_FILES) - self.bank['producers'].keys())
        for name, expected_pin in self.bank['producers'].items():
            self.assertEqual(freeze.pin(ROOT / name), expected_pin)
        def functions(text):
            return {node.name: ast.get_source_segment(text, node) for node in ast.parse(text).body
                    if isinstance(node, ast.FunctionDef)}
        old = functions(original.read('docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py').decode())
        current = functions((ROOT / 'docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py').read_text())
        for name in ('native', 'focused'):
            self.assertEqual(current[name], old[name], name)

    def test_verifier_requires_checked_receipt_exact_map_manifest_and_producers(self):
        verify.verify_manifest(ROOT, self.bank)
        for field, value in (('expected_source', {}), ('expected_manifest', {}), ('expected_suites', []), ('producers', {})):
            changed = copy.deepcopy(self.bank)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError): verify.verify_manifest(ROOT, changed)
        changed = copy.deepcopy(self.bank)
        changed['expected_source']['source']['retained_inputs'] = []
        with self.assertRaises(ValueError): verify.verify_manifest(ROOT, changed)
        path = ROOT / self.receipt['result']['path']
        raw = path.read_bytes()
        try:
            path.write_bytes(raw + b'changed')
            with self.assertRaises(ValueError): verify.verify_manifest(ROOT, self.bank)
        finally:
            path.write_bytes(raw)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-manifest-reader-') as name:
            link = Path(name) / 'linked.json'
            link.symlink_to(path)
            changed = copy.deepcopy(self.bank)
            changed['expected_manifest']['path'] = link.relative_to(ROOT).as_posix()
            with self.assertRaises(ValueError): verify.verify_manifest(ROOT, changed)

    def test_bad_custody_refuses_before_native_readbacks_or_existing_bank_writes(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-bank-refusal-') as name:
            directory = Path(name)
            (directory / 'inputs.json').write_text('{}')
            with patch.object(verify, 'OUT', directory), patch.object(verify, 'native') as native, \
                    patch.object(verify, 'focused') as focused, self.assertRaises(ValueError):
                verify.verify()
            native.assert_not_called()
            focused.assert_not_called()
            with patch.object(freeze, 'OUT', directory), patch.object(freeze, 'bind_archive') as archive, \
                    self.assertRaisesRegex(AssertionError, 'retain the earlier candidate'):
                freeze.freeze()
            archive.assert_not_called()
            self.assertEqual((directory / 'inputs.json').read_text(), '{}')

    def test_plan_failure_keeps_outer_unqualified_after_archive_success(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-freeze-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(freeze.plans, 'generate', side_effect=ValueError('controlled plan failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled plan failure'):
                freeze.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertNotIn('manifest', receipt)
            self.assertEqual(receipt['error'], 'controlled plan failure')

    def test_loaded_source_closure_and_bounded_consumers_only_use_git(self):
        loaded, pending = set(), [freeze, verify]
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
        self.assertFalse(loaded - set(freeze.SOURCE_FILES))
        actual = freeze.subprocess.Popen
        def only_git(command, *args, **options):
            self.assertEqual(command[0], 'git')
            return actual(command, *args, **options)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-consumer-cli-') as name:
            writer = Path(name) / 'writer.json'
            with patch.object(freeze.subprocess, 'Popen', side_effect=only_git), patch.object(freeze, 'freeze') as native, \
                    redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(freeze.main(['--source-only', writer.relative_to(ROOT).as_posix()]), 0)
            native.assert_not_called()
            self.assertEqual(json.loads(stdout.getvalue()), json.loads(writer.read_text()))
            output = Path(name) / 'reader.json'
            with patch.object(freeze.subprocess, 'Popen', side_effect=only_git), patch.object(verify, 'verify') as native, \
                    redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(verify.main(['--expectations-only', output.relative_to(ROOT).as_posix()]), 0)
            native.assert_not_called()
            self.assertEqual(json.loads(stdout.getvalue()), json.loads(output.with_name('reader.receipt.json').read_text()))
        with redirect_stderr(io.StringIO()):
            self.assertEqual(freeze.main(['--source-only', 'docs/forbidden.json']), 1)
            self.assertEqual(verify.main(['--expectations-only', 'docs/forbidden.json']), 1)
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            verify.main(['--final', '--expectations-only', 'target/conflict.json'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
