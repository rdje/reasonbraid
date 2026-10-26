"""Actual socket/thread lifecycle and CLI refusals; synthetic runtime queries."""
import json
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
