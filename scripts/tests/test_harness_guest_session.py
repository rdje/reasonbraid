"""Actual protected session storage with small pins and no runtime process."""
from contextlib import contextmanager
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import pickle
import stat
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_session as session
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_monitored_worker import fixture


class FixedRuntime:
    def __init__(self, name):
        if name != 'qemu-system-aarch64':
            raise AssertionError('only the fixed runtime role is allowed')
        self.closed = False

    def check(self):
        if self.closed:
            raise store.Refused('closed synthetic runtime')

    def close(self):
        self.closed = True

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()


@contextmanager
def inputs():
    with fixture() as parent, parent.walk('assets', create=True, private=True) as assets, \
            parent.walk('attempts', create=True, private=True) as attempts, \
            parent.walk('artifacts', create=True, private=True) as artifacts:
        body = b'fixed source'
        assets.create_file('small.dat', body)
        parent.create_file('profile.json', json.dumps({
            'version': 1, 'profile': session.policy.PROFILE_ID,
            'assets': assets.relative, 'attempts': attempts.relative,
        }).encode())
        bodies = {'kernel': b'kernel', 'drivers.squashfs': b'driver', 'initramfs.gz': b'compressed'}
        pins = {name: (len(value), hashlib.sha256(value).hexdigest()) for name, value in bodies.items()}
        for name, value in bodies.items():
            artifacts.create_file(name, value)
        artifacts.create_file('current-qualification.json', json.dumps({
            'work': artifacts.relative, 'encoding': {'gzip': {
                'encoded_bytes_known_written': pins['initramfs.gz'][0],
                'encoded_sha256_complete_chunks': pins['initramfs.gz'][1],
            }},
        }).encode())
        with patch.object(session.policy, 'supported_host', return_value=True), \
                patch.object(session.policy, 'ASSETS', {'small.dat': (len(body), hashlib.sha256(body).hexdigest())}), \
                patch.object(session.vm.artifacts, 'qualifies', return_value=True), \
                patch.object(session.vm.composite, 'DISK_BYTES', 4096), \
                patch.object(session.vm, 'DISK_SHA256', hashlib.sha256(b'\0'*4096).hexdigest()), \
                patch.object(session.vm.composite, 'PINS', {'kernel': pins['kernel'], 'drivers': pins['drivers.squashfs']}), \
                patch.object(session, 'Executable', FixedRuntime), \
                patch.object(monitor, '_run', side_effect=AssertionError('preparation must not run a process')):
            yield parent.relative+'/profile.json', artifacts.relative, attempts


def prepare(profile, artifacts):
    return session.GuestSession(profile, artifacts, deadline=time.monotonic()+3, cancel=lambda: False)


class GuestSessionControls(unittest.TestCase):
    def test_original_private_preparation_receipt_and_close_without_launch(self):
        with inputs() as (profile, artifacts, attempts):
            owner = prepare(profile, artifacts)
            receipt = owner.receipt()
            self.assertEqual(receipt['state'], 'protected-guest-prepared')
            self.assertEqual(receipt['profile'], profile)
            self.assertEqual(receipt['artifacts'], artifacts)
            self.assertTrue(receipt['attempt'].startswith(attempts.relative+'/guest-'))
            self.assertFalse(receipt['launch_qualified'])
            self.assertFalse(receipt['runtime_dependencies_qualified'])
            self.assertEqual(receipt['vm_starts'], 0)
            self.assertEqual(receipt['provider_requests'], 0)
            marker = json.loads(owner._work.read_file('owner.json'))
            self.assertEqual(marker['attempt'], receipt['attempt'])
            self.assertEqual(stat.S_IMODE(os.fstat(owner._work.fd).st_mode), 0o700)
            for fd in owner._fifos.values():
                self.assertTrue(stat.S_ISFIFO(os.fstat(fd).st_mode))
                self.assertFalse(os.get_inheritable(fd))
            fds = [owner._work.fd, *owner._fifos.values(), *owner._images.pass_fds]
            runtime_owner = owner._qemu
            owner.close(); owner.close()
            self.assertTrue(runtime_owner.closed)
            for fd in fds:
                with self.assertRaises(OSError):
                    os.fstat(fd)
            with attempts.walk(receipt['attempt'].rsplit('/', 1)[1], private=True) as retained:
                self.assertEqual(json.loads(retained.read_file('owner.json')), marker)

    def test_unique_attempts_and_live_owner_cannot_be_copied_or_reinitialized(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as first, \
                prepare(profile, artifacts) as second:
            self.assertNotEqual(first.receipt()['attempt'], second.receipt()['attempt'])
            for action in (lambda: copy.copy(first), lambda: copy.deepcopy(first), lambda: pickle.dumps(first),
                           lambda: first.__init__(profile, artifacts, deadline=time.monotonic()+3, cancel=lambda: False)):
                with self.assertRaises(TypeError):
                    action()
            first.check(); second.check()

    def test_expired_cancelled_or_overlapping_inputs_start_no_attempt(self):
        with inputs() as (profile, artifacts, attempts):
            for deadline, cancel in ((None, lambda: False), (time.monotonic()-1, lambda: False),
                                     (time.monotonic()+3, lambda: True), (time.monotonic()+3, None)):
                with self.assertRaises(store.Refused):
                    session.GuestSession(profile, artifacts, deadline=deadline, cancel=cancel)
            with self.assertRaises(store.Refused):
                prepare(profile, attempts.relative)
            self.assertEqual(os.listdir(attempts.fd), [])

    def test_collided_name_is_not_adopted_or_repaired(self):
        with inputs() as (profile, artifacts, attempts):
            name = 'guest-'+'0'*32
            os.mkdir(name, 0o700, dir_fd=attempts.fd)
            with attempts.walk(name, private=True) as original:
                original.create_file('keep', b'original bytes')
                class FixedId:
                    hex = '0'*32
                with patch.object(session.uuid, 'uuid4', return_value=FixedId()):
                    with self.assertRaises(store.Refused):
                        prepare(profile, artifacts)
                self.assertEqual(original.read_file('keep'), b'original bytes')
                self.assertEqual(os.listdir(attempts.fd), [name])

    def test_changed_work_name_refuses_and_close_never_deletes_replacement(self):
        with inputs() as (profile, artifacts, attempts):
            owner = prepare(profile, artifacts)
            name = owner.receipt()['attempt'].rsplit('/', 1)[1]
            os.rename(name, 'held-original', src_dir_fd=attempts.fd, dst_dir_fd=attempts.fd)
            os.mkdir(name, 0o700, dir_fd=attempts.fd)
            with attempts.walk(name, private=True) as replacement:
                replacement.create_file('keep', b'replacement bytes')
                with self.assertRaises(store.Refused):
                    with owner:
                        self.fail('changed preparation entered')
                self.assertTrue(owner._closed)
                owner.close()
                self.assertEqual(replacement.read_file('keep'), b'replacement bytes')

    def test_context_forwards_original_pending_cleanup_before_any_outer_scope_closes(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            class Child:
                returncode = None
                stdout, stderr = io.BytesIO(), io.BytesIO()
            child = Child()
            fds = [owner._work.fd, *owner._fifos.values(), *owner._images.pass_fds,
                   owner._profile.assets['small.dat'].fd]
            observed = []

            def consume(original):
                try:
                    observed.append(original is child and not owner._qemu.closed
                                    and all(os.fstat(fd).st_ino > 0 for fd in fds))
                except OSError:
                    observed.append(False)
                original.returncode = -15  # finish even when an assertion will fail

            with patch.object(runtime, 'kill_and_reap', side_effect=consume):
                with self.assertRaises(store.Refused):
                    with owner:
                        raise monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})
            self.assertEqual(observed, [True])
            self.assertTrue(owner._qemu.closed)
            for fd in fds:
                with self.assertRaises(OSError):
                    os.fstat(fd)


if __name__ == '__main__':
    unittest.main()
