"""Actual metadata FD lifetime during independent original Session closure."""
import os
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_harness_guest_broker_inputs import prepare, sources


class GuestBrokerLifetimeControls(unittest.TestCase):
    def test_original_session_close_cannot_release_FDs_during_broker_metadata_inspection(self):
        with sources() as (value, _, _, _):
            owner = prepare(value)
            guest = owner.guest
            original_check = guest._profile.check
            lock = guest._inference_lock
            entered, release, close_attempted, closed = (threading.Event() for _ in range(4))
            retained, results = [], []
            fds = [guest._profile.assets['small.dat'].fd, guest._work.fd,
                   *guest._fifos.values(), *guest._images.pass_fds]

            class ObservedLock:
                def __enter__(self):
                    if threading.current_thread().name == 'guest-close-control':
                        close_attempted.set()
                    return lock.__enter__()
                def __exit__(self, *args):
                    return lock.__exit__(*args)

            def inspect_profile():
                # Session._check has already admitted its open-state check.
                entered.set()
                if not release.wait(2):
                    raise AssertionError('coordinator did not release metadata inspection')
                try:
                    retained.append(all(os.fstat(fd).st_ino > 0 for fd in fds))
                except OSError:
                    retained.append(False)
                original_check()

            def inspect():
                try:
                    owner.check(); results.append('checked')
                except BaseException as error:
                    results.append(type(error).__name__)

            def close_guest():
                try:
                    guest.close()
                finally:
                    closed.set()

            checker = threading.Thread(target=inspect, name='broker-inspection-control')
            closer = threading.Thread(target=close_guest, name='guest-close-control')
            try:
                with patch.object(guest, '_inference_lock', ObservedLock()), \
                        patch.object(guest._profile, 'check', side_effect=inspect_profile):
                    checker.start()
                    self.assertTrue(entered.wait(2))
                    closer.start()
                    self.assertTrue(close_attempted.wait(2))
                    # If inspection leaves the original lock free, consume an
                    # actual close before releasing its paused source read.
                    available = lock.acquire(blocking=False)
                    if available:
                        lock.release()
                        self.assertTrue(closed.wait(2))
                    release.set()
                    checker.join(timeout=2); closer.join(timeout=2)
                    self.assertFalse(checker.is_alive()); self.assertFalse(closer.is_alive())
                self.assertEqual(retained, [True], 'original FDs closed during metadata inspection')
                self.assertEqual(results, ['checked'])
                self.assertTrue(closed.is_set())
                for fd in fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
            finally:
                release.set()
                if checker.ident is not None:
                    checker.join()
                if closer.ident is not None:
                    closer.join()
                owner.close()


if __name__ == '__main__':
    unittest.main()
