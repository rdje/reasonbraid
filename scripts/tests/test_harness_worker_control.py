"""Actual Unix pairs, synthetic fixture runtime; no child or provider started."""
import copy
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
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_worker_control import FixtureWorkerControl
from test_harness_prepared_provider import prepare
from test_harness_provider_credentials import KEY
from test_harness_provider_fixture import inputs


def control(channel, call, **kwargs):
    return FixtureWorkerControl(channel, call, kwargs.get('scope', 'scope-original'),
                                kwargs.get('call_id', 'call-original'),
                                deadline=kwargs.get('deadline', time.monotonic() + 1))


def read(peer, count):
    result = b''
    while len(result) < count:
        data = peer.recv(count - len(result))
        if not data:
            raise AssertionError('unexpected partial readiness')
        result += data
    return result


class WorkerControlTests(unittest.TestCase):
    def test_exact_wire_has_only_data_labels_and_bounds_no_child_or_spend(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            call = prepare(values)
            channel, peer = socket.socketpair()
            peer.settimeout(1)
            with peer, control(channel, call) as worker:
                self.assertFalse(os.get_inheritable(channel.fileno()))
                worker.announce()
                size = int.from_bytes(read(peer, 4), 'big')
                self.assertLessEqual(size, 4096)
                data = read(peer, size)
                self.assertEqual(json.loads(data), {
                    'protocol': 1, 'kind': 'ready', 'scope_id': 'scope-original',
                    'call_id': 'call-original', 'request_bytes': len(values[0].request.encoded),
                    'output_tokens': 2048, 'response_bytes': 16384})
                self.assertNotIn(KEY.encode(), data)
                self.assertNotIn(b'synthetic request', data)
                self.assertNotIn(KEY, repr(worker))
                self.assertFalse(call.used)
                with self.assertRaises(store.Refused):
                    worker.announce()
                self.assertEqual(peer.recv(1), b'')
            call.check()
            run.assert_not_called()

    def test_wrong_preparation_ids_deadline_and_socket_shape_refuse_and_close(self):
        cases = [{'prepared': {}}, {'scope': 'foreign\nlabel'}, {'call_id': 'é'},
                 {'scope': 'a' * 257}, {'deadline': True}, {'deadline': float('inf')},
                 {'deadline': time.monotonic() - 1}, {'deadline': time.monotonic() + 10}]
        for case in cases:
            with self.subTest(case=case), inputs() as values, patch.object(monitor, '_run') as run:
                call = prepare(values)
                channel, peer = socket.socketpair()
                with peer:
                    options = {key: value for key, value in case.items() if key != 'prepared'}
                    with self.assertRaises(store.Refused):
                        control(channel, case.get('prepared', call), **options)
                    self.assertEqual(channel.fileno(), -1)
                self.assertFalse(call.used)
                call.check(); run.assert_not_called()
        with inputs() as values:
            channel = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            with self.assertRaises(store.Refused):
                control(channel, prepare(values))
            self.assertEqual(channel.fileno(), -1)

    def test_change_or_cancellation_after_preparation_closes_without_dispatch(self):
        for case in ('body', 'cancel', 'runtime', 'inheritable', 'blocking'):
            with self.subTest(case=case), inputs() as values, patch.object(monitor, '_run') as run:
                call = prepare(values)
                channel, peer = socket.socketpair()
                with peer, control(channel, call) as worker:
                    if case == 'body':
                        values[3].expected = b'changed'
                    elif case == 'cancel':
                        values[0].cancel = threading.Event(); values[0].cancel.set()
                    elif case == 'runtime':
                        values[2].close()
                    elif case == 'inheritable':
                        os.set_inheritable(channel.fileno(), True)
                    else:
                        channel.setblocking(True)
                    with self.assertRaises(store.Refused) as error:
                        worker.announce()
                    self.assertEqual(str(error.exception), 'protected worker readiness refused')
                    self.assertEqual(channel.fileno(), -1)
                    self.assertFalse(call.used)
                    os.fstat(values[0].fd); os.fstat(values[3].fd); os.fstat(values[4].fd)
                    run.assert_not_called()

    def test_peer_close_and_expiry_leave_original_prepared_resources_usable(self):
        for case in ('peer', 'expired'):
            with self.subTest(case=case), inputs() as values, patch.object(monitor, '_run') as run:
                call = prepare(values)
                channel, peer = socket.socketpair()
                with peer, control(channel, call) as worker:
                    if case == 'peer':
                        peer.close()
                        with self.assertRaises(store.Refused):
                            worker.announce()
                    else:
                        with patch('harness_worker_control.time.monotonic', return_value=time.monotonic() + 2):
                            with self.assertRaises(store.Refused):
                                worker.announce()
                    self.assertEqual(channel.fileno(), -1)
                    self.assertFalse(call.used)
                call.check(); run.assert_not_called()

    def test_backpressure_obeys_absolute_deadline_and_cannot_retry(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            call = prepare(values)
            channel, peer = socket.socketpair()
            channel.setblocking(False)
            try:
                while True:
                    channel.send(b'x' * 65536)
            except BlockingIOError:
                pass
            with peer, control(channel, call, deadline=time.monotonic() + 0.03) as worker:
                started = time.monotonic()
                with self.assertRaises(store.Refused):
                    worker.announce()
                self.assertLess(time.monotonic() - started, 1)
                with self.assertRaises(store.Refused):
                    worker.announce()
                self.assertEqual(channel.fileno(), -1)
                self.assertFalse(call.used)
            call.check(); run.assert_not_called()

    def test_control_cannot_be_copied_serialized_or_reset(self):
        with inputs() as values:
            call = prepare(values)
            channel, peer = socket.socketpair()
            with peer, control(channel, call) as worker:
                for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                    with self.assertRaises(TypeError):
                        operation(worker)
                with self.assertRaises(TypeError):
                    worker.__init__(channel, call, 'scope', 'call', deadline=time.monotonic() + 1)
            call.check()
            self.assertFalse(call.used)
