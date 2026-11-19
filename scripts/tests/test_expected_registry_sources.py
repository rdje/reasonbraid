"""Authored-source and custody controls for expected_registry_sources.py."""
from contextlib import redirect_stderr, redirect_stdout
from copy import deepcopy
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
import expected_registry_sources as registry


class ExpectedRegistryControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='expected-registry-controls-')
        cls.work = Path(cls.temporary.name)
        cls.receipts = {name: registry.generate(ROOT, (cls.work / (name + '.json')).relative_to(ROOT), name)
                        for name in registry.PROFILES}

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_all_seven_actual_profiles_exact_sources_outcomes_and_historical_order(self):
        counts = {'plain-repaired': 73, 'duplicate-repaired': 80, 'prune-repaired': 87,
                  'adjudication-repaired': 94, 'duplicate-original': 77, 'prune-original': 84,
                  'window-original': 19}
        failures = 0
        for name, count in counts.items():
            with self.subTest(profile=name):
                receipt = self.receipts[name]
                values = registry.verified(ROOT, receipt, name)
                self.assertEqual(len(values), count)
                self.assertFalse(receipt['native_qualification'])
                self.assertEqual(len(receipt['producer_inputs']), 13)
                failures += sum(value == 'FAILED' for value in values.values())
                selected = registry.PROFILES[name]
                self.assertEqual(registry.pin((ROOT / receipt['result']['path']).read_bytes()),
                    {'bytes': selected['size'], 'sha256': selected['digest']})
                if selected['recipe'] is not None:
                    prefix = selected['recipe'].MODULE + '::'
                    old = sorted(case for case in values if not case.startswith(prefix))
                    new = sorted(case for case in values if case.startswith(prefix))
                    self.assertEqual(list(values), old + new)
                    self.assertEqual(len(new), 7 if name == 'window-original' else 4)
                else:
                    self.assertEqual(list(values), sorted(values))
                if name != 'window-original':
                    self.assertTrue(any('/src/authority/transaction.rs' in path
                        for source in receipt['source']['authored_sources'].values() for path in source['files']))
                else:
                    self.assertEqual(set(receipt['source']['authored_sources']),
                        {'REASONBRAID-DOC-0301', 'REASONBRAID-REPAIR-0758'})
        self.assertEqual(failures, 7)

    def census(self, bodies, path=None):
        path = path or registry.TEST_ROOT + 'root.rs'
        return registry.enumerate_tests(bodies.__getitem__, set(bodies), path)

    def test_real_attributes_and_explicit_or_ordinary_module_namespaces(self):
        base = registry.TEST_ROOT
        bodies = {
            base + 'root.rs': b'''// #[test] fn fake_comment() {}
const TEXT: &str = r#"#[test] fn fake_string() {}"#;
#[path = "../src/authority/helper.rs"] mod owned;
mod normal;
#[tokio::test(flavor = "multi_thread")] async fn root_case() {}
''',
            registry.SERVER_ROOT + 'src/authority/helper.rs': b'#[test] fn owned_case() {}\n',
            base + 'normal.rs': b'mod leaf;\n#[test] fn normal_case() {}\n',
            base + 'normal/leaf.rs': b'#[test] fn leaf_case() {}\n',
        }
        self.assertEqual(self.census(bodies), {'root_case': 'ok', 'owned::owned_case': 'ok',
            'normal::normal_case': 'ok', 'normal::leaf::leaf_case': 'ok'})
        bodies[base + 'normal/mod.rs'] = bodies[base + 'normal.rs']
        with self.assertRaisesRegex(ValueError, 'one available external'):
            self.census(bodies)

    def test_ambiguous_conditional_ignored_nested_and_escaping_sources_refuse(self):
        base = registry.TEST_ROOT
        with self.assertRaisesRegex(ValueError, 'owned server source'):
            registry.source_path(None)
        with self.assertRaisesRegex(ValueError, 'profile required'):
            registry.profile([])
        variants = [
            b'#[test] fn duplicate() {}\n#[test] fn duplicate() {}\n',
            b'#[test]\n#[ignore]\nfn ignored() {}\n',
            b'#[cfg(unix)]\n#[test] fn conditional() {}\n',
            b'#[cfg(unix)]\n#[path = "leaf.rs"] mod leaf;\n',
            b'mod inner { #[test] fn inline() {} }\n',
            b'fn outer() { #[test] fn nested() {} }\n',
            b'#[path = "../../../outside.rs"] mod outside;\n',
            b'#[path = "root.rs"] mod cycle;\n',
            b'mod missing;\n',
            b'#[test] fn r#unsupported() {}\n',
            b'#[test] fn unbalanced() {\n',
        ]
        for body in variants:
            with self.subTest(source=body), self.assertRaises((ValueError, AssertionError)):
                self.census({base + 'root.rs': body, base + 'leaf.rs': b'#[test] fn child() {}'})
        with self.assertRaisesRegex(ValueError, 'nested implicit'):
            self.census({base + 'root.rs': b'#[path = "leaf.rs"] mod leaf;',
                         base + 'leaf.rs': b'mod deeper;', base + 'leaf/deeper.rs': b'#[test] fn child() {}'})

    def test_changed_receipt_profiles_sources_and_output_custody_refuse(self):
        original = self.receipts['plain-repaired']
        for field, value in [('format_version', True), ('qualified', False), ('native_qualification', True),
                             ('profile', 'prune-repaired'), ('original_filename', 'other.json'),
                             ('source', {}), ('producer_inputs', {}), ('receipt', 'target/other.receipt.json')]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                changed = deepcopy(original)
                changed[field] = value
                registry.verified(ROOT, changed, 'plain-repaired')
        for field, value in [('path', 'docs/not-a-target.json'), ('bytes', True), ('sha256', '0' * 64)]:
            with self.subTest(entry=field), self.assertRaises(ValueError):
                changed = deepcopy(original)
                changed['result'][field] = value
                registry.verified(ROOT, changed, 'plain-repaired')
        changed = deepcopy(original)
        linked = self.work / 'linked.json'
        linked.symlink_to(ROOT / original['result']['path'])
        changed['result']['path'] = linked.relative_to(ROOT).as_posix()
        with self.assertRaisesRegex(ValueError, 'regular same-volume'):
            registry.verified(ROOT, changed, 'plain-repaired')

    def test_paired_files_are_immutable_and_report_bytes_are_authenticated(self):
        output = self.work / 'custody.json'
        receipt = registry.generate(ROOT, output.relative_to(ROOT), 'window-original')
        paired = ROOT / receipt['receipt']
        before = output.read_bytes(), paired.read_bytes()
        with self.assertRaisesRegex(ValueError, 'fresh registry'):
            registry.generate(ROOT, output.relative_to(ROOT), 'window-original')
        self.assertEqual((output.read_bytes(), paired.read_bytes()), before)
        output.write_bytes(before[0] + b' ')
        with self.assertRaisesRegex(ValueError, 'output identity changed'):
            registry.verified(ROOT, receipt, 'window-original')
        output.write_bytes(before[0])
        paired.write_bytes(before[1] + b' ')
        with self.assertRaisesRegex(ValueError, 'output identity changed'):
            registry.verified(ROOT, receipt, 'window-original')

    def test_missing_authored_revision_retains_failure_before_result_output(self):
        output = self.work / 'missing-source.json'
        with patch.object(registry, 'resolve', side_effect=ValueError('controlled missing authored revision')), \
                self.assertRaisesRegex(ValueError, 'controlled missing authored revision'):
            registry.generate(ROOT, output.relative_to(ROOT), 'plain-repaired')
        self.assertFalse(output.exists())
        failed = json.loads(output.with_name('missing-source.receipt.json').read_text())
        self.assertFalse(failed['qualified'])
        self.assertFalse(failed['native_qualification'])
        self.assertEqual(failed['error'], 'controlled missing authored revision')

    def test_loaded_owned_dependency_closure_and_late_producer_change(self):
        loaded, pending = set(), [registry]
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
        self.assertFalse(loaded - set(registry.producer_inputs(ROOT)))
        output = self.work / 'changed-producer.json'
        before = registry.producer_inputs(ROOT)
        after = deepcopy(before)
        after['.githooks/check_source_reviews.py']['sha256'] = '0' * 64
        with patch.object(registry, 'producer_inputs', side_effect=[before, after]), \
                self.assertRaisesRegex(ValueError, 'producers changed'):
            registry.generate(ROOT, output.relative_to(ROOT), 'plain-repaired')
        failed = json.loads(output.with_name('changed-producer.receipt.json').read_text())
        self.assertFalse(failed['qualified'])
        self.assertEqual(registry.pin(output.read_bytes()),
            {'bytes': registry.PROFILES['plain-repaired']['size'], 'sha256': registry.PROFILES['plain-repaired']['digest']})
        with self.assertRaises(ValueError):
            registry.verified(ROOT, failed, 'plain-repaired')

    def test_cli_json_output_and_usage_refusals(self):
        with patch.object(registry, 'generate', return_value={'qualified': True, 'native_qualification': False}) as generate, \
                redirect_stdout(io.StringIO()) as output:
            self.assertEqual(registry.main(['plain-repaired', 'target/fresh.json']), 0)
            generate.assert_called_once_with(ROOT, 'target/fresh.json', 'plain-repaired')
            self.assertFalse(json.loads(output.getvalue())['native_qualification'])
        for arguments in ([], ['plain-repaired'], ['unknown', 'target/fresh.json']):
            with self.subTest(arguments=arguments), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
                registry.main(arguments)
            self.assertEqual(refused.exception.code, 2)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(registry.main(['plain-repaired', 'docs/refused.json']), 1)


if __name__ == '__main__':
    unittest.main()
