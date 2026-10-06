"""Controls for census_admission_paths.py, census_shared_registry_writes.py
and census_fixture_write_reach.py.
"""

from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import census_admission_paths as admission
import census_shared_registry_writes as writes
import census_fixture_write_reach as fixtures
import project_env


class AdmissionNamespaceTests(unittest.TestCase):
    def gate(self, body, modules):
        root = '.route("/x", post(handler))\n' + body
        sources = {(): root, **{tuple(k.split("::")): v for k, v in modules.items()}}
        return admission.classify(root, sources)[0]["gate"]

    def test_qualified_child_reaches_its_admission(self):
        self.assertEqual(self.gate(
            'fn handler() { child::core(); }',
            {"child": 'fn core() { admit(); }\nfn admit() { authorize_in_tx(); }'}),
            "guarded transaction")

    def test_unqualified_reexport_and_alias_reach_the_same_function(self):
        for declaration, call in [('pub(crate) use child::core;', 'core'),
                                  ('pub(crate) use child::core as selected;', 'selected')]:
            with self.subTest(call=call):
                self.assertEqual(self.gate(declaration + '\nfn handler() { ' + call + '(); }',
                                          {"child": 'fn core() { authorize_in_tx(); }'}),
                                 "guarded transaction")

    def test_parent_import_and_qualified_parent_call(self):
        for child in ['use super::{gate};\nfn core() { gate(); }',
                      'fn core() { super::gate(); }']:
            with self.subTest(child=child):
                self.assertEqual(self.gate(
                    'fn handler() { child::core(); }\nfn gate() { authorize_in_tx(); }',
                    {"child": child}), "guarded transaction")

    def test_private_names_do_not_credit_another_namespace(self):
        modules = {"left": 'fn core() { helper(); }\nfn helper() { resolve_principal(); }',
                   "right": 'fn core() { helper(); }\nfn helper() { authorize_in_tx(); }'}
        self.assertEqual(self.gate('fn handler() { left::core(); }', modules), "identity only")
        self.assertEqual(self.gate('fn handler() { right::core(); }', modules), "guarded transaction")

    def test_external_module_does_not_credit_same_named_api_helper(self):
        self.assertEqual(self.gate(
            'fn handler() { resolve_principal(); crate::service::helper(); }\n'
            'fn helper() { authorize_in_tx(); }', {}), "identity only")

    def test_braced_module_alias_and_nested_reexport(self):
        self.assertEqual(self.gate(
            'use child::{self as selected};\nfn handler() { selected::core(); }',
            {"child": 'pub use nested::core;',
             "child::nested": 'fn core() { authorize_in_tx(); }'}), "guarded transaction")

    def test_export_cycle_terminates_without_a_gate(self):
        self.assertEqual(self.gate(
            'use child::core;\nfn handler() { core(); }',
            {"child": 'use super::core;'}), "none")

    def test_reader_loads_only_declared_api_children(self):
        source = 'mod child;\nfn handler() { child::core(); crate::service::opaque(); }'
        files = {'crates/reasonbraid-server/src/api/child.rs': 'mod nested;\nfn core() {}',
                 'crates/reasonbraid-server/src/api/child/nested.rs': 'fn extra() {}'}
        read = mock.Mock(side_effect=files.get)
        self.assertEqual(set(admission.api_sources(source, read)),
                         {(), ("child",), ("child", "nested")})
        self.assertEqual({call.args[0] for call in read.call_args_list}, set(files) | {
            'crates/reasonbraid-server/src/api/child/mod.rs',
            'crates/reasonbraid-server/src/api/child/nested/mod.rs'})

    def test_missing_declared_module_refuses(self):
        with self.assertRaisesRegex(ValueError, 'unavailable'):
            admission.api_sources('mod missing;', lambda _path: None)

    def test_ambiguous_declared_module_refuses(self):
        with self.assertRaisesRegex(ValueError, 'ambiguous'):
            admission.api_sources('mod child;', lambda _path: 'fn core() {}')


class AdmissionMentionTests(unittest.TestCase):
    def gate(self, statements, extra=""):
        root = ('.route("/probe", get(handler))\nfn handler() {\n'
                + statements + '\nresolve_principal(); authorize_guarded();\n}\n' + extra)
        return admission.classify(root, {(): root})[0]["gate"]

    def test_negative_comments_do_not_credit_the_unused_inspection_gate(self):
        for comment in [
            '// We deliberately do not use authorize_tenant_admin_inspection.',
            '/// authorize_tenant_admin_inspection() is not used.',
            '/* authorize_tenant_admin_inspection(); */',
            '/* outer /* authorize_tenant_admin_inspection(); */ still a comment */',
        ]:
            with self.subTest(comment=comment):
                self.assertEqual(self.gate(comment), "pool authorize")

    def test_string_literals_cannot_supply_gate_calls(self):
        for literal in [
            '"authorize_tenant_admin_inspection()"',
            'b"authorize_tenant_admin_inspection()"',
            'r"authorize_tenant_admin_inspection()"',
            'r##"quoted \"authorize_tenant_admin_inspection()\""##',
            'br#"authorize_tenant_admin_inspection()"#',
            'c"authorize_tenant_admin_inspection()"',
            'cr#"authorize_tenant_admin_inspection()"#',
        ]:
            with self.subTest(literal=literal):
                self.assertEqual(self.gate('let unused = ' + literal + ';'), "pool authorize")

    def test_non_call_references_do_not_supply_a_gate(self):
        for statement in [
            'let unused = authority::authorize_tenant_admin_inspection;',
            'let authorize_tenant_admin_inspection = 1;',
            'fn authorize_tenant_admin_inspection() {}',
        ]:
            with self.subTest(statement=statement):
                self.assertEqual(self.gate(statement), "pool authorize")

    def test_longer_names_do_not_inherit_a_gate(self):
        for call in ['not_authorize_tenant_admin_inspection()',
                     'rewrite_in_one_transactionally()']:
            with self.subTest(call=call):
                self.assertEqual(self.gate(call + ';'), "pool authorize")

    def test_method_name_does_not_credit_a_free_function_gate(self):
        self.assertEqual(self.gate('unrelated.authorize_tenant_admin_inspection();'),
                         "pool authorize")

    def test_function_declaration_is_not_a_call(self):
        root = ('.route("/probe", get(authorize_tenant_admin_inspection))\n'
                'fn authorize_tenant_admin_inspection() { resolve_principal(); }')
        self.assertEqual(admission.classify(root, {(): root})[0]["gate"], "identity only")

    def test_unused_comment_or_literal_cannot_reach_another_api_function(self):
        for mention in ['// helper();', 'let unused = "helper()";']:
            with self.subTest(mention=mention):
                self.assertEqual(self.gate(mention, 'fn helper() { authorize_in_tx(); }'),
                                 "pool authorize")

    def test_following_impl_body_is_not_part_of_the_handler(self):
        extra = ('struct Unrelated;\nimpl Unrelated {\n'
                 'fn helper() { authorize_tenant_admin_inspection(); }\n}')
        self.assertEqual(self.gate('', extra), "pool authorize")

    def test_real_scoped_gate_calls_retain_their_labels(self):
        for call, expected in [
            ('authority::authorize_tenant_admin_inspection()', "pool tenant-admin inspection"),
            ('authority::retire_role_in_one_transaction()', "guarded transaction"),
            ('authority::authorize_in_tx()', "guarded transaction"),
            ('site_registry_response()', "site authority"),
        ]:
            with self.subTest(call=call):
                self.assertEqual(self.gate(call + ';'), expected)

    def test_real_generic_gate_call_is_seen(self):
        self.assertEqual(self.gate('authority::authorize_tenant_admin_inspection::<Vec<u8>>();'),
                         "pool tenant-admin inspection")

    def test_spacing_preserves_namespace_and_method_boundaries(self):
        for method in ['unrelated . authorize_tenant_admin_inspection();',
                       'unrelated.\n authorize_tenant_admin_inspection();']:
            with self.subTest(method=method):
                self.assertEqual(self.gate(method), "pool authorize")
        self.assertEqual(self.gate('authority :: authorize_tenant_admin_inspection :: <Vec<u8>>();'),
                         "pool tenant-admin inspection")
        root = ('.route("/probe", get(handler))\n'
                'fn handler() { child :: core (); }\n'
                'fn core() { authorize_in_tx(); }')
        sources = {(): root, ("child",): 'fn core() { resolve_principal(); }'}
        self.assertEqual(admission.classify(root, sources)[0]["gate"], "identity only")

    def test_literal_routes_and_modules_are_not_registered_source(self):
        root = ('.route("/probe", get(handler))\nfn handler() { resolve_principal(); }\n'
                'const TEXT: &str = r#"\nmod ghost;\n'
                '.route("/ghost", post(handler))\n"#;')
        rows = admission.classify(root)
        self.assertEqual([row["route"] for row in rows], ["GET /probe"])

    def test_commented_namespace_import_preserves_its_binding(self):
        root = ('.route("/probe", get(handler))\n'
                'use child /* not an imported gate */ :: core as selected;\n'
                'fn handler() { selected(); }\nfn core() { authorize_in_tx(); }')
        sources = {(): root, ("child",): 'fn core() { resolve_principal(); }'}
        self.assertEqual(admission.classify(root, sources)[0]["gate"], "identity only")

    def test_a_struct_field_value_can_call_an_api_delegate(self):
        root = ('.route("/probe", get(handler))\n'
                'fn handler() { let request = Request { value: helper() }; }\n'
                'fn helper() { authorize_in_tx(); }')
        self.assertEqual(admission.classify(root, {(): root})[0]["gate"],
                         "guarded transaction")

    def test_leading_comment_and_generic_signature_do_not_hide_the_body(self):
        root = ('.route("/probe", get(handler))\n/* before the declaration */ '
                "async fn handler<'a, const N: usize>(value: &'a [u8; N]) -> Result<(), ()> {\n"
                "let character = '}';\n"
                'let text = r#" } fn fake() { authorize_in_tx(); } "#;\n'
                'resolve_principal(); authorize_guarded();\n}')
        self.assertEqual(admission.classify(root, {(): root})[0]["gate"], "pool authorize")


class WriteModuleTests(unittest.TestCase):
    def setUp(self):
        parent = project_env.local_directory(project_env.ROOT, 'target/recruitment-census-controls')
        self.temp = tempfile.TemporaryDirectory(prefix='case-', dir=parent)
        self.root = Path(self.temp.name)
        self.patch = mock.patch.object(writes, 'SRC', self.root)
        self.patch.start()
        writes._module_text.cache_clear()

    def tearDown(self):
        self.patch.stop()
        writes._module_text.cache_clear()
        self.temp.cleanup()

    def file(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)

    def test_nested_delegate_preserves_exact_write_and_module_reach(self):
        self.file('api/child.rs', 'async fn core() { sqlx::query("INSERT INTO real_table (a) VALUES (1)"); }')
        source = 'async fn handler() { child::core(); }'
        self.assertEqual(writes.tables_written(source, 'handler')[0], {'real_table'})
        self.assertEqual(writes.modules_reached(source, 'handler'), {'child'})

    def test_reexport_alias_follows_write(self):
        self.file('api/child.rs', 'async fn core() { sqlx::query("UPDATE real_table SET a = 1"); }')
        for name, declaration in [('core', 'pub(crate) use child::core;'),
                                  ('alias', 'use child::core as alias;')]:
            with self.subTest(name=name):
                source = declaration + '\nasync fn handler() { ' + name + '(); }'
                self.assertEqual(writes.tables_written(source, 'handler')[0], {'real_table'})
                self.assertEqual(writes.modules_reached(source, 'handler'), {'child'})

    def test_ambiguous_nested_stem_remains_unresolved(self):
        self.file('left/child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_a VALUES (1)"); }')
        self.file('right/child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_b VALUES (1)"); }')
        tables, _, _, unresolved = writes.tables_written('async fn handler() { child::core(); }', 'handler')
        self.assertEqual(tables, set())
        self.assertIn('child::core', unresolved)

    def test_flat_and_nested_stem_do_not_choose_an_unrelated_write(self):
        self.file('child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_a VALUES (1)"); }')
        self.file('api/child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_b VALUES (1)"); }')
        tables, _, _, unresolved = writes.tables_written('async fn handler() { child::core(); }', 'handler')
        self.assertEqual(tables, set())
        self.assertIn('child::core', unresolved)

    def test_missing_reexport_is_named_not_silently_credited(self):
        source = 'use absent::core;\nasync fn handler() { core(); }'
        tables, _, _, unresolved = writes.tables_written(source, 'handler')
        self.assertEqual(tables, set())
        self.assertEqual(unresolved, {'absent::core'})

    def test_explicit_crate_namespace_and_alias_select_the_root(self):
        self.file('child.rs', 'async fn core() { sqlx::query("INSERT INTO correct_root VALUES (1)"); }')
        self.file('api/child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_child VALUES (1)"); }')
        for source in ['async fn handler() { crate::child::core(); }',
                       'use crate::child as selected;\nasync fn handler() { selected::core(); }']:
            with self.subTest(source=source):
                self.assertEqual(writes.tables_written(source, 'handler')[0], {'correct_root'})

    def test_unrelated_child_write_is_not_a_handler_statement(self):
        self.file('api/child.rs', 'async fn core() { read(); }\nasync fn other() { sqlx::query("DELETE FROM unrelated"); }')
        self.assertEqual(writes.tables_written('async fn handler() { child::core(); }', 'handler')[0], set())

    def test_nested_crate_alias_preserves_its_namespace(self):
        self.file('child.rs', 'async fn core() { sqlx::query("INSERT INTO wrong_root VALUES (1)"); }')
        self.file('site/child.rs', 'async fn core() { sqlx::query("INSERT INTO correct_nested VALUES (1)"); }')
        source = 'use crate::site::{self as selected};\nasync fn handler() { selected::child::core(); }'
        self.assertEqual(writes.tables_written(source, 'handler')[0], {'correct_nested'})
        self.assertEqual(writes.modules_reached(source, 'handler'), {'crate::site::child'})


class FixtureRetentionTests(unittest.TestCase):
    def missing(self, tables):
        result = fixtures.audit({'POST /v1/x': set(tables)}, {
            'test.rs': 'post("/v1/x"); delete_tables(&p, &["aggregate_state"]).await;'
        })
        return result['refused']

    def test_exact_persistent_coordination_anchor_survives(self):
        self.assertEqual(self.missing(['tenant_authority_guards']), [])

    def test_ordinary_tenant_data_still_requires_a_purge(self):
        self.assertEqual(self.missing(['tenant_authority_guards', 'authority_grants']),
                         [{'plan': 'test.rs', 'missing': ['authority_grants']}])

    def test_other_coordination_names_inherit_no_exception(self):
        self.assertEqual(self.missing(['other_authority_guards']),
                         [{'plan': 'test.rs', 'missing': ['other_authority_guards']}])


if __name__ == '__main__':
    unittest.main()
