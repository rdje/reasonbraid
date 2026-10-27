"""Ambiguous native close must not let a wrapper close a reused foreign fd."""
import errno
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from test_harness_private_store import fixture


class DescriptorCloseControls(unittest.TestCase):
    def test_ambiguous_close_never_retries_a_reused_file_or_directory_descriptor(self):
        for kind in ('file','directory'):
            with self.subTest(kind=kind), fixture() as (_,root), \
                    root.walk('work',create=True,private=True) as work:
                work.create_file('body',b'original source')
                work.create_file('foreign',b'unrelated private resource')
                if kind == 'file':
                    subject = HeldBytes(work,'body',b'original source',maximum=64)
                else:
                    subject = work.walk('source',create=True,private=True)
                original_fd = subject.fd
                native_close = os.close
                def ambiguous(fd):
                    native_close(fd)
                    if fd == original_fd:
                        raise OSError(errno.EIO,'controlled close reported after release')
                with patch.object(os,'close',side_effect=ambiguous):
                    with self.assertRaises(OSError):
                        subject.close()
                foreign = os.open('foreign',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
                if foreign != original_fd:
                    os.dup2(foreign,original_fd,inheritable=False)
                    native_close(foreign)
                    foreign = original_fd
                pin = os.fstat(foreign)
                try:
                    subject.close()
                    subject.__exit__(None,None,None)
                    held = os.fstat(foreign)
                    self.assertEqual((held.st_dev,held.st_ino),(pin.st_dev,pin.st_ino))
                    self.assertEqual(os.pread(foreign,64,0),b'unrelated private resource')
                    self.assertEqual(subject.fd,-1)
                finally:
                    try: native_close(foreign)
                    except OSError as error:
                        if error.errno != errno.EBADF: raise


if __name__ == '__main__':
    unittest.main()
