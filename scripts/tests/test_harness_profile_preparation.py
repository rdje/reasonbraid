"""Small protected profile/asset files, original cooperative preparation cuts."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_runtime_profile as profile
import harness_private_store as store
from test_harness_monitored_worker import fixture


@contextmanager
def inputs():
    with fixture() as parent, parent.walk('assets', create=True, private=True) as assets, \
            parent.walk('attempts', create=True, private=True) as attempts:
        body = b'a'*(2*profile.CHUNK_BYTES+17)
        assets.create_file('small.dat', body, maximum=len(body))
        parent.create_file('profile.json', json.dumps({
            'version': 1, 'profile': profile.PROFILE_ID,
            'assets': assets.relative, 'attempts': attempts.relative,
        }).encode())
        identity = os.stat('small.dat', dir_fd=assets.fd, follow_symlinks=False)
        with patch.object(profile, 'supported_host', return_value=True), \
                patch.object(profile, 'ASSETS', {'small.dat': (len(body), hashlib.sha256(body).hexdigest())}):
            yield parent.relative+'/profile.json', (identity.st_dev, identity.st_ino)


class ProfilePreparationControls(unittest.TestCase):
    def test_invalid_expired_or_precancelled_work_refuses_before_root_open(self):
        with inputs() as (path, _), patch.object(store.Directory, 'root') as root:
            for deadline in (True, 'later', float('nan'), float('inf'), time.monotonic()-1):
                with self.assertRaises(store.Refused):
                    profile.QualifiedProfile(path, deadline=deadline)
            for cancel in (True, object(), lambda: True):
                with self.assertRaises(store.Refused):
                    profile.QualifiedProfile(path, deadline=time.monotonic()+3, cancel=cancel)
            root.assert_not_called()

    def during_read(self, expire):
        with inputs() as (path, identity):
            cancelled = threading.Event()
            clock = [100.0]
            original_read = os.read
            captured = []

            def read(fd, count):
                metadata = os.fstat(fd)
                data = original_read(fd, count)
                if (metadata.st_dev, metadata.st_ino) == identity:
                    captured.append(fd)
                    if expire:
                        clock[0] = 102.0
                    else:
                        cancelled.set()
                return data

            with patch.object(profile.os, 'read', side_effect=read), \
                    patch.object(profile.time, 'monotonic', side_effect=lambda: clock[0]):
                with self.assertRaises(store.Refused):
                    profile.QualifiedProfile(path, deadline=101.0, cancel=cancelled.is_set)
            self.assertEqual(len(captured), 1, 'stop after the original first bounded asset read')
            for fd in captured:
                with self.assertRaises(OSError):
                    os.fstat(fd)

    def test_original_cancellation_during_asset_read_closes_partial_descriptor(self):
        self.during_read(False)

    def test_original_deadline_during_asset_read_closes_partial_descriptor(self):
        self.during_read(True)

    def test_bounded_preparation_preserves_late_metadata_checks_and_close(self):
        with inputs() as (path, _):
            cancelled = threading.Event()
            with profile.QualifiedProfile(path, deadline=time.monotonic()+3, cancel=cancelled.is_set) as held:
                fd = held.assets['small.dat'].fd
                cancelled.set()
                # Later checking/closing original resources is not new work.
                held.check()
                self.assertFalse(held.receipt()['launch_qualified'])
                os.fstat(fd)
            with self.assertRaises(OSError):
                os.fstat(fd)

    def test_legacy_default_preparation_keeps_existing_protected_snapshot(self):
        with inputs() as (path, _):
            with profile.QualifiedProfile(path) as held:
                self.assertEqual(held.receipt()['state'], 'protected-assets-qualified')
                self.assertEqual(held.receipt()['vm_starts'], 0)
                self.assertFalse(held.receipt()['runtime_dependencies_qualified'])


if __name__ == '__main__':
    unittest.main()
