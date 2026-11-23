"""Actual original parent frames/system Session; synthetic runtime/engine results.

Subjects: harness_system_worker_control.py. No external provider or VM execution.
"""
import copy
from contextlib import contextmanager
import json
import os
from pathlib import Path
import pickle
import socket
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_control_reader import finish_flow
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_system_worker_control as worker
from harness_worker_control import FixtureWorkerControl, validate_dispatch as fixture_dispatch
from harness_worker_parent import ParentWatch
from test_harness_command_cleanup import child
from test_harness_provider_response import output, process
from test_harness_system_input import protected_inputs
from test_harness_system_worker_session import key, runtimes, session, group_contains
from test_harness_worker_control import read
import harness_runtime_dependencies as dependencies


def frame(row):
    data = json.dumps(row, separators=(',', ':')).encode()
    return len(data).to_bytes(4, 'big') + data


def dispatch(control):
    call = control._prepared
    return {'protocol': 2, 'kind': 'system_dispatch', 'scope_id': control._scope,
            'call_id': control._call_id, 'request_bytes': call.request_bytes,
            'output_tokens': call.output_limit, 'response_bytes': call.response_limit}


@contextmanager
def flow(*, ready_seconds=1):
    with protected_inputs() as values, runtimes():
        key(values[1])
        channel, peer = socket.socketpair()
        peer.settimeout(2)
        watcher = control = None
        try:
            deadline = time.monotonic()+3
            watcher = ParentWatch(channel, deadline=deadline)
            with session(values, deadline=deadline, cancel=watcher.cancel) as owned:
                control = worker.SystemWorkerControl(channel, owned, watcher, 'original-call',
                    ready_deadline=min(deadline, time.monotonic()+ready_seconds))
                yield control, owned, watcher, peer, values
        finally:
            try:
                finish_flow(watcher, channel, sys.exception())
            finally:
                peer.close()


def receive(peer):
    size = int.from_bytes(read(peer, 4), 'big')
    assert 0 < size <= 4096
    return json.loads(read(peer, size))


def offer(control, watcher, peer, row=None):
    control.announce()
    ready = receive(peer)
    peer.sendall(frame(dispatch(control) if row is None else row))
    assert watcher.available.wait(2), (watcher.reason, watcher.errors)
    return ready


class SystemWorkerControlTests(unittest.TestCase):
    def test_actual_parent_dispatch_once_and_completion_after_original_source_cleanup(self):
        with flow() as (control, owned, watcher, peer, values):
            raw = output()
            with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                ready = offer(control, watcher, peer)
                self.assertEqual(ready, {**dispatch(control), 'kind': 'system_ready'})
                self.assertFalse(owned.call.used)
                result = control.dispatch()
                self.assertTrue(result[0].belongs_to(owned.request))
                self.assertEqual(run.call_count, 1)
                completion = control.completion()
                with self.assertRaises(store.Refused):
                    control.completion()
                fds = (owned.profile.fd, owned.body.fd, owned.work.fd, owned.lease.fd, owned.source.fd)
                owned.close()
                for fd in fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                values[0].close()
                completion.send(control._channel, deadline=min(owned.deadline, time.monotonic()+1))
                self.assertEqual(receive(peer), {'protocol': 1, 'kind': 'completed',
                    'scope_id': control._scope, 'call_id': 'original-call', 'calls': 1,
                    'input_tokens': 1, 'output_tokens': 1})
                with self.assertRaises(store.Refused):
                    control.dispatch()
                self.assertTrue(watcher.cancel.is_set())
                self.assertGreaterEqual(control._channel.fileno(), 0)

    def test_closed_system_dispatch_schema_and_fixture_family_refusal(self):
        for name, bad in (('protocol', 1), ('protocol', True), ('kind', 'dispatch'),
                          ('scope_id', 'foreign'), ('call_id', 'foreign'),
                          ('request_bytes', True), ('output_tokens', 1), ('response_bytes', 1),
                          ('command', 'foreign')):
            with self.subTest(name=name, bad=bad), flow() as (control, owned, _, _, _):
                row = dispatch(control)
                row[name] = bad
                with self.assertRaises(store.Refused):
                    worker.validate_dispatch(json.dumps(row).encode(), owned.call, control._scope, control._call_id)
                self.assertFalse(owned.call.used)
        with flow() as (control, owned, _, _, _):
            payload = json.dumps(dispatch(control)).encode()
            with self.assertRaises(store.Refused):
                fixture_dispatch(payload, owned.call, control._scope, control._call_id)
            duplicate = b'{"protocol":2,' + payload[1:]
            with self.assertRaises(store.Refused):
                worker.validate_dispatch(duplicate, owned.call, control._scope, control._call_id)
            other, peer = socket.socketpair()
            try:
                with self.assertRaises(store.Refused):
                    FixtureWorkerControl(other, owned.call, control._scope, control._call_id,
                                         deadline=time.monotonic()+1)
            finally:
                other.close()
                peer.close()

    def test_no_caller_dispatch_or_result_substitution_and_one_attempt_before_checks(self):
        with flow() as (control, owned, watcher, _, _), patch.object(monitor, '_run') as run:
            with self.assertRaises(TypeError):
                control.dispatch(b'{}')
            with self.assertRaises(TypeError):
                control.completion((object(), {}))
            with self.assertRaises(store.Refused):
                control.dispatch()
            self.assertTrue(control._dispatch_attempted)
            self.assertTrue(watcher.cancel.is_set())
            self.assertFalse(control._prepared.used)
            run.assert_not_called()
            self.assertGreaterEqual(control._channel.fileno(), 0)
        with flow() as (control, owned, watcher, peer, _), patch.object(monitor, '_run') as run:
            row = dispatch(control)
            row['call_id'] = 'foreign'
            offer(control, watcher, peer, row)
            with self.assertRaises(store.Refused):
                control.dispatch()
            with self.assertRaises(store.Refused):
                control.dispatch()
            self.assertFalse(control._prepared.used)
            self.assertTrue(watcher.cancel.is_set())
            run.assert_not_called()

        for case in ('source-after-frame', 'cancel-after-frame'):
            with self.subTest(case=case), flow() as (control, owned, watcher, peer, values), \
                    patch.object(monitor, '_run') as run:
                offer(control, watcher, peer)
                if case == 'source-after-frame':
                    values[0].close()
                else:
                    watcher.cancel.set()
                with self.assertRaises(store.Refused):
                    control.dispatch()
                self.assertTrue(control._dispatch_attempted)
                self.assertFalse(control._prepared.used)
                self.assertTrue(watcher.cancel.is_set())
                self.assertFalse(watcher.reader_closed)
                run.assert_not_called()

    def test_missing_source_cancel_and_flags_refuse_readiness_without_dispatch_or_reader_close(self):
        for case in ('capsule', 'cancel', 'inheritable', 'blocking', 'expired'):
            with self.subTest(case=case), flow() as (control, owned, watcher, _, values), \
                    patch.object(monitor, '_run') as run:
                if case == 'capsule':
                    values[0].close()
                elif case == 'cancel':
                    watcher.cancel.set()
                elif case == 'inheritable':
                    os.set_inheritable(control._channel.fileno(), True)
                elif case == 'blocking':
                    control._channel.setblocking(True)
                else:
                    with patch.object(worker.time, 'monotonic', return_value=owned.deadline+1):
                        with self.assertRaises(store.Refused):
                            control.announce()
                if case != 'expired':
                    with self.assertRaises(store.Refused):
                        control.announce()
                self.assertTrue(control._ready_attempted)
                self.assertFalse(control._prepared.used)
                self.assertTrue(watcher.cancel.is_set())
                self.assertGreaterEqual(control._channel.fileno(), 0)
                self.assertFalse(watcher.reader_closed)
                run.assert_not_called()

    def test_ready_is_single_use_and_cannot_be_copied_or_rebound(self):
        with flow() as (control, owned, watcher, peer, _), patch.object(monitor, '_run') as run:
            control.announce()
            receive(peer)
            for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                with self.assertRaises(TypeError):
                    operation(control)
            with self.assertRaises(AttributeError):
                control._watcher = object()
            with self.assertRaises(TypeError):
                control.__init__(control._channel, owned, watcher, 'other', ready_deadline=time.monotonic()+1)
            with self.assertRaises(store.Refused):
                control.announce()
            self.assertTrue(watcher.cancel.is_set())
            self.assertFalse(control._prepared.used)
            run.assert_not_called()

    def test_real_backpressure_retains_original_cut_and_custody(self):
        with flow(ready_seconds=.05) as (control, owned, watcher, peer, _), patch.object(monitor, '_run') as run:
            cut = control._ready_cut
            while True:
                try:
                    control._channel.send(b'x'*4096)
                except BlockingIOError:
                    break
            with self.assertRaises(store.Refused):
                control.announce()
            self.assertEqual(control._ready_cut, cut)
            self.assertFalse(control._prepared.used)
            self.assertTrue(watcher.cancel.is_set())
            self.assertGreater(os.fstat(owned.body.fd).st_ino, 0)
            self.assertFalse(watcher.reader_closed)
            run.assert_not_called()

    def test_actual_pending_dispatch_retains_original_session_sources_through_canceled_cleanup(self):
        actual = child()
        try:
            with flow() as (control, owned, watcher, peer, values):
                offer(control, watcher, peer)
                pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
                fds = (owned.profile.fd, owned.body.fd, owned.work.fd, owned.lease.fd, owned.source.fd)
                seen = []
                def reap(process):
                    self.assertIs(process, actual)
                    self.assertTrue(watcher.cancel.is_set())
                    self.assertTrue(all(os.fstat(fd).st_ino > 0 for fd in fds))
                    values[0].check()
                    self.assertFalse(watcher.reader_closed)
                    seen.append(True)
                    process.returncode = -15
                with patch.object(monitor, '_run', side_effect=pending), \
                        patch.object(dependencies, 'kill_and_reap', side_effect=reap):
                    try:
                        control.dispatch()
                    except monitor.CleanupPending as original:
                        self.assertIs(original, pending)
                        with self.assertRaises(BaseExceptionGroup) as caught:
                            owned.__exit__(type(original), original, None)
                    else:
                        self.fail('original pending dispatch lost')
                self.assertTrue(group_contains(caught.exception, pending))
                self.assertEqual(seen, [True])
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                self.assertTrue(control._prepared.used)
                with self.assertRaises(store.Refused):
                    control.completion()
                for fd in fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                values[0].check()
        finally:
            actual.stdout.close()
            actual.stderr.close()


if __name__ == '__main__':
    unittest.main()
