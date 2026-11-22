"""Actual source reads and falsified closed mailbox source-review records."""
import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import check_mailbox_worker_sources as module


class MailboxWorkerSourceRecordControls(unittest.TestCase):
    def test_native_loader_adds_the_complete_fixed_native_dependency_set(self):
        bodies = {name: (ROOT / name).read_bytes() for name in module.NATIVE_INPUTS}
        bodies[module.ENTRYPOINT] = b'import harness_native_file\n'
        bodies['scripts/build_native_owned_files.py'] = b'RECIPE = 1\n'
        bodies['scripts/project_env.py'] = b'LAUNCHER = 1\n'
        original = module.snapshot(set(bodies), set(bodies), bodies.__getitem__)
        self.assertTrue(set(module.NATIVE_INPUTS) <= original['sources'].keys())
        changed = dict(bodies)
        changed['scripts/harness_native_owned_fd.c'] += b'\n/* changed */\n'
        self.assertTrue(module.breaches(original, module.snapshot(set(changed), set(changed), changed.__getitem__)))
        del changed['scripts/harness_native_owned_fd.c']
        with self.assertRaises(ValueError):
            module.snapshot(set(changed), set(changed), changed.__getitem__)

    def test_archived_literal_contract_is_data_and_retains_original_bounds(self):
        source = Path(module.__file__).read_bytes()
        contract = module.authored_contract(source + b'\nraise AssertionError("never execute archived code")\n')
        bodies = {module.ENTRYPOINT: b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
        inventory = set(bodies)
        expected = module._snapshot(inventory, inventory, bodies.__getitem__,
                                    contract['ENTRYPOINT'], contract['SCOPE'], contract)
        self.assertEqual(expected, module.snapshot(inventory, inventory, bodies.__getitem__))
        with patch.object(module, 'SCOPE', 'unreviewed'):
            self.assertTrue(module.breaches(expected, module.snapshot(inventory, inventory, bodies.__getitem__)))
        with patch.object(module, 'MAX_NAMESPACE', 1):
            with self.assertRaises(ValueError):
                module.snapshot(inventory, inventory, bodies.__getitem__)
            self.assertEqual(expected, module._snapshot(inventory, inventory, bodies.__getitem__,
                                                        contract['ENTRYPOINT'], contract['SCOPE'], contract))
        self.assertEqual(contract['MAX_SOURCE_BYTES'], 1_048_576)
        self.assertEqual(contract['MAX_RECORD_BYTES'], 262_144)
        for before, after in [(b'RECORD_VERSION = 1', b'RECORD_VERSION = True'),
                              (b'MAX_FILES = 128', b'MAX_FILES = int("128")')]:
            with self.subTest(declaration=before), self.assertRaises(ValueError):
                module.authored_contract(source.replace(before, after))

    def test_reviewed_view_keeps_the_two_closures_and_complete_search_namespace_distinct(self):
        bodies = {'scripts/check_mailbox_worker_sources.py': Path(module.__file__).read_bytes(),
                  module.ENTRYPOINT: b'import old_helper\n', module.CONSUMER_ENTRYPOINT: b'import new_helper\n',
                  'scripts/old_helper.py': b'OLD = 1\n', 'scripts/new_helper.py': b'NEW = 1\n',
                  'scripts/unrelated.so': b'never loaded'}
        inventory = set(bodies)
        view = SimpleNamespace(paths=inventory, read=bodies.__getitem__, inventory=lambda *_args, **_kwargs: inventory)
        prepared, prepared_contract = module.collect_reviewed(view, 'mailbox_worker')
        consumed, consumed_contract = module.collect_reviewed(view, 'mailbox_source_worker')
        self.assertEqual(prepared_contract, consumed_contract)
        self.assertEqual(set(prepared['sources']), {module.ENTRYPOINT, 'scripts/old_helper.py'})
        self.assertEqual(set(consumed['sources']), {module.CONSUMER_ENTRYPOINT, 'scripts/new_helper.py'})
        self.assertEqual(prepared['namespace'], sorted(inventory))
        self.assertEqual(consumed['namespace'], prepared['namespace'])
        self.assertTrue(module.breaches(prepared, consumed))
        with self.assertRaisesRegex(ValueError, 'fixed mailbox review profile'):
            module.collect_reviewed(view, 'caller-selected')

    def test_consumer_closure_starts_at_actual_main_without_replacing_preparation_record(self):
        bodies = {module.ENTRYPOINT:b'import old_helper\n', module.CONSUMER_ENTRYPOINT:b'import new_helper\n',
            'scripts/old_helper.py':b'OLD = 1\n', 'scripts/new_helper.py':b'NEW = 1\n'}
        inventory = set(bodies)
        old = module.snapshot(inventory, inventory, bodies.__getitem__)
        new = module.consumer_snapshot(inventory, inventory, bodies.__getitem__)
        self.assertEqual(set(old['sources']), {module.ENTRYPOINT,'scripts/old_helper.py'})
        self.assertEqual(set(new['sources']), {module.CONSUMER_ENTRYPOINT,'scripts/new_helper.py'})
        self.assertEqual(new['entrypoint'], module.CONSUMER_ENTRYPOINT)
        self.assertEqual(new['scope'], module.CONSUMER_SCOPE)
        self.assertTrue(module.breaches(old, new))
        bodies['scripts/new_helper.py'] = b'NEW = 2\n'
        self.assertEqual(module.snapshot(inventory, inventory, bodies.__getitem__), old)
        self.assertTrue(module.breaches(new, module.consumer_snapshot(inventory, inventory, bodies.__getitem__)))
        for name in (module.CONSUMER_ENTRYPOINT, 'scripts/new_helper.py'):
            changed = dict(bodies);del changed[name]
            with self.subTest(missing=name), self.assertRaises((ValueError,KeyError)):
                module.consumer_snapshot(inventory, inventory, changed.__getitem__)

    def inputs(self, root):
        return module.snapshot({'scripts/helper.py', module.ENTRYPOINT},
            {'scripts/helper.py', module.ENTRYPOINT}, lambda name: module.shared.read_source(root, name))

    def test_actual_namespace_covers_extension_candidates_without_unrelated_test_contents(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-namespace-') as temporary:
            root = Path(temporary)
            (root / 'scripts/tests').mkdir(parents=True)
            (root / 'scripts/tests/kept.py').write_bytes(b'VALUE = 0\n')
            (root / module.ENTRYPOINT).write_bytes(b'import helper\n')
            (root / 'scripts/helper.py').write_bytes(b'VALUE = 1\n')
            tracked = module.ENTRYPOINT + '\nscripts/helper.py\nscripts/tests/kept.py\n'
            with patch.object(module.subprocess, 'check_output', return_value=tracked):
                before = module.collect(root)
                (root / 'scripts/tests/unrelated.py').write_bytes(b'VALUE = 2\n')
                self.assertEqual(module.collect(root), before)
                (root / 'scripts/extension.so').write_bytes(b'not loaded')
                with self.assertRaises(ValueError): module.collect(root)
            with patch.object(module.subprocess, 'check_output', return_value=tracked + 'scripts/extension.so\n'):
                after = module.collect(root)
                self.assertTrue(module.breaches(before, after))
                self.assertIn('scripts/extension.so', after['namespace'])
                self.assertNotIn('scripts/extension.so', after['sources'])

    def test_clean_and_cached_checkout_names_match_without_recording_ignored_artifacts(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-portability-') as temporary:
            root = Path(temporary)
            (root / 'scripts').mkdir()
            (root / module.ENTRYPOINT).write_bytes(b'import helper\n')
            (root / 'scripts/helper.py').write_bytes(b'VALUE = 1\n')
            tracked = module.ENTRYPOINT + '\nscripts/helper.py\n'
            with patch.object(module.subprocess, 'check_output', return_value=tracked):
                clean = module.collect(root)
                (root / 'scripts/__pycache__').mkdir()
                (root / 'scripts/__pycache__/helper.pyc').write_bytes(b'not loaded')
                (root / 'scripts/.DS_Store').write_bytes(b'not code')
                self.assertEqual(module.collect(root), clean)
                (root / 'scripts/unknown.pyc').write_bytes(b'not reviewed')
                with self.assertRaises(ValueError): module.collect(root)

    def test_actual_files_rederive_complete_bytes_hashes_and_changed_added_removed_inputs_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-source-review-') as temporary:
            root = Path(temporary)
            (root / 'scripts').mkdir()
            worker = root / module.ENTRYPOINT
            helper = root / 'scripts/helper.py'
            worker.write_bytes(b'import helper\n')
            helper.write_bytes(b'VALUE = 1\n')
            first = self.inputs(root)
            self.assertEqual(first['sources']['scripts/helper.py'], {
                'bytes': len(helper.read_bytes()), 'sha256': hashlib.sha256(helper.read_bytes()).hexdigest()})
            self.assertFalse(module.breaches(module.decode(json.dumps(first).encode()), first))
            helper.write_bytes(b'VALUE = 2\n')
            self.assertTrue(module.breaches(first, self.inputs(root)))
            helper.unlink()
            with self.assertRaises(OSError): self.inputs(root)
            helper.write_bytes(b'VALUE = 1\n')
            worker.write_bytes(b'import helper\nimport extra\n')
            extra = root / 'scripts/extra.py'
            extra.write_bytes(b'VALUE = 3\n')
            with self.assertRaises(ValueError):
                module.snapshot({module.ENTRYPOINT, 'scripts/helper.py', 'scripts/extra.py'},
                    {module.ENTRYPOINT, 'scripts/helper.py'}, lambda name: module.shared.read_source(root, name))
            new = module.snapshot({module.ENTRYPOINT, 'scripts/helper.py', 'scripts/extra.py'},
                {module.ENTRYPOINT, 'scripts/helper.py', 'scripts/extra.py'},
                lambda name: module.shared.read_source(root, name))
            self.assertTrue(module.breaches(first, new))

    def test_namespace_schema_duplicates_and_recursive_json_types_cannot_silently_match(self):
        bodies = {module.ENTRYPOINT: b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
        expected = module.snapshot(set(bodies), set(bodies), bodies.__getitem__)
        namespace = module.snapshot(set(bodies) | {'scripts/json.py'}, set(bodies), bodies.__getitem__)
        self.assertTrue(module.breaches(expected, namespace))
        for field, value in (('version', True), ('scope', 'selected'), ('entrypoint', 'scripts/other.py'),
                             ('namespace', []), ('sources', {}), ('extra', 0)):
            with self.subTest(field=field):
                changed = copy.deepcopy(expected)
                changed[field] = value
                self.assertTrue(module.breaches(changed, expected))
        changed = copy.deepcopy(expected)
        changed['sources']['scripts/helper.py']['bytes'] = float(len(bodies['scripts/helper.py']))
        self.assertTrue(module.breaches(changed, expected))
        for bad in (b'{"version":1,"version":1}', b'{"version":NaN}', b'\xff', b'[] trailing'):
            with self.subTest(data=bad), self.assertRaises(ValueError): module.decode(bad)

    def test_source_count_total_bytes_namespace_and_record_caps_fail_before_acceptance(self):
        bodies = {module.ENTRYPOINT: b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
        for name, limit in (('MAX_FILES', 1), ('MAX_SOURCE_BYTES', 13), ('MAX_NAMESPACE', 1)):
            with self.subTest(cap=name), patch.object(module, name, limit), self.assertRaises(ValueError):
                module.snapshot(set(bodies), set(bodies), bodies.__getitem__)
        boundary = b'{}' + b' ' * (module.MAX_RECORD_BYTES - 2)
        self.assertEqual(module.decode(boundary), {})
        with self.assertRaises(ValueError): module.decode(boundary + b' ')
        with self.assertRaises(ValueError):
            module.snapshot({module.ENTRYPOINT, 'scripts//bad.py/'}, {module.ENTRYPOINT}, bodies.__getitem__)

    def test_shared_unsafe_imports_and_actual_symlinks_refuse(self):
        for body in (b'__import__("os")\n', b'from . import helper\n', b'import package.module\n'):
            bodies = {module.ENTRYPOINT: body}
            with self.subTest(body=body), self.assertRaises(ValueError):
                module.snapshot({module.ENTRYPOINT, 'scripts/package/'}, set(bodies), bodies.__getitem__)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-source-link-') as temporary:
            root = Path(temporary)
            (root / 'scripts').mkdir()
            (root / module.ENTRYPOINT).write_bytes(b'import helper\n')
            (root / 'original.py').write_bytes(b'VALUE = 1\n')
            (root / 'scripts/helper.py').symlink_to('../original.py')
            with self.assertRaises(ValueError): self.inputs(root)


if __name__ == '__main__':
    unittest.main()
