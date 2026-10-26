"""Actual socket/thread lifecycle and CLI refusals; synthetic runtime queries."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_fixture_worker as worker
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
import harness_runtime_dependencies as dependencies
from test_harness_command_cleanup import child
from test_harness_provider_credentials import KEY
from test_harness_worker_control import read
from test_harness_worker_session import sources


def offer(profile='target/private/provider.json', work='target/private/attempts/worker', lifetime=5000):
    return {'protocol': 1, 'kind': 'prepare', 'scope_id': 'original-scope', 'call_id': 'original-call',
            'profile': profile, 'work': work, 'port': 12345, 'lifetime_ms': lifetime}


def send(channel, value):
    data = json.dumps(value).encode()
    channel.sendall(len(data).to_bytes(4, 'big')+data)


def launch(channel):
    results = []
    def target():
        try: results.append(worker.run_worker(channel))
        except BaseException as error: results.append(error)
    thread = threading.Thread(target=target, name='fixture-bootstrap-control')
    thread.start()
    return thread, results


class FixtureBootstrapControls(unittest.TestCase):
    def test_protected_readiness_then_parent_EOF_joins_and_starts_no_provider(self):
        with sources() as (profile, work, _), patch.object(monitor, '_run') as run:
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, offer(profile.relative, work.relative))
                ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                self.assertEqual(ready['kind'], 'ready')
                self.assertEqual(ready['scope_id'], 'original-scope')
                self.assertEqual(ready['call_id'], 'original-call')
                self.assertNotIn(KEY, json.dumps(ready))
                parent.close(); thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['parent_closed'])
                self.assertEqual(channel.fileno(), -1)
                profile.check(); work.check(); run.assert_not_called()
            finally:
                parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_extra_grant_like_byte_cancels_instead_of_dispatching(self):
        with sources() as (profile, work, _), patch.object(monitor, '_run') as run:
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, offer(profile.relative, work.relative))
                read(parent, int.from_bytes(read(parent, 4), 'big'))
                parent.sendall(b'grant')
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['unexpected_input'])
                run.assert_not_called(); profile.check(); work.check()
            finally:
                parent.close(); thread.join()

    def test_lifetime_deadline_closes_cleanly_without_spending(self):
        with sources() as (profile, work, _), patch.object(monitor, '_run') as run:
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, offer(profile.relative, work.relative, lifetime=1000))
                read(parent, int.from_bytes(read(parent, 4), 'big'))
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['deadline'])
                self.assertEqual(parent.recv(1), b'')
                run.assert_not_called()
            finally:
                parent.close(); thread.join()

    def test_parent_loss_cancels_blocked_preparation_before_scopes_are_released(self):
        entered = threading.Event(); observed = []
        def preparing(*args, **kwargs):
            entered.set()
            self.assertTrue(kwargs['cancel'].wait(2))
            observed.append('cancelled')
            raise store.Refused('synthetic preparation cancelled')
        with patch.object(worker, 'FixtureWorkerSession', side_effect=preparing):
            channel, parent = socket.socketpair()
            thread, results = launch(channel)
            try:
                send(parent, offer())
                self.assertTrue(entered.wait(2))
                parent.close(); thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(observed, ['cancelled'])
                self.assertIsInstance(results[0], store.Refused)
            finally:
                parent.close(); thread.join()

    def test_one_exact_dispatch_invokes_original_protected_inputs_once(self):
        observed = []
        def completed(lease, source, runtime, body, ca, port, work):
            lease.check(); source.check(); runtime.check(); body.check(); ca.check(); work.check()
            self.assertIs(source.lease, lease)
            self.assertEqual(body.expected, lease.request.encoded)
            self.assertEqual(port, 12345)
            observed.append((lease, source, body, ca))
            return object()  # synthetic transport, no provider completion claim
        with sources() as (profile, work, _), patch.object(transport, 'dispatch_completed',
                side_effect=completed) as dispatch, patch.object(monitor, '_run') as run:
            channel, parent = socket.socketpair(); parent.settimeout(2)
            thread, results = launch(channel)
            try:
                send(parent, offer(profile.relative, work.relative))
                ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                send(parent, {**ready, 'kind': 'dispatch'})
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(results, ['provider_completed'])
                dispatch.assert_called_once(); run.assert_not_called()
                self.assertEqual(parent.recv(1), b'')
                for owned in observed[0]:
                    with self.assertRaises(store.Refused): owned.check()
                profile.check(); work.check()
            finally:
                parent.close(); thread.join()
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_dispatch_rejects_foreign_caps_types_selectors_and_duplicate_fields(self):
        cases = [('scope_id', 'foreign'), ('call_id', 'foreign'), ('request_bytes', 1),
                 ('output_tokens', 1), ('response_bytes', 1), ('protocol', True),
                 ('request_bytes', True), ('kind', 'ready'), ('authority', True),
                 ('command', 'untrusted'), ('raw', b'{"protocol":1,"protocol":1}')]
        with patch.object(transport, 'dispatch_completed') as dispatch:
            for key, value in cases:
                with self.subTest(field=key), sources() as (profile, work, _):
                    channel, parent = socket.socketpair(); parent.settimeout(2)
                    thread, results = launch(channel)
                    try:
                        send(parent, offer(profile.relative, work.relative))
                        ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                        frame = {**ready, 'kind': 'dispatch', key: value}
                        data = value if key == 'raw' else json.dumps(frame).encode()
                        parent.sendall(len(data).to_bytes(4, 'big')+data)
                        thread.join(timeout=2)
                        self.assertFalse(thread.is_alive())
                        self.assertIsInstance(results[0], store.Refused)
                        profile.check(); work.check()
                    finally:
                        parent.close(); thread.join()
            dispatch.assert_not_called()

    def test_parent_EOF_or_second_frame_cancels_original_inflight_lease(self):
        for reason in ('EOF', 'second-frame'):
            entered = threading.Event(); observed = []
            def blocked(lease, *args):
                entered.set()
                self.assertTrue(lease.cancel.wait(2))
                with self.assertRaises(store.Refused): lease.check()
                observed.append('cancelled-with-sources-held')
                # Other protected sources still belong to the enclosing session.
                args[2].check(); args[3].check(); args[-1].check()
                raise store.Refused('synthetic transport cancellation')
            with self.subTest(reason=reason), sources() as (profile, work, _), \
                    patch.object(transport, 'dispatch_completed', side_effect=blocked) as dispatch:
                channel, parent = socket.socketpair(); parent.settimeout(2)
                thread, results = launch(channel)
                try:
                    send(parent, offer(profile.relative, work.relative))
                    ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                    frame = {**ready, 'kind': 'dispatch'}; send(parent, frame)
                    self.assertTrue(entered.wait(2))
                    if reason == 'EOF': parent.close()
                    else: send(parent, frame)
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertEqual(observed, ['cancelled-with-sources-held'])
                    self.assertIsInstance(results[0], store.Refused)
                    dispatch.assert_called_once(); profile.check(); work.check()
                finally:
                    parent.close(); thread.join()

    def test_partial_bounded_or_repeated_dispatch_frames_never_retry(self):
        for case in ('zero', 'oversized', 'partial', 'double'):
            with self.subTest(case=case), sources() as (profile, work, _), \
                    patch.object(transport, 'dispatch_completed') as dispatch:
                channel, parent = socket.socketpair(); parent.settimeout(2)
                thread, results = launch(channel)
                try:
                    send(parent, offer(profile.relative, work.relative))
                    ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                    if case == 'zero': data = bytes(4)
                    elif case == 'oversized': data = (4097).to_bytes(4, 'big')
                    elif case == 'partial': data = (30).to_bytes(4, 'big')+b'{}'
                    else:
                        body = json.dumps({**ready, 'kind': 'dispatch'}).encode()
                        data = (len(body).to_bytes(4, 'big')+body)*2
                    parent.sendall(data)
                    if case == 'partial': parent.shutdown(socket.SHUT_WR)
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    if case == 'double':
                        # A stream may split adjacent frames. The first can start
                        # before extra bytes are observed; it can never start twice.
                        self.assertLessEqual(dispatch.call_count, 1)
                        self.assertTrue(results[0] in ('unexpected_input', 'provider_completed')
                                        or isinstance(results[0], store.Refused))
                    else:
                        self.assertEqual(results, ['parent_closed' if case == 'partial' else 'unexpected_input'])
                        dispatch.assert_not_called()
                finally:
                    parent.close(); thread.join()

    def test_original_grant_wait_has_absolute_deadline_and_single_arm(self):
        channel, parent = socket.socketpair(); channel.setblocking(False)
        with channel, parent:
            watcher = worker.ParentWatch(channel, deadline=time.monotonic()+1)
            try:
                watcher.arm(deadline=time.monotonic()+0.02)
                with self.assertRaises(store.Refused): watcher.arm(deadline=time.monotonic()+0.5)
                self.assertTrue(watcher.cancel.wait(1))
                self.assertEqual(watcher.reason, 'grant_deadline')
                self.assertIsNone(watcher.frame)
            finally:
                watcher.close()

    def test_dispatch_pending_cleanup_retains_original_sources_until_consumed(self):
        actual = child(); captured = []
        def pending(*values):
            captured.append(values)
            raise monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
        def consumed(process):
            self.assertIs(process, actual)
            lease, source, runtime, body, ca, _, work = captured[0]
            lease.check(); source.check(); runtime.check(); body.check(); ca.check(); work.check()
            self.assertGreaterEqual(os.fstat(source.fd).st_size, 0)
            process.returncode = -9
        try:
            with sources() as (profile, work, _), \
                    patch.object(transport, 'dispatch_completed', side_effect=pending) as dispatch, \
                    patch.object(dependencies, 'kill_and_reap', side_effect=consumed) as cleanup:
                channel, parent = socket.socketpair(); parent.settimeout(2)
                thread, results = launch(channel)
                try:
                    send(parent, offer(profile.relative, work.relative))
                    ready = json.loads(read(parent, int.from_bytes(read(parent, 4), 'big')))
                    send(parent, {**ready, 'kind': 'dispatch'})
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertIsInstance(results[0], store.Refused)
                    self.assertIn('transport had uncertain cleanup', str(results[0]))
                    dispatch.assert_called_once(); cleanup.assert_called_once_with(actual)
                    self.assertEqual(actual.returncode, -9)
                    self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                    profile.check(); work.check()
                finally:
                    parent.close(); thread.join()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_strict_offer_rejects_opaque_selectors_bad_types_paths_and_duplicate_fields(self):
        cases = [b'{}', b'not JSON', b'\xff', b'{"protocol":1,"protocol":1}', b'x'*4097]
        for key, value in [('protocol', True), ('kind', 'dispatch'), ('scope_id', 'bad\n'),
                           ('call_id', 'x'*257), ('profile', '/outside'), ('work', '../outside'),
                           ('port', True), ('lifetime_ms', 0), ('lifetime_ms', 30001),
                           ('command', 'untrusted'), ('authority', True)]:
            changed = offer(); changed[key] = value; cases.append(json.dumps(changed).encode())
        with patch.object(worker, 'FixtureWorkerSession') as session:
            for data in cases:
                with self.subTest(data=data[:40]), self.assertRaises(store.Refused):
                    worker.parse_offer(data)
            session.assert_not_called()

    def test_input_frame_bounds_partial_EOF_and_absolute_deadline(self):
        for data in (b'\x00\x00', (4097).to_bytes(4, 'big'), b'\x00'*4,
                     (10).to_bytes(4, 'big')+b'{}'):
            channel, parent = socket.socketpair()
            with channel, parent:
                parent.sendall(data); parent.shutdown(socket.SHUT_WR)
                with self.assertRaises(store.Refused):
                    worker.read_offer(channel, deadline=time.monotonic()+1)
        channel, parent = socket.socketpair()
        with channel, parent:
            with self.assertRaises(store.Refused):
                worker.read_offer(channel, deadline=time.monotonic()+0.02)
            for deadline in (True, float('inf'), time.monotonic()-1, time.monotonic()+10):
                with self.assertRaises(store.Refused): worker.read_offer(channel, deadline=deadline)

    def test_watcher_failure_cancels_and_is_joined(self):
        class BrokenSelector:
            def __enter__(self): return self
            def __exit__(self, *args): pass
            def register(self, *args): raise RuntimeError('synthetic watcher unavailable')
        channel, parent = socket.socketpair()
        with channel, parent, patch.object(worker.selectors, 'DefaultSelector', BrokenSelector):
            watcher = worker.ParentWatch(channel)
            try:
                self.assertTrue(watcher.cancel.wait(1))
                self.assertEqual(watcher.reason, 'parent_channel_error')
            finally:
                watcher.close()
            self.assertFalse(watcher._thread.is_alive())

    def test_actual_fixed_CLI_refuses_pipe_stdin_or_missing_isolation_before_preparation(self):
        script = Path(worker.__file__).resolve()
        for flags, code in ((['-I', '-B', '-S'], 1), (['-B'], 2)):
            result = subprocess.run([sys.executable, *flags, str(script)], input=b'not a private socket',
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=3)
            self.assertEqual(result.returncode, code)
            self.assertEqual(result.stdout, b'')
            self.assertNotIn(KEY.encode(), result.stderr)
            self.assertNotIn(b'Traceback', result.stderr)
