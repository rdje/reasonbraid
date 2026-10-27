"""Concrete close methods with small real fd slots; no runtime/VM constructors."""
from contextlib import ExitStack
import errno
import os
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_provider_credentials import CredentialLease
from harness_provider_stdin import CredentialStdin
from harness_runtime_profile import PinnedAsset
from harness_guest_sources import PreparedSource
from harness_runtime_dependencies import Executable
from harness_guest_vm import Images
import harness_private_store as store
from test_harness_private_store import fixture


def close_if_open(fd):
    try: os.close(fd)
    except OSError as error:
        if error.errno != errno.EBADF: raise


class DescriptorFamilyCloseControls(unittest.TestCase):
    def test_images_drain_and_preserve_every_native_and_stack_close_error(self):
        with fixture() as (_,root), root.walk('work',create=True,private=True) as work:
            work.create_file('source',b'small disk close slots')
            first = os.open('source',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
            second = os.open('source',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
            subject = Images.__new__(Images)
            subject.disk_fd,subject.disk_read_fd = first,second
            subject.closed = False; subject.stack = ExitStack()
            stack_failure = ValueError('synthetic stack cleanup failure')
            def stack_close(): raise stack_failure
            subject.stack.callback(stack_close)
            native_close = os.close; failures = []
            def close(fd):
                native_close(fd)
                if fd in (first,second):
                    error = OSError(errno.EIO,'controlled released disk close result')
                    failures.append(error); raise error
            try:
                with patch.object(os,'close',side_effect=close):
                    with self.assertRaises(BaseExceptionGroup) as result: subject.close()
                self.assertEqual(list(result.exception.exceptions),[*failures,stack_failure])
                self.assertEqual(len(failures),2)
                self.assertEqual((subject.disk_fd,subject.disk_read_fd),(-1,-1))
                subject.close()
            finally:
                close_if_open(first);close_if_open(second)

    def test_concrete_source_owners_do_not_retry_reused_fds_and_images_drain_siblings(self):
        for cls in (CredentialLease,CredentialStdin,PinnedAsset,PreparedSource,Executable,Images):
            with self.subTest(owner=cls.__name__), fixture() as (_,root), \
                    root.walk('work',create=True,private=True) as work:
                work.create_file('source',b'owned close slot')
                work.create_file('foreign',b'unrelated private resource')
                owned = os.open('source',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
                subject = cls.__new__(cls)
                drained = []; sibling = -1
                if cls is Images:
                    subject.disk_fd = owned
                    sibling = os.open('source',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
                    subject.disk_read_fd = sibling; subject.closed = False
                    subject.stack = ExitStack(); subject.stack.callback(lambda:drained.append(True))
                else:
                    subject.fd = owned; subject.closed = False
                    if cls is CredentialLease: subject._value = b'synthetic only'
                native_close = os.close; foreign = []; injected = []
                def ambiguous(fd):
                    native_close(fd)
                    if fd == owned and not injected:
                        injected.append(True)
                        replacement = os.open('foreign',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
                        if replacement != owned:
                            os.dup2(replacement,owned,inheritable=False);native_close(replacement)
                        foreign.append(owned)
                        raise OSError(errno.EIO,'controlled released descriptor close result')
                try:
                    with patch.object(os,'close',side_effect=ambiguous):
                        with self.assertRaises(OSError) as failure:
                            subject.close()
                    self.assertEqual(failure.exception.errno,errno.EIO)
                    first_drained = bool(drained)
                    subject.close(); subject.__exit__(None,None,None)
                    self.assertEqual(os.pread(foreign[0],64,0),b'unrelated private resource')
                    if cls is Images:
                        self.assertTrue(first_drained)
                        self.assertEqual(drained,[True])
                        self.assertEqual((subject.disk_fd,subject.disk_read_fd),(-1,-1))
                        with self.assertRaises(OSError): os.fstat(sibling)
                    else:
                        self.assertEqual(subject.fd,-1)
                finally:
                    if foreign: close_if_open(foreign[0])
                    if sibling >= 0: close_if_open(sibling)
                    if cls is Images: subject.stack.close()

    def test_credential_pipe_ctor_does_not_retry_writer_after_ambiguous_close(self):
        with fixture() as (_,root), root.walk('work',create=True,private=True) as work:
            work.create_file('foreign',b'unrelated private resource')
            lease = CredentialLease.__new__(CredentialLease)
            lease.deadline = time.monotonic()+3; lease.cancel = None
            native_pipe,native_close = os.pipe,os.close
            writer = []; foreign = []; injected = []
            def pipe():
                reader,output = native_pipe(); writer.append(output); return reader,output
            def ambiguous(fd):
                native_close(fd)
                if writer and fd == writer[0] and not injected:
                    injected.append(True)
                    replacement = os.open('foreign',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
                    if replacement != fd:
                        os.dup2(replacement,fd,inheritable=False);native_close(replacement)
                    foreign.append(fd)
                    raise OSError(errno.EIO,'controlled released writer close result')
            try:
                with patch.object(CredentialLease,'curl_stdin',return_value=b'synthetic header'), \
                        patch.object(os,'pipe',side_effect=pipe), \
                        patch.object(os,'close',side_effect=ambiguous):
                    with self.assertRaises(store.Refused): CredentialStdin(lease)
                self.assertEqual(os.pread(foreign[0],64,0),b'unrelated private resource')
            finally:
                if foreign: close_if_open(foreign[0])


if __name__ == '__main__':
    unittest.main()
