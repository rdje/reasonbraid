"""Actual bridge/control lifetime and original cut; small synthetic guest inputs."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_broker_worker as broker
import harness_guest_broker as codec
from harness_guest_source_bridge import prepare_bridge, require_fixed_stdio
import harness_private_store as store
from harness_raw_read_attempt import RawReadFailure
from test_harness_guest_broker import offer
from test_harness_guest_broker_inputs import sources
from test_harness_guest_input_capsule import pair
from test_harness_worker_control import read


class GuestSourceBridgeControls(unittest.TestCase):
    def test_fixed_startup_inventory_refuses_actual_inherited_descriptor(self):
        code = r'''
import sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_source_bridge import require_fixed_stdio
from harness_private_store import Refused
try:
    require_fixed_stdio()
except Refused:
    print('refused');raise SystemExit(1)
print('stdio-only')
'''
        fd = os.open(store.ROOT/'README.md', os.O_RDONLY | os.O_CLOEXEC)
        try:
            for extra, expected in ((False, b'stdio-only\n'), (True, b'refused\n')):
                with self.subTest(inherited=extra):
                    result = subprocess.run([sys.executable,'-I','-B','-S','-c',code],
                        cwd=store.ROOT, stdin=subprocess.DEVNULL, capture_output=True,
                        pass_fds=(fd,) if extra else (), timeout=3)
                    self.assertEqual(result.returncode, int(extra), result.stderr)
                    self.assertEqual(result.stdout, expected)
                    self.assertEqual(result.stderr, b'')
                    self.assertFalse(os.get_inheritable(fd))
        finally:
            os.close(fd)

    def test_fixed_startup_inventory_refuses_threads_and_unavailable_kernel_table(self):
        result = []
        def attempt():
            try: require_fixed_stdio()
            except BaseException as error: result.append(error)
        with patch('harness_guest_source_bridge.os.listdir', side_effect=AssertionError('no concurrent scan')):
            thread = threading.Thread(target=attempt); thread.start(); thread.join(2)
            self.assertFalse(thread.is_alive())
        self.assertEqual(len(result), 1)
        self.assertIsInstance(result[0], store.Refused)
        with patch('harness_guest_source_bridge.os.listdir', side_effect=PermissionError):
            with self.assertRaisesRegex(store.Refused, 'inventory unavailable'):
                require_fixed_stdio()

    def test_bridge_marked_before_watcher_inputs_and_retained_through_cleanup(self):
        with sources() as (value, _, _, _), pair() as (control, parent), pair() as (bridge, peer):
            payload = json.dumps(value).encode()
            parent.sendall(len(payload).to_bytes(4, 'big')+payload)
            os.set_inheritable(bridge.fileno(), True)  # fixed stdio's initial state
            original_inputs, original_announce = broker.GuestBrokerInputs, broker._announce
            observations = []
            class Inputs:
                def __init__(self, *args, **kwargs):
                    self.owner = original_inputs(*args, **kwargs)
                    self.fd = bridge.fileno()
                    observations.append(('constructed', os.get_inheritable(self.fd)))
                def __enter__(self): return self.owner.__enter__()
                def __exit__(self, *args):
                    os.fstat(self.fd)
                    observations.append(('before_cleanup', os.get_inheritable(self.fd)))
                    try: return self.owner.__exit__(*args)
                    finally:
                        os.fstat(self.fd)
                        observations.append(('after_cleanup', os.get_inheritable(self.fd)))
            def announce(*args):
                original_announce(*args)
                # Consume readiness before deliberate EOF. Closing with unread
                # reply bytes resets the peer on Linux instead of testing EOF.
                parent.settimeout(2)
                size = int.from_bytes(read(parent, 4), 'big')
                self.assertGreater(size, 0)
                self.assertLessEqual(size, broker.MAX_FRAME_BYTES)
                self.assertEqual(json.loads(read(parent, size)), {
                    'protocol': 2, 'kind': 'guest_broker_ready',
                    'scope_id': value['scope_id'],
                })
                parent.close()  # actual EOF after receiving ready; no prelude thread
            with patch.object(broker, 'GuestBrokerInputs', Inputs), \
                    patch.object(broker, '_announce', side_effect=announce):
                try:
                    outcome = broker.run_preparation(control, source_bridge=bridge)
                except RawReadFailure as error:
                    # Synthetic fixture only: preserve bounded private helper
                    # causes in CI instead of only the generic refusal text.
                    raise AssertionError(
                        f'raw helper status={error.status} complete={error.complete} '
                        f'records={error.records!r}') from error
                self.assertEqual(outcome, 'parent_closed')
            self.assertEqual(observations, [('constructed', False), ('before_cleanup', False),
                                             ('after_cleanup', False)])
            self.assertEqual(control.fileno(), -1)
            self.assertGreaterEqual(bridge.fileno(), 0)
            self.assertEqual(peer.recv(1), b'')
        self.assertFalse(any(t.name == 'reasonbraid-fixture-parent' for t in threading.enumerate()))

    def test_alias_named_and_nonstartup_bridges_refuse_before_source_use(self):
        with pair() as (control, _):
            duplicate = socket.socket(fileno=os.dup(control.fileno()))
            try:
                for bridge in (control, duplicate):
                    with self.assertRaises(store.Refused): prepare_bridge(control, bridge)
            finally: duplicate.close()
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as wrong:
                with self.assertRaises(store.Refused): prepare_bridge(control, wrong)
            with pair() as (bridge, _):
                results = []
                def attempt():
                    try: prepare_bridge(control, bridge)
                    except BaseException as error: results.append(error)
                thread = threading.Thread(target=attempt)
                thread.start(); thread.join(2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(len(results), 1)
                self.assertIsInstance(results[0], store.Refused)

    def test_prelude_and_first_read_share_earliest_original_clock(self):
        value = offer(); value['lifetime_ms'] = 1000; value['provider']['lifetime_ms'] = 500
        payload = json.dumps(value).encode()
        with pair() as (control, _), pair() as (bridge, peer), \
                patch.object(broker, 'read_offer', return_value=(payload, codec.parse_offer(payload))), \
                patch.object(broker.time, 'monotonic', side_effect=[100.0, 102.0]), \
                patch.object(broker, 'GuestBrokerInputs') as inputs, \
                patch.object(broker, 'ParentWatch') as watcher:
            with self.assertRaises(store.Refused):
                broker.run_preparation(control, source_bridge=bridge)
            inputs.assert_not_called(); watcher.assert_not_called()
            self.assertEqual(control.fileno(), -1)
            self.assertEqual(peer.recv(1), b'')
            self.assertGreaterEqual(bridge.fileno(), 0)


if __name__ == '__main__':
    unittest.main()
