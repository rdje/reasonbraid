"""admin_writer_populations.py uses census_admission_paths.py's bounded API graph."""
import importlib.util
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

ROOT = Path(__file__).resolve().parents[2]
DIRECTORY = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(DIRECTORY))
spec = importlib.util.spec_from_file_location('admin_populations', DIRECTORY / 'admin_writer_populations.py')
recipe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recipe)


class AdministrativePopulationControls(unittest.TestCase):
    def bodies(self):
        return {recipe.EFFECT: '''impl AdministrativeOperation {
            pub const KINDS: [&'static str; 1] = ["do_work"];
        }
        impl Unrelated { pub const KINDS: [&'static str; 1] = ["other"]; }
        '''.encode(), recipe.AUTHORITY + 'sample.rs': b'''
        pub(crate) async fn perform_in_one_transaction() { AdministrativeOperation::DoWork {}; }
        ''', recipe.api.SOURCE: b'''
        .route("/v1/work", post(handler))
        async fn handler() { helper(); }
        async fn helper() { authority::perform_in_one_transaction(); }
        '''}

    def view(self, bodies):
        return SimpleNamespace(paths=set(bodies), read=bodies.__getitem__)

    def test_exact_sets_and_delegating_call_witness_derive_from_sources(self):
        bodies = self.bodies()
        result = recipe.populations(self.view(bodies))
        self.assertEqual(result['operation_kinds'], ['do_work'])
        self.assertEqual(result['writers'], {'perform_in_one_transaction': recipe.AUTHORITY + 'sample.rs'})
        self.assertEqual(result['routes'], {'POST /v1/work': ['perform_in_one_transaction']})
        self.assertEqual(result['registered_http_routes'], 1)

    def test_comments_literals_noncall_mentions_and_unreached_writers_refuse(self):
        for statement in (b'// authority::perform_in_one_transaction();\n',
                          b'let text = "authority::perform_in_one_transaction()";',
                          b'let pointer = authority::perform_in_one_transaction;'):
            bodies = self.bodies()
            bodies[recipe.api.SOURCE] = bodies[recipe.api.SOURCE].replace(
                b'authority::perform_in_one_transaction();', statement)
            with self.subTest(statement=statement), self.assertRaisesRegex(ValueError, 'caller witness'):
                recipe.populations(self.view(bodies))

    def test_duplicate_writer_and_missing_declared_api_child_refuse(self):
        bodies = self.bodies()
        bodies[recipe.AUTHORITY + 'duplicate.rs'] = bodies[recipe.AUTHORITY + 'sample.rs']
        with self.assertRaisesRegex(ValueError, 'unambiguous'):
            recipe.populations(self.view(bodies))
        del bodies[recipe.AUTHORITY + 'duplicate.rs']
        bodies[recipe.api.SOURCE] += b'\nmod absent;\n'
        with self.assertRaisesRegex(ValueError, 'unavailable'):
            recipe.populations(self.view(bodies))

    def test_operation_vocabulary_extent_duplicates_and_nonliteral_forms_refuse(self):
        original = self.bodies()[recipe.EFFECT].decode()
        for text in (original.replace('str; 1] = ["do_work"]', 'str; 2] = ["do_work"]'),
                     original.replace('["do_work"]', '["do_work", "do_work"]'),
                     original.replace('"do_work"', '["nested"]'),
                     original.replace('"do_work"', 'build_kind()'),
                     original.replace('AdministrativeOperation', 'OtherOperation')):
            with self.subTest(text=text), self.assertRaises((ValueError, SyntaxError)):
                recipe.operation_kinds(text)


if __name__ == '__main__':
    unittest.main()
