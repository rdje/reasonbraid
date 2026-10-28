"""Actual raw reader/clock/cancel custody; labeled start/join fault controls."""
import errno
import os
from pathlib import Path
import socket
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import harness_control_reader as readers
import harness_fixture_worker as fixture
import harness_private_store as store
import harness_raw_read_attempt as raw
from harness_worker_control import finish_channel
from harness_worker_parent import ParentWatch


class ControlReaderTests(unittest.TestCase):
    def test_exact_next_bytes_after_full_peer_exit_and_original_fixture_clock(self):
        channel, peer = socket.socketpair()
        with channel, peer:
            peer.sendall(b'DATANEXT'); peer.close()
            self.assertEqual(fixture._read(channel, 4, time.monotonic()+2), b'DATA')
            self.assertEqual(fixture._read(channel, 4, time.monotonic()+2), b'NEXT')
            self.assertGreaterEqual(channel.fileno(), 0)

        channel, peer = socket.socketpair()
        entered = []
        original = fixture.read_offer
        def offer(*args, **kwargs):
            entered.append(time.monotonic())
            return original(*args, **kwargs)
        def prepared(channel, value, *, started):
            self.assertLessEqual(started, entered[0])
            finish_channel(channel)
            return 'clock_probe_only'
        with channel, peer, patch.object(fixture, 'read_offer', offer), \
                patch.object(fixture, '_run_prepared_worker', prepared):
            import json
            body = json.dumps({'protocol':1, 'kind':'prepare', 'scope_id':'scope',
                'call_id':'call', 'profile':'target/profile.json', 'work':'target/work',
                'port':12345, 'lifetime_ms':2000}).encode()
            peer.sendall(len(body).to_bytes(4,'big')+body)
            self.assertEqual(fixture.run_worker(channel), 'clock_probe_only')

    def test_input_observed_unarmed_cannot_become_eligible_during_helper_start(self):
        channel, peer = socket.socketpair()
        entered, release = threading.Event(), threading.Event()
        original = readers.ControlReader.receive
        def delayed(reader, *args, **kwargs):
            entered.set()
            if not release.wait(2):
                raise AssertionError('test-owned read release missing')
            return original(reader, *args, **kwargs)
        with channel, peer, patch.object(readers.ControlReader, 'receive', delayed):
            watcher = ParentWatch(channel, deadline=time.monotonic()+4)
            try:
                peer.sendall(b'\0\0\0\x01x')
                self.assertTrue(entered.wait(1))
                watcher.arm(deadline=time.monotonic()+2)
                release.set()
                self.assertTrue(watcher.cancel.wait(2))
                self.assertEqual(watcher.reason, 'unexpected_input')
                self.assertFalse(watcher.available.is_set())
            finally:
                release.set(); watcher.close()
            self.assertTrue(watcher.reader_closed)

    def test_original_idle_wait_outlives_private_guard_without_idle_helper(self):
        channel, peer = socket.socketpair()
        native = raw.subprocess.Popen
        with channel, peer, patch.object(raw.subprocess, 'Popen', wraps=native) as launch:
            watcher = ParentWatch(channel, deadline=time.monotonic()+8)
            try:
                self.assertFalse(watcher.cancel.wait(5.1))
                launch.assert_not_called()
                peer.sendall(b'x')
                self.assertTrue(watcher.cancel.wait(2))
                self.assertEqual(watcher.reason, 'unexpected_input')
                self.assertEqual(launch.call_count, 1)
            finally:
                watcher.close()

    def test_invalid_original_watch_cut_refuses_before_thread_start(self):
        for deadline in (True, float('nan'), float('inf'), time.monotonic()-1,
                         time.monotonic()+31):
            # No native helper or thread exists on refusal.
            channel, peer = socket.socketpair()
            with channel, peer, patch.object(threading.Thread, 'start') as start:
                with self.assertRaises(store.Refused):
                    ParentWatch(channel, deadline=deadline)
                start.assert_not_called()

    def test_labeled_start_and_join_failures_preserve_original_custody(self):
        channel, peer = socket.socketpair()
        with channel, peer:
            reader = readers.ControlReader(channel)
            failed = RuntimeError('labeled failure before native thread start')
            with patch.object(threading.Thread, 'start', side_effect=failed):
                with self.assertRaises(RuntimeError) as raised:
                    reader.start(lambda: None, name='failed-reader-probe', stop=threading.Event())
            self.assertIs(raised.exception, failed)
            self.assertTrue(reader.closed)
            self.assertLess(reader.borrow.fd, 0)
            self.assertGreaterEqual(channel.fileno(), 0)

        channel, peer = socket.socketpair()
        with channel, peer:
            watcher = ParentWatch(channel, deadline=time.monotonic()+3)
            borrowed = watcher._reader.fileno()
            interrupted = InterruptedError(errno.EINTR, 'labeled first join interruption')
            with patch.object(watcher._thread, 'join', side_effect=interrupted):
                with self.assertRaises(readers.ReaderCleanupPending) as raised:
                    watcher.close()
            pending = raised.exception
            self.assertIs(pending.reader, watcher._reader)
            self.assertIn(interrupted, pending.errors)
            os.fstat(borrowed)
            pending.finish_cleanup()
            self.assertTrue(watcher.reader_closed)
            self.assertFalse(watcher._thread.is_alive())
            self.assertLess(watcher._reader.borrow.fd, 0)
            with patch.object(watcher._thread, 'join') as joined:
                pending.finish_cleanup()
            joined.assert_not_called()
            self.assertIn(interrupted, pending.errors)

    def test_actual_pending_helper_survives_join_and_recovers_without_rejoin(self):
        channel, peer = socket.socketpair()
        with channel, peer:
            watcher = ParentWatch(channel, deadline=time.monotonic()+4)
            watcher.arm(deadline=time.monotonic()+3)
            peer.sendall(b'\0\0')  # Actual helper waits for the rest of the header.
            until = time.monotonic()+2
            while time.monotonic() < until:
                active = watcher._reader.borrow._active
                if active is not None and active.child is not None:
                    break
                time.sleep(.005)
            else:
                watcher.close()
                self.fail('actual original read helper did not start')
            child = active.child
            first = InterruptedError(errno.EINTR, 'labeled reader cleanup interruption')
            retry = InterruptedError(errno.EINTR, 'labeled wrapper cleanup interruption')
            with patch.object(raw, 'kill_and_reap', side_effect=[first, retry]):
                with self.assertRaises(readers.ReaderCleanupPending) as raised:
                    watcher.close()
            pending = raised.exception
            self.assertIs(pending.reader.pending_read.child, child)
            self.assertFalse(watcher._thread.is_alive())
            self.assertIn(first, pending.errors)
            self.assertIn(retry, pending.errors)
            os.fstat(watcher._reader.borrow.fd)
            with patch.object(watcher._thread, 'join', side_effect=AssertionError('already joined')):
                pending.finish_cleanup()
            self.assertIsNotNone(child.returncode)
            self.assertTrue(watcher.reader_closed)
            self.assertIn(first, pending.errors)
            self.assertIn(retry, pending.errors)
            self.assertFalse(watcher.available.is_set())


if __name__ == '__main__':
    unittest.main()
