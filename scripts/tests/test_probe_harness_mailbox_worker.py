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
            'final_user_matches': True, 'leases_closed': True, 'cleanup_only': False},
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
    row['peer'].update(response_bytes=0, cleanup_only=True)
    row['lifecycle'].update(call_flow_completed=False, answer_published=False, failure_observed=True)
    row['lifecycle']['capture'].update(outcome='cancelled', output_complete=False, final_cpu_observed=False)
    for name in ('parent_stimulus_after_full_request', 'peer_alive_before_stimulus',
            'peer_alive_after_worker_join', 'peer_cleanup_after_worker_join'):
        row[name] = True
    return row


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


if __name__ == '__main__': unittest.main()
