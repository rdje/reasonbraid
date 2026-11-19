"""Controls for prune_adjacent_expected_sources.py source/retained-input custody.

Synthetic prior logs test metadata only. Actual retained-input generation is
measured separately; these controls never execute Rust or PostgreSQL.
"""
import copy
from contextlib import ExitStack, redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
from types import ModuleType
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_adjacent_expected_sources as source


class AdjacentExpectedSourceControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.stack = ExitStack()
        try:
            cls.work = Path(cls.stack.enter_context(tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='adjacent-plan-controls-')))
            rows, selected = [], []
            for index, (suite, count, _, _) in enumerate(source.PRIOR, 1):
                names = [f'controlled::{suite}::{number:03}' for number in range(count)]
                raw = (''.join(f'test {name} ... ' + ('diagnostic detail\n' if number < 2 else '') + 'ok\n'
                    for number, name in enumerate(names))
                    + f'test result: ok. {count} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n').encode()
                path = cls.work / f'command-{index}.log'
                path.write_bytes(raw)
                pin = source.registry.pin(raw)
                selected.append((suite, count, pin['bytes'], pin['sha256']))
                rows.append(dict(suite=suite, summary=['ok', str(count), '0', '0', '0', '0'],
                    named_results=dict.fromkeys(names, 'ok'),
                    previous_raw=dict(path=path.relative_to(ROOT).as_posix(), **pin)))
            view = source.registry.GitSources(ROOT, source.registry.resolve(ROOT, source.UNIT))
            for suite, count, size, digest in source.ADDED:
                path = source.registry.TEST_ROOT + suite + '.rs'
                values = source.registry.enumerate_tests(view.read, view.paths, path)
                assert len(values) == count
                rows.append(dict(suite=suite, summary=['ok', str(count), '0', '0', '0', '0'],
                    named_results={name: values[name] for name in sorted(values)},
                    population_source=dict(path=path, bytes=size, sha256=digest)))
            cls.encoded = (json.dumps(rows, indent=2) + '\n').encode()
            cls.stack.enter_context(patch.object(source, 'PRIOR', tuple(selected)))
            cls.stack.enter_context(patch.object(source, 'PRIOR_DIRECTORY', cls.work.relative_to(ROOT).as_posix()))
            cls.stack.enter_context(patch.object(source, 'EXPECTED', source.registry.pin(cls.encoded)))
            cls.receipt = source.generate(ROOT, (cls.work / 'positive.json').relative_to(ROOT))
            cls.rows = rows
        except BaseException:
            cls.stack.close()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.stack.close()

    def test_actual_recipe_joins_all_sources_and_retained_inputs(self):
        self.assertEqual(source.verified(ROOT, self.receipt), self.rows)
        self.assertEqual(sum(len(row['named_results']) for row in self.rows), 260)
        self.assertEqual(len(self.rows), 11)
        self.assertEqual(set(self.receipt['source']['files']), {
            source.registry.TEST_ROOT + name for name in ('node_inbox.rs', 'node_work.rs',
                'support/mod.rs', 'support/cleanup.rs')})
        self.assertEqual(len(self.receipt['source']['retained_inputs']), 9)
        self.assertEqual(len(self.receipt['producer_inputs']), 15)
        self.assertFalse(self.receipt['native_qualification'])
        files = source.producer_files(ROOT, self.receipt)
        self.assertEqual(len(files), 26)
        for name, expected in files.items():
            self.assertEqual(source.registry.pin((ROOT / name).read_bytes()), expected)
        self.assertEqual((ROOT / self.receipt['result']['path']).read_bytes(), self.encoded)
        self.assertEqual(source.verified(ROOT, dict(reversed(list(self.receipt.items())))), self.rows)

    def test_framed_parser_preserves_intervening_diagnostics_and_refuses_faults(self):
        raw = (self.work / 'command-1.log').read_bytes()
        expected = self.rows[0]
        self.assertEqual(source.retained_population(raw, 26), {key: expected[key] for key in ('summary', 'named_results')})
        name = next(iter(expected['named_results'])).encode()
        faults = [raw.replace(b'26 passed', b'27 passed'), raw.replace(b'test result:', b'missing summary:'),
            raw + b'test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n',
            raw.replace(b'... diagnostic detail\nok', b'... diagnostic detail\nFAILED', 1),
            raw.replace(b'... diagnostic detail\nok', b'... diagnostic detail\nignored', 1),
            raw.replace(b'... diagnostic detail\nok', b'... diagnostic detail\nok\nok', 1),
            raw.replace(b'test ' + name + b' ... diagnostic detail\nok\n', b'', 1),
            b'test ' + name + b' ... ok\n' + raw, raw + b'warning: copied warning\n']
        for faulty in faults:
            with self.assertRaises((ValueError, AssertionError)):
                source.retained_population(faulty, 26)

    def test_receipt_provenance_data_and_paired_custody_faults_refuse(self):
        for field, value in (('format_version', True), ('qualified', 1), ('native_qualification', True),
                             ('scope', 'other'), ('original_filename', 'other.json'), ('producer_inputs', {}),
                             ('source', {}), ('result', {}), ('receipt', 'target/missing.json')):
            changed = copy.deepcopy(self.receipt)
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                source.verified(ROOT, changed)
        for name in (self.receipt['result']['path'], self.receipt['receipt']):
            path = ROOT / name
            raw = path.read_bytes()
            try:
                path.write_bytes(raw + b' ')
                with self.assertRaises(ValueError):
                    source.verified(ROOT, self.receipt)
            finally:
                path.write_bytes(raw)
        original = (ROOT / self.receipt['receipt']).read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh adjacent'):
            source.generate(ROOT, self.receipt['result']['path'])
        self.assertEqual(original, (ROOT / self.receipt['receipt']).read_bytes())

    def test_missing_altered_or_linked_prior_and_wrong_named_source_refuse(self):
        path = self.work / 'command-1.log'
        raw = path.read_bytes()
        saved = self.work / 'retained-first.log'
        for index, fault in enumerate(('missing', 'altered', 'linked')):
            output = self.work / f'bad-prior-{index}.json'
            try:
                if fault == 'altered':
                    path.write_bytes(raw + b' ')
                else:
                    path.rename(saved)
                    if fault == 'linked': path.symlink_to(saved)
                with self.assertRaises((OSError, ValueError)):
                    source.generate(ROOT, output.relative_to(ROOT))
                receipt = json.loads(output.with_name(output.stem + '.receipt.json').read_text())
                self.assertFalse(receipt['qualified'])
                self.assertFalse(output.exists())
            finally:
                if path.is_symlink(): path.unlink()
                if saved.exists(): saved.rename(path)
                else: path.write_bytes(raw)
        for label, attribute, value in (
            ('source', 'UNIT', 'REASONBRAID-REPAIR-0758'),
            ('selection', 'PRIOR', source.PRIOR[:-1]),
            ('identity', 'EXPECTED', dict(source.EXPECTED, sha256='0' * 64))):
            output = self.work / f'bad-{label}.json'
            with patch.object(source, attribute, value), self.assertRaises(ValueError):
                source.generate(ROOT, output.relative_to(ROOT))
            self.assertFalse(json.loads(output.with_name(output.stem + '.receipt.json').read_text())['qualified'])

    def test_late_source_or_retained_change_keeps_outer_unqualified(self):
        before = source.producer_inputs(ROOT)
        after = copy.deepcopy(before)
        after[source.SOURCE_FILES[-1]]['sha256'] = '0' * 64
        output = self.work / 'late-source.json'
        with patch.object(source, 'producer_inputs', side_effect=[before, before, after]), \
                self.assertRaisesRegex(ValueError, 'changed during generation'):
            source.generate(ROOT, output.relative_to(ROOT))
        failed = json.loads(output.with_name(output.stem + '.receipt.json').read_text())
        self.assertFalse(failed['qualified'])
        self.assertTrue(output.exists())
        actual = source.population
        path = self.work / 'command-1.log'
        raw = path.read_bytes()
        def drift(root):
            value = actual(root)
            path.write_bytes(raw + b' ')
            return value
        output = self.work / 'late-raw.json'
        try:
            with patch.object(source, 'population', side_effect=drift), self.assertRaises(ValueError):
                source.generate(ROOT, output.relative_to(ROOT))
            self.assertFalse(json.loads(output.with_name(output.stem + '.receipt.json').read_text())['qualified'])
        finally:
            path.write_bytes(raw)

    def test_loaded_closure_and_bounded_cli_only_use_git_subprocesses(self):
        loaded, pending = set(), [source]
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
        self.assertFalse(loaded - set(source.producer_inputs(ROOT)))
        actual = source.subprocess.Popen
        def only_git(command, *args, **options):
            self.assertEqual(command[0], 'git')
            return actual(command, *args, **options)
        output = self.work / 'command.json'
        with patch.object(source.subprocess, 'Popen', side_effect=only_git), redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(source.main([output.relative_to(ROOT).as_posix()]), 0)
        receipt = json.loads(stdout.getvalue())
        self.assertEqual(receipt, json.loads(output.with_name('command.receipt.json').read_text()))
        self.assertEqual(source.verified(ROOT, receipt), self.rows)
        for args in ([], ['--unknown']):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                source.main(args)
            self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(source.main(['docs/forbidden.json']), 1)


if __name__ == '__main__':
    unittest.main()
