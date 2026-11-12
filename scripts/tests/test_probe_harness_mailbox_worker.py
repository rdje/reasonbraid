"""Fixed-main diagnostic DATA judge and actual bounded native pipes; no VM launch."""
import array
from contextlib import contextmanager
import copy
import hashlib
import os
from pathlib import Path
import runpy
import socket
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_mailbox_worker as probe
import harness_private_store as store


def observations():
    """Fabricated report DATA tests only; never native qualification evidence."""
    raw = probe.sample_bytes(); digest = hashlib.sha256(raw).hexdigest()
    row = {'scope': probe.SCOPE, 'work': 'target/diagnostic-data',
        'input_bytes': len(raw), 'input_sha256': digest, 'answer_bytes': 65536,
        'answer_sha256': hashlib.sha256(probe.ANSWER.encode()).hexdigest(),
        'worker_exit': 0, 'peer_exit': 0, 'main_source_sha256': 'a'*64, 'provider_posts': 0,
        'call': {'protocol': 5, 'kind': 'guest_mailbox_call', 'scope_id': 'scope-a',
            'sequence': 1, 'work': 'target/diagnostic-data/provider-attempts/mailbox-call-example',
            'request_bytes': 100, 'request_sha256': 'b'*64, 'input_sha256': digest, 'output_tokens': 2048},
        'peer': {'leases': 8, 'scope_id': 'scope-a', 'sequence': 1, 'input_sha256': digest,
            'request_bytes': 100, 'request_sha256': 'b'*64,
            'response_bytes': len(probe.full_response(probe.ANSWER)),
            'final_user_matches': True, 'leases_closed': True, 'cleanup_only': False, 'response_mode': 'response'},
        'lifecycle': {'protocol': 5, 'kind': 'guest_mailbox_lifecycle', 'scope_id': 'scope-a',
            'source_sequence': 1, 'vm_thread': 'joined', 'call_flow_completed': True,
            'answer_published': True, 'failure_observed': False, 'work_stopped': True,
            'capture': {'child_exit': 0, 'outcome': 'completed', **{key: True for key in (
                'direct_child_reaped', 'group_signals_confirmed', 'output_complete',
                'final_cpu_observed', 'input_and_boot_reverified')}}}}
    for key in ('worker_joined', 'peer_joined', 'fixture_thread_joined', 'fixture_socket_closed',
            'parent_descriptors_closed', 'host_control_before', 'host_control_after',
            'main_source_unchanged', 'private_lookups_empty', 'credential_unopened', 'ready_received'):
        row[key] = True
    for key in ('runtime_substitution', 'main_wrapper', 'node_original_qualified',
            'source_grant_qualified', 'production_mailbox_qualified', 'full_verification'):
        row[key] = False
    return row


@contextmanager
def pipe(data):
    read, write = os.pipe()
    try:
        os.set_blocking(read, False)
        os.write(write, data)
        os.close(write); write = -1
        yield read
    finally:
        os.close(read)
        if write >= 0:
            os.close(write)


def parent_observations(case):
    """Fabricated negative-report DATA, not original native stop evidence."""
    row = observations()
    row.update(scope=probe.PARENT_SCOPE, parent_stop=case, worker_exit=1,
        answer_stream_bytes=0, terminal_frame_count=1)
    del row['answer_bytes']; del row['answer_sha256']
    row['peer'].update(response_bytes=0, cleanup_only=True, response_mode='cleanup')
    row['lifecycle'].update(call_flow_completed=False, answer_published=False, failure_observed=True)
    row['lifecycle']['capture'].update(outcome='cancelled', output_complete=False, final_cpu_observed=False)
    for name in ('parent_stimulus_after_full_request', 'peer_alive_before_stimulus',
            'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join'):
        row[name] = True
    return row


def source_observations(case):
    """Fabricated source-report DATA; actual runtime qualification is separate."""
    row = parent_observations('parent-eof')
    for name in ('parent_stop', 'parent_stimulus_after_full_request', 'peer_alive_before_stimulus',
            'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join'):
        del row[name]
    row.update(scope=probe.SOURCE_SCOPE, source_refusal=case, source_stimulus_after_full_request=True,
        parent_input_held_before_source=True, parent_input_held_after_worker_join=True, parent_post_execute_bytes=0)
    mode, metadata, body = probe._response_plan(probe.SOURCE_CASES[case], row['call'])
    row['peer'].update(response_bytes=len(body), cleanup_only=False, response_mode=mode,
        response_metadata_hex=metadata.hex(), response_wire_bytes_written=len(metadata)+len(body),
        response_write_outcome='sent' if metadata else 'empty',
        response_sha256=hashlib.sha256(body).hexdigest() if body else None)
    return row


def current_observations(case):
    """Fabricated current-report DATA only; no actual guard or native proof."""
    row = source_observations('source-truncated'); del row['source_refusal']
    row.update(scope=probe.CURRENT_SCOPE, current_source=case)
    mode, metadata, body = probe._response_plan(probe.CURRENT_CASES[case], row['call'])
    row['peer'].update(response_mode=mode, response_metadata_hex=metadata.hex(),
        response_wire_bytes_written=len(metadata)+len(body), response_write_outcome='sent')
    digest = row['call']['request_sha256']; replacement = case == 'request-replaced'
    row['mutation'] = {'kind': case, 'request_bytes': row['call']['request_bytes'],
        'original_sha256': digest, 'held_after_sha256': digest if replacement else 'c'*64,
        'named_after_sha256': digest if replacement else 'c'*64,
        'original_identity': [1, 2], 'held_after_identity': [1, 2],
        'named_after_identity': [1, 3] if replacement else [1, 2], 'held_after_links': 0 if replacement else 1,
        'guard_refusal': 'single-link regular file required' if replacement else 'held private fixture bytes changed',
        'lease_snapshot_current': False,
        **{key: True for key in ('named_same_json', 'source_directory_matches', 'guard_refused',
            'readonly_request_lease', 'mutation_before_response', 'mutation_scopes_closed')}}
    return row


@contextmanager
def mutation_files():
    """Actual private project-local request and read-only lease; no VM or capsule."""
    with tempfile.TemporaryDirectory(dir=probe.ROOT/'target', prefix='mailbox-current-') as directory, \
            store.Directory.root() as root:
        relative = Path(directory).relative_to(probe.ROOT).as_posix()
        with root.walk(relative, private=True) as outer, \
                root.walk(relative+'/provider-attempts/mailbox-call-unit', create=True, private=True) as staged:
            raw = b'{"model":"fixture","input":["opaque"],"stream":true}'
            staged.create_file('request.json', raw)
            outer.create_file('received-request.raw', raw)
            value = observations()['call']; value.update(work=staged.relative,
                request_bytes=len(raw), request_sha256=hashlib.sha256(raw).hexdigest())
            call = probe.parse_call(probe._json_frame(value)[4:])
            with probe.HeldBytes(staged, 'request.json', raw, maximum=probe.MAX_REQUEST_BYTES) as held:
                yield outer, staged, held, call, raw


class FixedMainProbeControls(unittest.TestCase):
    def test_good_data_matches_only_narrow_diagnostic_scope(self):
        row = observations()
        self.assertTrue(probe.qualifies(row))
        for name in ('node_original_qualified', 'source_grant_qualified',
                'production_mailbox_qualified', 'full_verification'):
            self.assertIs(row[name], False)

    def test_missing_false_or_invented_authority_refuses(self):
        good = observations()
        for name in good:
            row = copy.deepcopy(good); del row[name]
            with self.subTest(missing=name):
                self.assertFalse(probe.qualifies(row))
        for name in ('worker_joined', 'peer_joined', 'main_source_unchanged', 'ready_received',
                'parent_descriptors_closed', 'host_control_after'):
            row = copy.deepcopy(good); row[name] = False
            with self.subTest(closed=name):
                self.assertFalse(probe.qualifies(row))
        for name in ('runtime_substitution', 'main_wrapper', 'source_grant_qualified', 'full_verification'):
            row = copy.deepcopy(good); row[name] = True
            with self.subTest(authority=name):
                self.assertFalse(probe.qualifies(row))

    def test_bool_cannot_impersonate_exit_or_sequence(self):
        for owner, key, bad in ((None, 'worker_exit', False), (None, 'peer_exit', False),
                (None, 'provider_posts', False), ('peer', 'sequence', True),
                ('lifecycle', 'source_sequence', True), ('capture', 'child_exit', False)):
            row = observations()
            target = row['lifecycle']['capture'] if owner == 'capture' else row if owner is None else row[owner]
            target[key] = bad
            with self.subTest(owner=owner, key=key):
                self.assertFalse(probe.qualifies(row))

    def test_foreign_call_request_answer_or_lifecycle_refuses(self):
        for owner, key, bad in (('call', 'scope_id', 'scope-other'), ('call', 'sequence', 2),
                ('call', 'work', 'target/other/runtime-attempts/mailbox-example'),
                ('call', 'work', 'target/diagnostic-data/runtime-attempts/mailbox-example'),
                ('peer', 'request_sha256', 'c'*64), ('peer', 'response_bytes', 1),
                ('peer', 'request_bytes', 99), ('peer', 'final_user_matches', False),
                ('peer', 'leases_closed', False), ('lifecycle', 'vm_thread', 'not_created'),
                (None, 'answer_sha256', 'd'*64), (None, 'input_bytes', 1), (None, 'error', 'failed')):
            row = observations(); (row if owner is None else row[owner])[key] = bad
            with self.subTest(owner=owner, key=key):
                self.assertFalse(probe.qualifies(row))

    def test_actual_frame_and_clean_eof(self):
        frame = probe._json_frame({'data': 'opaque'})
        with pipe(frame) as fd:
            self.assertEqual(probe._frame(fd, time.monotonic()+1), frame)
            self.assertIsNone(probe._frame(fd, time.monotonic()+1, eof=True))

    def test_partial_zero_and_oversized_frames_refuse(self):
        for raw in (b'\0', b'\0\0\0\x02x', b'\0'*4, (probe.MAX_FRAME_BYTES+1).to_bytes(4, 'big')):
            with self.subTest(raw=raw), pipe(raw) as fd:
                with self.assertRaises(store.Refused):
                    probe._frame(fd, time.monotonic()+1, eof=True)

    def test_expired_cut_does_not_read_or_write(self):
        with pipe(b'x') as fd, patch.object(probe.os, 'read', side_effect=AssertionError('no read')):
            with self.assertRaises(store.Refused): probe._read(fd, 1, time.monotonic()-1)
        with patch.object(probe.os, 'write', side_effect=AssertionError('no write')):
            with self.assertRaises(store.Refused): probe._write(-1, b'x', time.monotonic()-1)

    def test_actual_four_role_bootstrap_all_owned_descriptors_close(self):
        received = []
        with probe._roles() as (bootstrap, _incoming, _outgoing, _receiver, _reply, publish, fds):
            try:
                publish()
                data, ancillary, flags, _ = bootstrap.recvmsg(4096, socket.CMSG_SPACE(4*array.array('i').itemsize))
                self.assertEqual(data, probe.BOOTSTRAP+b'\x01'); self.assertEqual(flags, 0)
                for level, kind, raw in ancillary:
                    self.assertEqual((level, kind), (socket.SOL_SOCKET, socket.SCM_RIGHTS))
                    rights = array.array('i'); rights.frombytes(raw); received.extend(rights)
                self.assertEqual(len(received), 4)
                for fd in received: os.fstat(fd)
            finally:
                for fd in received: os.close(fd)
        self.assertTrue(probe._closed(fds+received))

    def test_bad_artifact_paths_refuse_before_work(self):
        for path in ('/absolute', '../escape', 'target/.git/artifacts', None, 'target/$(command)'):
            with self.subTest(path=path), patch.object(store.Directory, 'root', side_effect=AssertionError('no work')):
                with self.assertRaises(store.Refused): probe.probe(path)

    def test_peer_cli_bad_path_cannot_write_even_an_error_log(self):
        for relative in ('../escape', '/absolute', 'target/.git/artifacts'):
            with self.subTest(relative=relative), \
                    patch.object(sys, 'argv', ['probe', '--peer', '0', '0', relative]), \
                    patch.object(probe.os, 'umask'), \
                    patch.object(Path, 'write_text', side_effect=AssertionError('no error-log write')):
                with self.assertRaises(store.Refused):
                    runpy.run_path(str(probe.ROOT/'scripts/probe_harness_mailbox_worker.py'), run_name='__main__')

    def test_parent_report_judge_requires_distinct_scope_and_both_fixed_cases(self):
        for case in probe.PARENT_CASES:
            row = parent_observations(case)
            self.assertTrue(probe.qualifies_parent_stop(row))
            self.assertFalse(probe.qualifies(row))
        self.assertFalse(probe.qualifies_parent_stop(observations()))

    def test_parent_report_missing_observations_refuse(self):
        good = parent_observations('parent-eof')
        for name in good:
            row = copy.deepcopy(good); del row[name]
            with self.subTest(name=name):
                self.assertFalse(probe.qualifies_parent_stop(row))

    def test_parent_stimulus_cannot_be_attributed_after_peer_exit_or_source_response(self):
        for name in ('parent_stimulus_after_full_request', 'peer_alive_before_stimulus',
                'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join'):
            row = parent_observations('parent-extra'); row[name] = False
            with self.subTest(name=name):
                self.assertFalse(probe.qualifies_parent_stop(row))
        for name, bad in (('response_bytes', 1), ('cleanup_only', False), ('leases_closed', False)):
            row = parent_observations('parent-eof'); row['peer'][name] = bad
            with self.subTest(peer=name):
                self.assertFalse(probe.qualifies_parent_stop(row))

    def test_parent_stop_cannot_claim_answer_or_successful_vm(self):
        for owner, key, bad in (('lifecycle', 'answer_published', True),
                ('lifecycle', 'call_flow_completed', True), ('lifecycle', 'failure_observed', False),
                ('capture', 'outcome', 'completed'), ('capture', 'direct_child_reaped', False),
                ('capture', 'output_complete', True), ('capture', 'final_cpu_observed', True),
                (None, 'worker_exit', 0), (None, 'peer_exit', 1), (None, 'terminal_frame_count', 2),
                (None, 'answer_stream_bytes', 1), (None, 'answer_bytes', 0),
                (None, 'node_original_qualified', True), (None, 'full_verification', True)):
            row = parent_observations('parent-extra')
            target = row['lifecycle']['capture'] if owner == 'capture' else row if owner is None else row[owner]
            target[key] = bad
            with self.subTest(owner=owner, key=key):
                self.assertFalse(probe.qualifies_parent_stop(row))

    def test_parent_report_refuses_bool_exits_and_stream_counts(self):
        for key, bad in (('worker_exit', True), ('peer_exit', False),
                ('terminal_frame_count', True), ('answer_stream_bytes', False)):
            row = parent_observations('parent-eof'); row[key] = bad
            with self.subTest(key=key):
                self.assertFalse(probe.qualifies_parent_stop(row))

    def test_unknown_parent_case_refuses_before_work(self):
        for case in ('parent-retry', '', True, [], 1):
            with self.subTest(case=case), patch.object(store.Directory, 'root', side_effect=AssertionError('no work')):
                with self.assertRaises(store.Refused): probe.probe('target/artifacts', parent_stop=case)

    def test_response_plans_keep_full_known_valid_sse_and_only_one_foreign_call_field(self):
        call = observations()['call']; before = copy.deepcopy(call)
        _, good_frame, good_body = probe._response_plan(b'G', call)
        _, bad_frame, bad_body = probe._response_plan(b'F', call)
        good = probe.parse_response(good_frame[4:]); bad = probe.parse_response(bad_frame[4:])
        self.assertEqual(good_body, probe.full_response(probe.ANSWER)); self.assertEqual(bad_body, good_body)
        self.assertEqual(bad.response_bytes, len(good_body)); self.assertEqual(bad.response_sha256, good.response_sha256)
        self.assertNotEqual(good.call.request_sha256, bad.call.request_sha256)
        for name in ('scope_id', 'sequence', 'work', 'request_bytes', 'output_tokens', 'input_sha256'):
            self.assertEqual(getattr(good.call, name), getattr(bad.call, name))
        self.assertEqual(call, before)

    def test_truncation_declares_one_missing_byte_while_sse_and_digest_stay_valid(self):
        call = observations()['call']
        _, good_frame, good_body = probe._response_plan(b'G', call)
        _, frame, body = probe._response_plan(b'T', call)
        good = probe.parse_response(good_frame[4:]); metadata = probe.parse_response(frame[4:])
        self.assertEqual(body, good_body); self.assertEqual(metadata.call, good.call)
        self.assertEqual(metadata.response_bytes, len(body)+1)
        self.assertEqual(metadata.response_sha256, hashlib.sha256(body).hexdigest())

    def test_eof_and_cleanup_generate_no_response_and_unknown_commands_refuse(self):
        call = observations()['call']
        with patch.object(probe, 'full_response', side_effect=AssertionError('no response work')):
            self.assertEqual(probe._response_plan(b'E', call), ('eof', b'', b''))
            self.assertEqual(probe._response_plan(b'C', call), ('cleanup', b'', b''))
            for command in (b'X', b'', b'GG', 'G', []):
                with self.subTest(command=command), self.assertRaises(store.Refused):
                    probe._response_plan(command, call)

    def test_partial_native_write_retains_exact_count_before_broken_pipe(self):
        read, write = os.pipe(); native = os.write
        calls = []
        def close_after_first(fd, data):
            if not calls:
                calls.append(True); count = native(fd, data[:2]); os.close(read); return count
            return native(fd, data)
        try:
            os.set_blocking(write, False)
            with patch.object(probe.os, 'write', side_effect=close_after_first):
                with self.assertRaises(BrokenPipeError) as caught:
                    probe._write(write, b'abcdef', time.monotonic()+1)
            self.assertEqual(caught.exception.diagnostic_written_bytes, 2)
        finally:
            if not calls: os.close(read)
            os.close(write)

    def test_source_report_judge_accepts_only_its_three_scoped_cases(self):
        for case in probe.SOURCE_CASES:
            row = source_observations(case)
            self.assertTrue(probe.qualifies_source_refusal(row))
            self.assertFalse(probe.qualifies(row)); self.assertFalse(probe.qualifies_parent_stop(row))

    def test_source_missing_observations_and_competing_parent_stimulus_refuse(self):
        good = source_observations('source-eof')
        for name in good:
            row = copy.deepcopy(good); del row[name]
            with self.subTest(missing=name): self.assertFalse(probe.qualifies_source_refusal(row))
        for name, bad in (('parent_input_held_before_source', False), ('parent_input_held_after_worker_join', False),
                ('source_stimulus_after_full_request', False), ('parent_post_execute_bytes', 1),
                ('parent_post_execute_bytes', False), ('parent_stop', 'parent-eof')):
            row = copy.deepcopy(good); row[name] = bad
            with self.subTest(parent=name): self.assertFalse(probe.qualifies_source_refusal(row))

    def test_source_metadata_or_write_count_cannot_invent_the_refusal_stimulus(self):
        for case, key, bad in (('source-eof', 'response_bytes', 1), ('source-eof', 'response_sha256', '0'*64),
                ('source-eof', 'response_wire_bytes_written', False), ('source-foreign', 'response_metadata_hex', '00'),
                ('source-foreign', 'response_mode', 'response'), ('source-foreign', 'response_sha256', 'f'*64),
                ('source-foreign', 'response_wire_bytes_written', 1), ('source-foreign', 'response_write_outcome', 'empty'),
                ('source-truncated', 'response_write_outcome', 'reader_closed'),
                ('source-truncated', 'response_wire_bytes_written', 1)):
            row = source_observations(case); row['peer'][key] = bad
            with self.subTest(case=case, key=key): self.assertFalse(probe.qualifies_source_refusal(row))
        for case in ('source-foreign', 'source-truncated'):
            row = source_observations(case)
            _, valid, _ = probe._response_plan(b'G', row['call'])
            row['peer']['response_metadata_hex'] = valid.hex()
            self.assertFalse(probe.qualifies_source_refusal(row))

    def test_expected_reader_close_requires_full_foreign_metadata_to_have_been_written(self):
        row = source_observations('source-foreign'); peer = row['peer']
        size = len(bytes.fromhex(peer['response_metadata_hex']))
        peer.update(response_write_outcome='reader_closed', response_wire_bytes_written=size)
        self.assertTrue(probe.qualifies_source_refusal(row))
        peer['response_wire_bytes_written'] = size-1
        self.assertFalse(probe.qualifies_source_refusal(row))

    def test_source_refusal_never_qualifies_answer_or_unjoined_native_work(self):
        for key, value in (('worker_exit', 0), ('worker_joined', False), ('peer_joined', False),
                ('answer_stream_bytes', 1), ('answer_bytes', 0), ('full_verification', True)):
            row = source_observations('source-truncated'); row[key] = value
            with self.subTest(key=key): self.assertFalse(probe.qualifies_source_refusal(row))

    def test_unknown_or_combined_source_case_refuses_before_work(self):
        with patch.object(store.Directory, 'root', side_effect=AssertionError('no work')):
            for case in ('source-retry', '', True, [], 1):
                with self.subTest(case=case), self.assertRaises(store.Refused):
                    probe.probe('target/artifacts', source_refusal=case)
            with self.assertRaises(store.Refused):
                probe.probe('target/artifacts', source_refusal='source-eof', parent_stop='parent-eof')

    def test_current_fault_reply_plan_is_byte_for_byte_the_valid_positive(self):
        call = observations()['call']; _, expected, body = probe._response_plan(b'G', call)
        for case, command in probe.CURRENT_CASES.items():
            mode, frame, actual = probe._response_plan(command, call)
            self.assertEqual(mode, case); self.assertEqual(frame, expected); self.assertEqual(actual, body)

    def test_reordered_request_keeps_extent_and_full_decoded_values(self):
        raw = b'{"model":"fixture","input":["\\u03a9 \\u0001 $(literal)"],"stream":true}'
        changed = probe._reordered_request(raw)
        self.assertEqual(len(changed), len(raw)); self.assertNotEqual(changed, raw)
        self.assertEqual(probe.strict_json(changed), probe.strict_json(raw))
        for bad in (None, b'[]', b'{"only":1}', b' {"x":1,"y":2} '):
            with self.subTest(bad=bad), self.assertRaises(store.Refused): probe._reordered_request(bad)

    def test_actual_replacement_keeps_bytes_changes_named_inode_and_refuses_retained_guard(self):
        with mutation_files() as (outer, staged, held, call, raw):
            before = probe._identity(held.fd)
            row = probe._mutate_request(outer, call, staged.fd, held.fd, raw, b'R', time.monotonic()+2)
            self.assertEqual(row['original_identity'], before); self.assertEqual(row['held_after_identity'], before)
            self.assertNotEqual(row['named_after_identity'], before); self.assertEqual(row['held_after_links'], 0)
            self.assertEqual(os.pread(held.fd, 4096, 0), staged.read_file('request.json'))
            self.assertEqual(staged.read_file('request.json'), raw)
            self.assertEqual(row['guard_refusal'], 'single-link regular file required')
            self.assertIs(row['mutation_scopes_closed'], True)
            with self.assertRaises(store.Refused): held.check()

    def test_actual_inode_rewrite_changes_only_json_spelling_and_refuses_retained_guard(self):
        with mutation_files() as (outer, staged, held, call, raw):
            before = probe._identity(held.fd)
            row = probe._mutate_request(outer, call, staged.fd, held.fd, raw, b'M', time.monotonic()+2)
            self.assertEqual(row['original_identity'], row['named_after_identity']); self.assertEqual(row['held_after_links'], 1)
            self.assertEqual(probe._identity(held.fd), before)
            changed = staged.read_file('request.json'); self.assertNotEqual(changed, raw)
            self.assertEqual(len(changed), len(raw)); self.assertEqual(probe.strict_json(changed), probe.strict_json(raw))
            self.assertEqual(os.pread(held.fd, 4096, 0), changed)
            self.assertEqual(row['guard_refusal'], 'held private fixture bytes changed')
            self.assertIs(row['mutation_scopes_closed'], True)
            with self.assertRaises(store.Refused): held.check()

    def test_foreign_work_or_non_readonly_lease_cannot_mutate_request(self):
        with mutation_files() as (outer, staged, held, call, raw):
            with self.assertRaises(store.Refused):
                probe._mutate_request(outer, call, outer.fd, held.fd, raw, b'R', time.monotonic()+2)
            fd = os.open('request.json', os.O_WRONLY | os.O_CLOEXEC, dir_fd=staged.fd)
            try:
                with self.assertRaises(store.Refused):
                    probe._mutate_request(outer, call, staged.fd, fd, raw, b'M', time.monotonic()+2)
            finally: os.close(fd)
            self.assertEqual(staged.read_file('request.json'), raw)

    def test_missing_verified_copy_or_expired_cut_refuses_before_mutation(self):
        with mutation_files() as (outer, staged, held, call, raw):
            with self.assertRaises(store.Refused):
                probe._mutate_request(outer, call, staged.fd, held.fd, raw, b'M', time.monotonic()-1)
            with self.assertRaises(store.Refused):
                probe._mutate_request(outer, call, staged.fd, held.fd, raw+b' ', b'R', time.monotonic()+2)
            self.assertEqual(staged.read_file('request.json'), raw)

    def test_current_report_judge_accepts_only_its_scoped_faults(self):
        for case in probe.CURRENT_CASES:
            row = current_observations(case)
            self.assertTrue(probe.qualifies_current_source(row))
            self.assertFalse(probe.qualifies(row)); self.assertFalse(probe.qualifies_source_refusal(row))
            self.assertFalse(probe.qualifies_parent_stop(row))

    def test_current_guard_identity_or_byte_claims_cannot_be_fabricated(self):
        for case in probe.CURRENT_CASES:
            good = current_observations(case)
            for key in good['mutation']:
                row = copy.deepcopy(good); del row['mutation'][key]
                with self.subTest(case=case, key=key): self.assertFalse(probe.qualifies_current_source(row))
        for case, key, bad in (('request-replaced', 'named_after_identity', [1, 2]),
                ('request-replaced', 'named_after_sha256', 'c'*64), ('request-mutated', 'held_after_sha256', 'b'*64),
                ('request-mutated', 'named_after_identity', [1, 3]), ('request-mutated', 'named_same_json', False),
                ('request-mutated', 'guard_refused', False), ('request-mutated', 'held_after_links', True),
                ('request-replaced', 'original_identity', [True, 2]), ('request-replaced', 'mutation_scopes_closed', False)):
            row = current_observations(case); row['mutation'][key] = bad
            with self.subTest(case=case, key=key): self.assertFalse(probe.qualifies_current_source(row))

    def test_current_refusal_requires_normal_reply_and_held_parent(self):
        good = current_observations('request-mutated')
        for key, bad in (('parent_input_held_before_source', False), ('parent_input_held_after_worker_join', False),
                ('parent_post_execute_bytes', 1), ('answer_bytes', 0), ('source_refusal', 'source-eof')):
            row = copy.deepcopy(good); row[key] = bad
            with self.subTest(key=key): self.assertFalse(probe.qualifies_current_source(row))
        for key, bad in (('response_mode', 'foreign'), ('response_sha256', 'f'*64), ('response_wire_bytes_written', True)):
            row = copy.deepcopy(good); row['peer'][key] = bad
            with self.subTest(peer=key): self.assertFalse(probe.qualifies_current_source(row))
        row = copy.deepcopy(good); row['peer'].update(response_write_outcome='reader_closed', response_wire_bytes_written=0)
        self.assertTrue(probe.qualifies_current_source(row))

    def test_current_selectors_refuse_unknown_or_competing_stimuli_before_work(self):
        with patch.object(store.Directory, 'root', side_effect=AssertionError('no work')):
            for case in ('profile', '', True, [], 1):
                with self.subTest(case=case), self.assertRaises(store.Refused):
                    probe.probe('target/artifacts', current_source=case)
            for extra in ({'source_refusal': 'source-eof'}, {'parent_stop': 'parent-eof'}):
                with self.assertRaises(store.Refused):
                    probe.probe('target/artifacts', current_source='request-replaced', **extra)


if __name__ == '__main__': unittest.main()
