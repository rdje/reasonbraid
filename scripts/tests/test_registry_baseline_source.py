"""Controls for registry_baseline_source.py and the historical input seams in
census_registry_read_reach.py, census_shared_registry_writes.py and
census_get_route_binding.py. These execute no historical Python or native work.
"""
from pathlib import Path
from contextlib import redirect_stderr, redirect_stdout
import io
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import registry_baseline_source as baseline
import census_registry_read_reach as reads
import census_shared_registry_writes as writes


class RegistryBaselineSource(unittest.TestCase):
    READ_ROW = {'table': 'probe', 'tenant_derivation': None,
                'readers': [{'fn': 'reader', 'tenant_predicate': False}]}
    WRITE_ROW = {'route': 'POST /control', 'admission': 'identity only',
                 'site_global': ['probe'], 'arm': 'walk', 'verdict': 'site-global',
                 'file': 'control.rs', 'unknown': []}

    def quiet_check(self, function, *arguments):
        stdout, stderr = io.StringIO(), io.StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            result = function(*arguments)
        return result, stdout.getvalue() + stderr.getvalue()

    @classmethod
    def setUpClass(cls):
        original_read = Path.read_text
        original_git = subprocess.check_output
        cls.commands = []

        def read_text(path, *args, **kwargs):
            if path.suffix in ('.rs', '.sql', '.tsv'):
                raise AssertionError('historical rows must not read worktree data or stored baselines')
            return original_read(path, *args, **kwargs)

        def git(command, *args, **kwargs):
            cls.commands.append(command)
            return original_git(command, *args, **kwargs)

        with mock.patch.object(Path, 'read_text', read_text), mock.patch.object(subprocess, 'check_output', git):
            cls.fixed = {profile: baseline.rows(profile) for profile in baseline.PROFILES}

    def test_fixed_epochs_retain_adjudicated_populations_without_artifact_reads(self):
        self.assertEqual(len(self.fixed['read']), 31)
        self.assertEqual(len(self.fixed['write']), 44)
        read_rows = {row.split('\t')[0]: row.split('\t')[1:] for row in self.fixed['read']}
        self.assertEqual(read_rows['quota_events'], ['quota_events→usage_quotas', 'check_in_tx!'])
        self.assertIn('revalidate_window!', read_rows['node_leases'][1].split(','))
        self.assertIn('lease_protocol_version!', read_rows['node_leases'][1].split(','))
        self.assertNotIn('revalidate!', read_rows['node_leases'][1].split(','))
        self.assertIn('POST /v1/admin/mailbox/handle-grants\tsite authority\tsite_audit\twalk', self.fixed['write'])
        precise = [row.split('\t') for row in self.fixed['write'] if row.endswith('\twalk')]
        self.assertEqual(len(precise), 23)
        self.assertEqual(sum(row[1] == 'identity only' for row in precise), 9)
        self.assertTrue(self.commands)
        self.assertFalse(any('.tsv' in str(command) for command in self.commands))
        self.assertTrue(all(command[1] in ('rev-parse', 'log', 'ls-tree', 'cat-file')
                            for command in self.commands))

    def test_source_membership_modes_and_every_byte_are_bound(self):
        entries = [('migrations/one.sql', '100644', b'CREATE TABLE x (id int);')]
        original = baseline.identity(entries)
        for changed in (
                [], entries + [('migrations/two.sql', '100644', b'')],
                [('migrations/other.sql', *entries[0][1:])],
                [(entries[0][0], '100755', entries[0][2])],
                [(entries[0][0], entries[0][1], entries[0][2] + b' ')],
        ):
            self.assertNotEqual(baseline.identity(changed), original)

    def test_guarded_callback_reaches_actual_coordination_anchor_writer(self):
        reached = writes.guarded_caller_modules('state.with_mailbox_caller_before(node, token, epoch, deadline, body)')
        self.assertEqual(reached, {'crate::node_channel::mailbox_caller::guarded', 'crate::authority::transaction'})
        rows = [row for row in writes.collect() if row['route'] == 'POST /v1/nodes/startup-declaration']
        self.assertTrue(rows)
        self.assertTrue(all(row['verdict'] == 'tenant-scoped' and row['arm'] == 'module-reach'
                            and row['tenant_scoped'] == ['tenant_authority_guards']
                            and not row['site_global'] and not row['unknown'] for row in rows))

    def test_guarded_callback_missing_targets_and_unrelated_methods_do_not_inherit_reach(self):
        self.assertEqual(writes.guarded_caller_modules('other.unrelated_method()'), set())
        with mock.patch.object(writes, '_module_text', return_value=None):
            self.assertEqual(writes.guarded_caller_modules('state.with_mailbox_caller_before()'), set())
        # A matching method name does not invent a transaction import/call.
        with mock.patch.object(writes, '_module_text', return_value='async fn with_mailbox_caller_before(&self) {}'):
            self.assertEqual(writes.guarded_caller_modules('state.with_mailbox_caller_before()'),
                             {'crate::node_channel::mailbox_caller::guarded'})
        self.assertIsNone(writes.guarded_caller_method('async fn with_mailbox_caller_before() {}',
                                                      'with_mailbox_caller_before'))

    def test_full_subject_missing_duplicate_malformed_and_shallow_refuse(self):
        subject = baseline.PROFILES['read']['subject']
        record = '0' * 40 + '\0' + subject + ' named source\n'
        for response in ('', record + record, 'bad\0' + subject + ' invalid\n',
                         '0' * 40 + '\0' + subject + '0 unrelated\n'):
            with self.subTest(response=response), mock.patch.object(
                    subprocess, 'check_output', side_effect=[b'false\n', response]), \
                    self.assertRaisesRegex(ValueError, 'one complete adjudicated'):
                baseline.resolve(ROOT, subject)
        with mock.patch.object(subprocess, 'check_output', return_value=b'true\n'), \
                self.assertRaisesRegex(ValueError, 'full Git history'):
            baseline.resolve(ROOT, subject)

    def test_git_input_refuses_links_missing_population_and_damaged_objects(self):
        revision, oid = '0' * 40, '1' * 40
        name, body = 'migrations/probe.sql', b'CREATE TABLE probe (id int);'
        tree = f'100644 blob {oid}\t{name}\0'.encode()
        packed = f'{oid} blob {len(body)}\n'.encode() + body + b'\n'
        with mock.patch.object(subprocess, 'check_output', side_effect=[tree, packed]):
            source = baseline.SourceTree(ROOT, revision)
        self.assertEqual(source.read(name), body.decode())
        with self.assertRaises(TypeError):
            source._contents[name] = 'altered'
        for damaged in (b'', packed[:-1], packed + b'extra', packed.replace(b' blob ', b' tree ', 1)):
            with self.subTest(damaged=damaged), mock.patch.object(
                    subprocess, 'check_output', side_effect=[tree, damaged]), self.assertRaises((ValueError, IndexError)):
                baseline.SourceTree(ROOT, revision)
        for damaged in (b'', tree + tree, tree.replace(b'100644', b'120000'),
                        tree.replace(b'100644 blob', b'160000 commit'),
                        tree.replace(b'migrations/probe.sql', b'migrations/../probe.sql')):
            with self.subTest(tree=damaged), mock.patch.object(subprocess, 'check_output', return_value=damaged), \
                    self.assertRaises(ValueError):
                baseline.SourceTree(ROOT, revision)
        with self.assertRaisesRegex(ValueError, 'unavailable'):
            source.read('migrations/missing.sql')

    def test_changed_source_identity_refuses_before_detector_execution(self):
        rule = baseline.PROFILES['read']
        for base, combined in ((rule['base_sources_sha256'], 'changed'),
                               ('changed', rule['sources_sha256'])):
            source = mock.Mock(base_sha256=base, sha256=combined)
            with self.subTest(base=base, combined=combined), \
                    mock.patch.object(baseline, 'resolve', return_value='0' * 40), \
                    mock.patch.object(baseline, 'SourceTree', return_value=source), \
                    mock.patch.object(reads, 'collect') as collect, \
                    self.assertRaisesRegex(ValueError, 'source identity changed'):
                baseline.rows('read')
            collect.assert_not_called()

    def test_reviewed_blobs_replace_and_add_only_named_authored_sources(self):
        revision, old_oid, new_oid, added_oid = ('0' * 40, '1' * 40, '2' * 40, '3' * 40)
        name, added = 'migrations/probe.sql', 'crates/probe/src/reader.rs'
        old, new, extra = b'old source', b'reviewed replacement', b'reviewed addition'
        tree = f'100644 blob {old_oid}\t{name}\0'.encode()
        def pack(oid, body):
            return f'{oid} blob {len(body)}\n'.encode() + body + b'\n'
        overlays = ((name, '100644', new_oid), (added, '100755', added_oid))
        with mock.patch.object(subprocess, 'check_output', side_effect=[
                tree, pack(old_oid, old), pack(new_oid, new) + pack(added_oid, extra)]) as git, \
                mock.patch.object(Path, 'read_bytes', side_effect=AssertionError('no candidate read')):
            source = baseline.SourceTree(ROOT, revision, overlays=overlays)
        self.assertEqual(source.base_sha256, baseline.identity([(name, '100644', old)]))
        self.assertEqual(source.sha256, baseline.identity([
            (name, '100644', new), (added, '100755', extra)]))
        self.assertEqual(source.paths, tuple(sorted((name, added))))
        self.assertEqual(source.read(name), new.decode())
        self.assertEqual(source.read(added), extra.decode())
        self.assertEqual(git.call_args_list[-1].kwargs['input'], (new_oid + '\n' + added_oid + '\n').encode())
        self.assertTrue(all(call.args[0][1] in ('ls-tree', 'cat-file') for call in git.call_args_list))
        for damaged in (b'', pack(new_oid, new)[:-1], pack(new_oid, new),
                        pack(new_oid, new) + f'{added_oid} missing\n'.encode()):
            with self.subTest(damaged=damaged), mock.patch.object(
                    subprocess, 'check_output', side_effect=[tree, pack(old_oid, old), damaged]), \
                    self.assertRaises(ValueError):
                baseline.SourceTree(ROOT, revision, overlays=overlays)

    def test_overlay_specs_refuse_before_git_without_candidate_fallback(self):
        good = ('migrations/probe.sql', '100644', '1' * 40)
        invalid = [(), ('migrations/probe.sql', '100644'), ('migrations/probe.sql', 100644, '1' * 40)]
        invalid += [(path, good[1], good[2]) for path in (
            'migrations/../probe.sql', '/migrations/probe.sql', 'migrations//probe.sql',
            'migrations/./probe.sql', 'target/generated.rs', 'migrations/rows.tsv',
            'crates/probe/src/.git/probe.rs', 'migrations/bad\n.sql', 'migrations/bad\0.sql')]
        invalid += [(good[0], mode, good[2]) for mode in ('120000', '160000')]
        invalid += [(good[0], good[1], oid) for oid in ('bad', '1' * 39, 'A' * 40)]
        for entries in [(entry,) for entry in invalid] + [(good, good)]:
            with self.subTest(entries=entries), mock.patch.object(subprocess, 'check_output') as git, \
                    self.assertRaises(ValueError):
                baseline.SourceTree(ROOT, '0' * 40, overlays=entries)
            git.assert_not_called()

    def test_reviewed_read_delta_matches_the_lease_and_mailbox_readers(self):
        rule = baseline.PROFILES['read']
        source = baseline.SourceTree(ROOT, baseline.resolve(ROOT, rule['subject']))
        before = reads.baseline_rows(reads.collect(source))
        after = self.fixed['read']
        original = {row.split('\t', 1)[0]: row for row in before}
        expected = dict(original)
        expected['node_leases'] = original['node_leases'].replace(
            'classify_renewal_refusal!', 'lease_protocol_version!,classify_renewal_refusal!')
        for table in ('agent_profiles', 'profile_versions'):
            expected[table] = original[table].replace(
                'inspect_call,replay_prefix_in_tx!',
                'inspect_call,list,addresses,resolve,replay_prefix_in_tx!')
        self.assertEqual({row.split('\t', 1)[0]: row for row in after}, expected)
        self.assertEqual(
            {name for name in expected if expected[name] != original[name]},
            {'node_leases', 'agent_profiles', 'profile_versions'},
        )

    def test_changed_or_missing_detector_refuses_before_historical_Git(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='registry-detector-fault-') as directory:
            root = Path(directory)
            for name in baseline.RULES:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes((ROOT / name).read_bytes())
            self.assertEqual(baseline.rules_identity(root), baseline.RULES_SHA256)
            path = root / baseline.RULES[0]
            path.write_bytes(path.read_bytes() + b'\n# changed detector\n')
            with mock.patch.object(subprocess, 'check_output') as git, \
                    self.assertRaisesRegex(ValueError, 'detector identity changed'):
                baseline.rows('read', root)
            git.assert_not_called()
            path.unlink()
            with self.assertRaisesRegex(ValueError, 'regular reviewed'):
                baseline.rows('read', root)
            path.symlink_to(ROOT / baseline.RULES[0])
            with self.assertRaisesRegex(ValueError, 'regular reviewed'):
                baseline.rows('read', root)

    def test_source_pathspecs_match_native_Git_including_nested_paths(self):
        revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
        source = baseline.SourceTree(ROOT, revision)
        # Both sides must describe HEAD, not HEAD versus the live staged files.
        original_index = subprocess.check_output(['git', 'ls-files', '--stage', '-z'], cwd=ROOT)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='registry-pathspec-') as directory:
            env = dict(os.environ, GIT_INDEX_FILE=str(Path(directory) / 'index'))
            subprocess.run(['git', 'read-tree', revision], cwd=ROOT, env=env, check=True)
            for pathspec in ('crates', 'crates/*/src/*.rs', 'crates/*/src/**/*.rs'):
                actual = subprocess.check_output(['git', 'ls-files', pathspec], cwd=ROOT, env=env, text=True).splitlines()
                self.assertEqual(source.tracked(pathspec), [name for name in actual if baseline.selected(name)])
        self.assertEqual(subprocess.check_output(['git', 'ls-files', '--stage', '-z'], cwd=ROOT), original_index)
        self.assertTrue(any('/tests/' in name for name in source.server_files()))

    def test_explicit_candidate_read_cannot_change_fixed_source_or_baseline(self):
        rule = baseline.PROFILES['read']
        source = baseline.SourceTree(ROOT, baseline.resolve(ROOT, rule['subject']),
                                     overlays=rule.get('overlays', ()))
        old_read = source.read
        before = reads.readers({'workflow_profiles'}, source)
        self.assertFalse(any(row['fn'] == 'baseline_probe' for row in before['workflow_profiles']))
        name = 'crates/reasonbraid-server/src/workflows.rs'
        added = '\npub async fn baseline_probe() { sqlx::query("SELECT profile_id FROM workflow_profiles"); }\n'
        with mock.patch.object(source, 'read', side_effect=lambda path: old_read(path) + (added if str(path) == name else '')):
            changed = reads.readers({'workflow_profiles'}, source)
        self.assertTrue(any(row['fn'] == 'baseline_probe' for row in changed['workflow_profiles']))
        self.assertEqual(source.sha256, rule['sources_sha256'])
        self.assertEqual(reads.readers({'workflow_profiles'}, source), before)
        self.assertFalse(any('baseline_probe' in row for row in self.fixed['read']))

    def test_explicit_historical_module_namespace_keeps_precise_and_unresolved_arms(self):
        class Sources:
            files = {
                'crates/reasonbraid-server/src/child.rs': 'async fn core() { sqlx::query("UPDATE root_table SET x = 1"); }',
                'crates/reasonbraid-server/src/api/child.rs': 'async fn core() { sqlx::query("UPDATE other_table SET x = 1"); }',
            }
            def server_files(self):
                return tuple(self.files)
            def read(self, name):
                return self.files[name]
        source = Sources()
        qualified = 'async fn handler() { crate::child::core(); }'
        bare = 'async fn handler() { child::core(); }'
        self.assertEqual(writes.tables_written(qualified, 'handler', source)[0], {'root_table'})
        self.assertEqual(writes.modules_reached(qualified, 'handler', source), {'crate::child'})
        tables, _, _, unresolved = writes.tables_written(bare, 'handler', source)
        self.assertEqual(tables, set())
        self.assertIn('child::core', unresolved)

    def test_default_loaders_select_the_fixed_profile(self):
        for census, profile in ((reads, 'read'), (writes, 'write')):
            with self.subTest(profile=profile), mock.patch.object(baseline, 'rows', return_value=['controlled']) as provider:
                self.assertEqual(census.load_baseline(), ['controlled'])
                provider.assert_called_once_with(profile, census.ROOT)

    def test_default_missing_baseline_refuses_without_a_success_claim(self):
        for census, row in ((reads, self.READ_ROW), (writes, self.WRITE_ROW)):
            with self.subTest(census=census.__name__), mock.patch.object(census, 'load_baseline', return_value=None):
                status, output = self.quiet_check(census.check, [row])
            self.assertEqual(status, 1)
            self.assertIn('required adjudicated baseline unavailable', output)
            self.assertNotIn('matching', output)
            self.assertNotIn('unchanged', output)

    def test_default_source_errors_are_refusals(self):
        for census, row in ((reads, self.READ_ROW), (writes, self.WRITE_ROW)):
            for error in (ValueError('changed source'), FileNotFoundError('missing detector'),
                          subprocess.CalledProcessError(1, ['git', 'source'])):
                with self.subTest(census=census.__name__, error=error), \
                        mock.patch.object(baseline, 'rows', side_effect=error):
                    status, output = self.quiet_check(census.check, [row])
                self.assertEqual(status, 1)
                self.assertIn('required adjudicated source unavailable', output)
                self.assertNotIn('matching', output)
                self.assertNotIn('unchanged', output)

    def test_read_gate_refuses_added_removed_and_same_count_changed_rows(self):
        row = self.READ_ROW
        with mock.patch.object(reads, 'load_baseline', return_value=['probe\t-\treader!']):
            self.assertEqual(self.quiet_check(reads.check, [row])[0], 0)
            for changed in ([], [row, dict(row, table='extra')], [dict(row, table='other')],
                            [dict(row, readers=[{'fn': 'reader', 'tenant_predicate': True}])]):
                with self.subTest(changed=changed):
                    self.assertEqual(self.quiet_check(reads.check, changed)[0], 1)

    def test_write_gate_refuses_population_admission_arm_and_unknown_reach_changes(self):
        row = self.WRITE_ROW
        recorded = ['POST /control\tidentity only\tprobe\twalk']
        with mock.patch.object(writes, 'load_baseline', return_value=recorded):
            self.assertEqual(self.quiet_check(writes.check, [row])[0], 0)
            for changed in ([], [row, dict(row, route='POST /extra')],
                            [dict(row, route='POST /other')], [dict(row, admission='site authority')],
                            [dict(row, arm='module-reach')], [dict(row, site_global=['other'])],
                            [dict(row, verdict='undetermined', unknown=['mystery'])]):
                with self.subTest(changed=changed):
                    self.assertEqual(self.quiet_check(writes.check, changed)[0], 1)

    def test_explicit_comparison_seams_remain_separate_from_the_default(self):
        status, output = self.quiet_check(writes.check, [self.WRITE_ROW], None)
        self.assertEqual(status, 0)
        self.assertIn('comparison explicitly disabled', output)
        self.assertNotIn('matching', output)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='registry-explicit-baseline-') as directory:
            path = Path(directory) / 'controlled.tsv'
            with mock.patch.object(baseline, 'rows') as provider:
                for census in (reads, writes):
                    self.assertIsNone(census.load_baseline(path))
                path.write_text('# authored comparison input\nz\t-\treader!\na\t-\treader!\n')
                self.assertEqual(reads.load_baseline(path), ['z\t-\treader!', 'a\t-\treader!'])
                self.assertEqual(writes.load_baseline(path), ['a\t-\treader!', 'z\t-\treader!'])
                provider.assert_not_called()


if __name__ == '__main__':
    unittest.main()
