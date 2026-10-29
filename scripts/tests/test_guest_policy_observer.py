"""Calibrate guest_policy_observer.py with actual pipe writes and JSON decoding.

These are observer controls; metadata labels grant no broker or source authority.
"""
import json
import os
from pathlib import Path
import sys
import threading
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from guest_policy_observer import capacity_writes

FRAME = b'RBOUT1 403 37\n{"error":"source capacity exhausted"}'


class CapacityObserverTests(unittest.TestCase):
    def observe(self, action):
        read, write = os.pipe()
        state = {'observer_errors': 0}
        owner = SimpleNamespace(_serial=True, _thread=threading.current_thread(),
            _parent=SimpleNamespace(_startup=SimpleNamespace(capacity=2),
                                    _retired=[object(), object()], next_sequence=None))
        try:
            with capacity_writes(state, owner, SimpleNamespace(_write_fd=write)):
                action(write)
            # Consume only our exact pipe. No descriptor/process census or peer.
            os.close(write)
            write = -1
            data = os.read(read, 4096)
        finally:
            os.close(read)
            if write != -1:
                os.close(write)
        self.assertEqual(state['observer_errors'], 0)
        self.assertEqual(state['fixed_write_bytes'], len(data))
        self.assertEqual(state['serial_capacity'], 2)
        self.assertEqual(state['retired'], 2)
        self.assertIsNone(state['next_sequence'])
        return state, data

    def test_actual_split_writes_and_other_thread_decode(self):
        def action(write):
            os.write(write, FRAME[:3])
            os.write(write, FRAME[3:])
            thread = threading.Thread(target=lambda: json.loads('{"other":true}'))
            thread.start()
            thread.join()
        state, data = self.observe(action)
        self.assertEqual(data, FRAME)
        self.assertTrue(state['fixed_write_matches'])
        self.assertEqual(state['new_json_reads'], 0)

    def test_actual_decode_and_wrong_fifo_bytes_falsify_claims(self):
        def action(write):
            self.assertEqual(json.loads('{"parsed":true}'), {'parsed': True})
            os.write(write, b'wrong denial')
        state, data = self.observe(action)
        self.assertEqual(data, b'wrong denial')
        self.assertFalse(state['fixed_write_matches'])
        self.assertEqual(state['new_json_reads'], 1)


if __name__ == '__main__':
    unittest.main()
