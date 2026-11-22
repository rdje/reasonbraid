"""Native harness_native_file.py/harness_native_owned_fd.c validation FD custody."""
import dis
import errno
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_native_file as native
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from test_harness_held_bytes_acquisition import matching_descriptors
from test_harness_private_store import fixture

BODY = b'synthetic directory validation input'


def in_validation(frame):
    while frame is not None:
        if frame.f_code.co_filename == native.__file__:
            return True
        frame = frame.f_back
    return False


@unittest.skipUnless(sys.platform in ('darwin', 'linux'), 'native Unix FD contract')
class NativeValidationAcquisitionControls(unittest.TestCase):
    def exercise(self, point):
        with fixture() as (path, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            work.create_file('canary', b'unrelated directory validation canary')
            info = native.ROOT.stat()
            identity = (info.st_dev, info.st_ino)
            baseline = matching_descriptors(identity)
            cause = KeyboardInterrupt('controlled validation ' + point)
            observed = set()
            fired = False
            caught = None
            subjects = {native.__file__, store.__file__}

            def interrupt(frame, event, _argument):
                nonlocal fired
                if frame.f_code.co_filename not in subjects or not in_validation(frame):
                    return None
                frame.f_trace_opcodes = True
                if event != 'opcode' or fired:
                    return interrupt
                acquired = matching_descriptors(identity) - baseline
                opcode = dis.opname[frame.f_code.co_code[frame.f_lasti]]
                registration = opcode in ('BEFORE_WITH', 'LOAD_SPECIAL')
                if acquired and (point == 'publication' or registration):
                    observed.update(acquired)
                    fired = True
                    raise cause
                return interrupt

            with (path / 'work/canary').open('rb') as canary:
                pin = os.fstat(canary.fileno())
                previous = sys.gettrace()
                try:
                    sys.settrace(interrupt)
                    with HeldBytes(work, 'body', BODY, maximum=64) as held:
                        held.check()
                except KeyboardInterrupt as error:
                    caught = error
                finally:
                    sys.settrace(previous)
                cause.__traceback__ = None
                leaked = matching_descriptors(identity) - baseline
                try:
                    self.assertIs(caught, cause)
                    self.assertTrue(fired, 'observe actual validation directory acquisition')
                    self.assertEqual(len(observed), 1)
                    self.assertFalse(leaked, f'{point} stranded a validation directory descriptor')
                finally:
                    # A failing control closes only the exact newly observed own
                    # directory descriptors; existing root handles stay untouched.
                    for fd in leaked & observed:
                        current = os.fstat(fd)
                        self.assertEqual((current.st_dev, current.st_ino), identity)
                        os.close(fd)
                    current = os.fstat(canary.fileno())
                    self.assertEqual((current.st_dev, current.st_ino), (pin.st_dev, pin.st_ino))
                    self.assertEqual(canary.read(), b'unrelated directory validation canary')
                self.assertEqual(matching_descriptors(identity), baseline)

    def test_interruption_before_validation_context_registration_releases_directory(self):
        self.exercise('registration')

    def test_interruption_during_validation_directory_publication_releases_directory(self):
        self.exercise('publication')

    def test_live_validation_closes_temporary_directories_and_keeps_file_owner(self):
        with fixture() as (_, root), root.walk('work', create=True, private=True) as work:
            work.create_file('body', BODY)
            info = native.ROOT.stat()
            identity = (info.st_dev, info.st_ino)
            baseline = matching_descriptors(identity)
            with HeldBytes(work, 'body', BODY, maximum=64) as held:
                held.check()
                self.assertEqual(matching_descriptors(identity), baseline)
                self.assertEqual(os.pread(held.fd, 64, 0), BODY)
            self.assertEqual(matching_descriptors(identity), baseline)

    def test_validation_drains_directories_and_preserves_first_and_both_close_errors(self):
        native._load(native.identity()[0])
        first = KeyboardInterrupt('controlled directory validation failure')
        leaf = OSError(errno.EIO, 'controlled scripts close after release')
        anchor = OSError(errno.EIO, 'controlled root close after release')
        original = native._check_directory
        errors = [leaf, anchor]
        info = native.ROOT.stat()
        identity = (info.st_dev, info.st_ino)
        baseline = matching_descriptors(identity)

        def check_then_fail(owner, path):
            original(owner, path)
            if path == native.ROOT / 'scripts':
                raise first

        def close_then_fail(owner):
            owner.close()
            raise errors.pop(0)

        with patch.object(native, '_check_directory', side_effect=check_then_fail), \
                patch.object(native, '_close_directory_owner', side_effect=close_then_fail) as close:
            with self.assertRaises(BaseExceptionGroup) as caught:
                native.regular(native.ROOT, native.ROOT / native.INPUTS[0], 256 * 1024)
        self.assertEqual(caught.exception.exceptions, (first, leaf, anchor))
        self.assertEqual(close.call_count, 2)
        self.assertEqual(errors, [])
        self.assertEqual(matching_descriptors(identity), baseline)


if __name__ == '__main__':
    unittest.main()
