"""Small real image descriptors and injected original cleanup; no VM launch."""
from contextlib import contextmanager
import hashlib
import io
import json
import os
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_vm as vm
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_monitored_worker import fixture


@contextmanager
def small_images():
    with fixture() as parent, parent.walk('artifacts', create=True, private=True) as artifacts, \
            parent.walk('work', create=True, private=True) as work:
        bodies = {'kernel': b'kernel', 'drivers.squashfs': b'driver', 'initramfs.gz': b'compressed'}
        pins = {name: (len(body), hashlib.sha256(body).hexdigest()) for name, body in bodies.items()}
        for name, body in bodies.items():
            artifacts.create_file(name, body)
        artifacts.create_file('current-qualification.json', json.dumps({
            'work': artifacts.relative, 'encoding': {'gzip': {
                'encoded_bytes_known_written': pins['initramfs.gz'][0],
                'encoded_sha256_complete_chunks': pins['initramfs.gz'][1],
            }},
        }).encode())
        # Only image geometry/qualification is synthetic. Image opening, pinning,
        # ownership, disk creation and descriptor closure are the actual APIs.
        with patch.object(vm.artifacts, 'qualifies', return_value=True), \
                patch.object(vm.composite, 'DISK_BYTES', 4096), \
                patch.object(vm, 'DISK_SHA256', hashlib.sha256(b'\0'*4096).hexdigest()), \
                patch.object(vm.composite, 'PINS', {'kernel': pins['kernel'], 'drivers': pins['drivers.squashfs']}):
            images = vm.Images(artifacts, work, deadline=time.monotonic()+3, cancel=lambda: False)
            try:
                yield images
            finally:
                images.close()


class OriginalChild:
    """Synthetic cleanup owner only; no PID or process is created by this test."""
    def __init__(self, returncode=None):
        self.returncode = returncode
        self.stdout, self.stderr = io.BytesIO(), io.BytesIO()


class GuestCleanupControls(unittest.TestCase):
    def still_open(self, images, fds):
        # Observe without throwing inside the synthetic reaper: a regression
        # must fail the assertion after reaping, not strand the retry loop.
        try:
            if images.closed:
                return False
            images.work.check()
            for fd in fds:
                os.fstat(fd)
            return True
        except (OSError, store.Refused):
            return False

    def assert_closed(self, images, fds):
        self.assertTrue(images.closed)
        for fd in fds:
            with self.assertRaises(OSError):
                os.fstat(fd)

    def test_monitored_pending_keeps_original_images_through_interrupted_cleanup(self):
        with small_images() as images:
            fds = [source.fd for source in images.held.values()] + [images.disk_fd, images.disk_read_fd]
            child = OriginalChild()
            calls = []
            observations = []
            interrupted = KeyboardInterrupt('synthetic cleanup interruption')
            pending = monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})

            def cleanup(original):
                observations.append(original is child and self.still_open(images, fds))
                calls.append(original)
                if len(calls) == 1:
                    raise interrupted
                original.returncode = -15

            with patch.object(runtime, 'kill_and_reap', side_effect=cleanup), \
                    patch.object(runtime.time, 'sleep'):
                with self.assertRaises(KeyboardInterrupt) as caught:
                    with images:
                        raise pending
            self.assertEqual(len(calls), 2)
            self.assertIs(caught.exception, interrupted)
            self.assertIs(caught.exception.__context__, pending)
            self.assertEqual(observations, [True, True])
            self.assertTrue(child.stdout.closed and child.stderr.closed)
            self.assert_closed(images, fds)

    def test_public_query_pending_consumes_that_same_owner_before_images_close(self):
        with small_images() as images:
            fds = list(images.pass_fds)
            child = OriginalChild()
            pending = runtime.PublicCommandCleanupPending(child, images.work)
            observations = []

            def cleanup(original):
                observations.append(original is child and self.still_open(images, fds))
                original.returncode = -15

            with patch.object(runtime, 'kill_and_reap', side_effect=cleanup) as consume:
                with self.assertRaises(store.Refused):
                    with images:
                        raise pending
                # Exact original owner's public idempotency must hold; wrapping
                # a copied child/receipt instead would leave this owner unfinished.
                pending.finish_cleanup()
                self.assertEqual(consume.call_count, 1)
            self.assertEqual(observations, [True])
            self.assert_closed(images, fds)

    def test_reaped_uncertainty_refuses_without_retrying_child(self):
        with small_images() as images:
            fds = list(images.pass_fds)
            child = OriginalChild(returncode=0)
            with patch.object(runtime, 'kill_and_reap', side_effect=AssertionError('must not retry reaped child')):
                with self.assertRaises(store.Refused):
                    with images:
                        raise monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})
            self.assert_closed(images, fds)

    def test_ordinary_exit_closes_and_preserves_original_error(self):
        with small_images() as images:
            fds = list(images.pass_fds)
            with self.assertRaisesRegex(ValueError, 'ordinary original error'):
                with images:
                    raise ValueError('ordinary original error')
            self.assert_closed(images, fds)


if __name__ == '__main__':
    unittest.main()
