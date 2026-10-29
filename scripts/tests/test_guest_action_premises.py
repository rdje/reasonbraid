"""Native source-reader and dependency controls for check_guest_action_premises.py."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_guest_action_premises as gate


class ActionPremiseControls(unittest.TestCase):
    def test_two_sided_pure_controls(self):
        gate.self_test()

    def test_transitive_import_and_new_local_dependency_change_reviewed_inputs(self):
        sources = {'scripts/main.py': b'import helper\n', 'scripts/helper.py': b'import nested\n',
                   'scripts/nested.py': b'VALUE = 1\n'}
        current = gate.python_inputs(set(sources), set(sources), sources.__getitem__, ('scripts/main.py',))
        record = gate.manifest(current)
        self.assertFalse(gate.breaches(record, current))
        sources['scripts/nested.py'] = b'VALUE = 2\n'
        changed = gate.python_inputs(set(sources), set(sources), sources.__getitem__, ('scripts/main.py',))
        self.assertTrue(gate.breaches(record, changed))
        sources['scripts/added.py'] = b'VALUE = 3\n'
        sources['scripts/nested.py'] += b'import added\n'
        changed = gate.python_inputs(set(sources), set(sources), sources.__getitem__, ('scripts/main.py',))
        self.assertIn('scripts/added.py', changed)
        self.assertTrue(gate.breaches(record, changed))

    def test_local_packages_and_reflective_execution_require_review(self):
        for raw, inventory in [(b'import package\n', {'scripts/main.py', 'scripts/package/'}),
                               (b'import importlib\nimportlib.import_module("helper")\n', {'scripts/main.py'})]:
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                gate.python_inputs(inventory, {'scripts/main.py'}, lambda _: raw, ('scripts/main.py',))

    def test_reader_refuses_symlink_ancestors_and_noncanonical_paths(self):
        parent = gate.ROOT / 'target' / 'action-premise-controls'
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as directory:
            root = Path(directory)
            (root/'real').mkdir(); (root/'real'/'source.py').write_bytes(b'VALUE = 1\n')
            self.assertEqual(gate.read_source(root, 'real/source.py'), b'VALUE = 1\n')
            (root/'link').symlink_to('real', target_is_directory=True)
            (root/'alias.py').symlink_to('real/source.py')
            for name in ('link/source.py', 'alias.py', '../outside', '/absolute', 'real//source.py'):
                with self.subTest(name=name), self.assertRaises(ValueError):
                    gate.read_source(root, name)
            with (root/'large.py').open('wb') as output:
                output.truncate(gate.MAX_SOURCE+1)
            with self.assertRaises(ValueError):
                gate.read_source(root, 'large.py')

    def test_build_script_and_embedded_schema_are_censused(self):
        inputs = gate.rust_and_schema_paths({
            'crates/reasonbraid-node/build.rs', 'crates/reasonbraid-node/migrations/next.sql',
            'crates/reasonbraid-node/src/new.rs', 'vendor/upstream/private.rs'})
        self.assertIn('crates/reasonbraid-node/build.rs', inputs)
        self.assertIn('crates/reasonbraid-node/migrations/next.sql', inputs)
        self.assertIn('crates/reasonbraid-node/src/new.rs', inputs)
        self.assertNotIn('vendor/upstream/private.rs', inputs)

    def test_hashes_have_exact_typed_sha256_fields(self):
        inputs = {'scripts/harness_provider_credentials.py': 'a'*64}
        record = gate.manifest(inputs)
        self.assertEqual(record['sources'], {name: {'sha256': value} for name, value in inputs.items()})
        self.assertFalse(gate.breaches(record, inputs))
        for value in ('a'*64, {'sha256': True}, {'sha256': 'a'*64, 'extra': 1}):
            record['sources'][next(iter(inputs))] = value
            self.assertTrue(gate.breaches(record, inputs))

    def test_duplicate_record_fields_and_removed_scope_records_refuse(self):
        with self.assertRaises(ValueError):
            json.loads('{"version":1,"version":1}', object_pairs_hook=gate.unique_object)
        record = gate.manifest({'scripts/main.py': 'a'*64})
        record['qualification_records'] = []
        self.assertTrue(gate.breaches(record, {'scripts/main.py': 'a'*64}))


if __name__ == '__main__':
    unittest.main()
