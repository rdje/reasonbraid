"""Exercise harness_native_owned_fd.c acquisition/registration via HeldBytes."""
from contextlib import ExitStack
import errno
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_provider_fixture import HeldBytes
import harness_provider_fixture as transport
from harness_native_file import open_readonly_at
from test_harness_private_store import fixture

BODY = b'synthetic acquisition input'


def matching_descriptors(identity):
    # /dev/fd is a read-only native OS census, never project-owned storage.
    found = set()
    for name in os.listdir('/dev/fd'):
        if not name.isdecimal():
            continue
        fd = int(name)
        try:
            held = os.fstat(fd)
        except OSError as error:
            if error.errno != errno.EBADF:
                raise
        else:
            if (held.st_dev, held.st_ino) == identity:
                found.add(fd)
    return found


def register(stack, work):
    # The normal consumer expression: the constructor returns before registration.
    stack.enter_context(HeldBytes(work, 'body', BODY, maximum=64))


@unittest.skipUnless(sys.platform in ('darwin', 'linux'), 'native Unix FD contract')
class HeldBytesAcquisitionControls(unittest.TestCase):
    def exercise_interruption(self, point):
        with fixture() as (path, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            work.create_file('canary', b'unrelated native canary')
            info = (path / 'work/body').stat()
            identity = (info.st_dev, info.st_ino)
            self.assertEqual(matching_descriptors(identity), set())
            cause = KeyboardInterrupt('controlled ' + point)
            observed = set()
            fired = False
            caught = None
            target = HeldBytes.__init__.__code__ if point == 'publication' else register.__code__

            def interrupt(frame, event, _argument):
                nonlocal fired
                if frame.f_code is not target:
                    return None
                frame.f_trace_opcodes = True
                if event != 'opcode' or fired:
                    return interrupt
                actual = matching_descriptors(identity)
                if actual and (point != 'publication'
                               or getattr(frame.f_locals['self'], 'fd', -1) == -1):
                    observed.update(actual)
                    fired = True
                    raise cause
                return interrupt

            with (path / 'work/canary').open('rb') as canary:
                canary_identity = os.fstat(canary.fileno())
                previous = sys.gettrace()
                try:
                    with ExitStack() as stack:
                        sys.settrace(interrupt)
                        if point == 'publication':
                            stack.enter_context(HeldBytes(work, 'body', BODY, maximum=64))
                        else:
                            register(stack, work)
                except KeyboardInterrupt as error:
                    caught = error
                finally:
                    sys.settrace(previous)

                self.assertIs(caught, cause)
                # Release trace frames before checking custody, retaining the exact cause.
                cause.__traceback__ = None
                leaked = matching_descriptors(identity)
                try:
                    self.assertTrue(fired, 'observe an actual acquired descriptor')
                    self.assertEqual(len(observed), 1)
                    self.assertFalse(leaked, f'{point} stranded its acquired descriptor')
                finally:
                    # A failing baseline must not strand descriptors itself. Close only
                    # descriptors observed at the interruption and still on this file.
                    for fd in leaked & observed:
                        held = os.fstat(fd)
                        self.assertEqual((held.st_dev, held.st_ino), identity)
                        os.close(fd)
                    held = os.fstat(canary.fileno())
                    self.assertEqual((held.st_dev, held.st_ino),
                                     (canary_identity.st_dev, canary_identity.st_ino))
                    self.assertEqual(canary.read(), b'unrelated native canary')

    def test_interruption_after_native_open_before_field_publication_closes_own_descriptor(self):
        self.exercise_interruption('publication')

    def test_interruption_after_return_before_context_registration_closes_own_descriptor(self):
        self.exercise_interruption('registration')

    def test_live_owner_retains_readonly_noninheritable_file_until_context_exit(self):
        import fcntl
        with fixture() as (path, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            info = (path / 'work/body').stat()
            identity = (info.st_dev, info.st_ino)
            with HeldBytes(work, 'body', BODY, maximum=64) as held:
                fd = held.fd
                self.assertEqual(matching_descriptors(identity), {fd})
                self.assertFalse(os.get_inheritable(fd))
                self.assertEqual(fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE, os.O_RDONLY)
                self.assertTrue(fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_NONBLOCK)
                held.check()
                held.rewind()
                self.assertEqual(os.read(fd, len(BODY)), BODY)
            self.assertEqual(held.fd, -1)
            self.assertEqual(matching_descriptors(identity), set())

    def test_native_close_failure_claims_before_error_and_preserves_reused_canary(self):
        with fixture() as (_, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            work.create_file('canary', b'unrelated native canary')
            owner = open_readonly_at(work.fd, 'body')
            fd = owner.fileno()
            os.close(fd)  # Known test-owned fault: native close will now report EBADF.
            with self.assertRaises(OSError) as caught:
                owner.close()
            self.assertEqual(caught.exception.errno, errno.EBADF)
            self.assertEqual(owner.fileno(), -1)
            canary = os.open('canary', os.O_RDONLY | os.O_CLOEXEC, dir_fd=work.fd)
            if canary != fd:
                os.dup2(canary, fd, inheritable=False)
                os.close(canary)
                canary = fd
            try:
                pin = os.fstat(canary)
                owner.close()
                del owner
                held = os.fstat(canary)
                self.assertEqual((held.st_dev, held.st_ino), (pin.st_dev, pin.st_ino))
                self.assertEqual(os.pread(canary, 64, 0), b'unrelated native canary')
            finally:
                os.close(canary)

    def test_constructor_keeps_the_first_interruption_and_cleanup_error(self):
        with fixture() as (path, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            info = (path / 'work/body').stat()
            first = KeyboardInterrupt('controlled validation interruption')
            cleanup = OSError(errno.EIO, 'controlled cleanup after native release')

            def close_then_fail(owner):
                owner.close()
                raise cleanup

            with patch.object(HeldBytes, 'check', side_effect=first), \
                    patch.object(transport, '_close_file_owner', side_effect=close_then_fail) as close:
                with self.assertRaises(BaseExceptionGroup) as caught:
                    HeldBytes(work, 'body', BODY, maximum=64)
            self.assertEqual(caught.exception.exceptions, (first, cleanup))
            self.assertEqual(close.call_count, 1)
            self.assertEqual(matching_descriptors((info.st_dev, info.st_ino)), set())


if __name__ == '__main__':
    unittest.main()
