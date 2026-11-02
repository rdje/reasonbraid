"""Controlled actual file/FD custody, not public-asset or runtime qualification."""
import copy
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import pickle
import sys
import tempfile
import threading
import time
from types import MappingProxyType
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_images as images
import harness_private_store as store
from project_env import local_directory


@contextmanager
def archive():
    parent = local_directory(store.ROOT, 'target/harness-gateway-probes/mailbox-boot-controls')
    with tempfile.TemporaryDirectory(dir=parent) as temporary, store.Directory.root(Path(temporary)) as root:
        with root.walk('artifacts', create=True, private=True) as directory:
            bodies = {'kernel':b'kernel fixture', 'initramfs.gz':b'mailbox archive fixture',
                      'drivers.squashfs':b'drivers fixture'}
            pins = MappingProxyType({name:(len(data),hashlib.sha256(data).hexdigest())
                                     for name,data in bodies.items()})
            receipt = {'work':directory.relative, 'program_variant':images.program.MAILBOX_INPUT_DIAGNOSTIC,
                       'encoding':{'gzip':{'encoded_bytes_known_written':pins['initramfs.gz'][0],
                                          'encoded_sha256_complete_chunks':pins['initramfs.gz'][1]}}}
            for name,data in bodies.items():
                directory.create_file(name,data)
            directory.create_file(images.QUALIFICATION_NAME,json.dumps(receipt).encode())
            # These small fixture pins and metadata judge exercise custody only.
            # The separately run actual archive diagnostic has no patched inputs.
            with patch.object(images,'BOOT_PINS',pins), patch.object(images.artifacts,'qualifies',return_value=True):
                yield directory, bodies, receipt


def descriptors(owner):
    return [owner._qualification.fd, *(source.fd for source in owner._sources.values())]


class MailboxBootSourceControls(unittest.TestCase):
    def test_original_readonly_files_cursor_independent_inspection_and_close_once(self):
        with archive() as (directory,bodies,_):
            cut=time.monotonic()+5
            owner=images.MailboxBootSources(directory,deadline=cut,cancel=lambda:False)
            held=descriptors(owner)
            self.assertIs(owner.artifact_directory,directory)
            self.assertEqual(owner.deadline,cut)
            self.assertEqual(len(held),4)
            for name,source in owner._sources.items():
                self.assertEqual(os.pread(source.fd,len(bodies[name])+1,0),bodies[name])
                self.assertFalse(os.get_inheritable(source.fd))
                with self.assertRaises(OSError): os.write(source.fd,b'changed')
                os.lseek(source.fd,0,os.SEEK_END)
            owner.check_preparation()
            self.assertFalse(owner.receipt()['image_qualified'])
            self.assertEqual(owner.receipt()['vm_starts'],0)
            with self.assertRaises(TypeError): owner.pins['kernel']=(1,'a'*64)
            for operation in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),lambda:pickle.dumps(owner),
                              lambda:owner.__init__(directory,deadline=cut,cancel=lambda:False)):
                with self.assertRaises(TypeError): operation()
            with self.assertRaises(AttributeError): owner._deadline=time.monotonic()+10
            with self.assertRaises(AttributeError): del owner._qualification
            self.assertNotIn(directory.relative,repr(owner))
            owner.close()
            with patch.object(os,'close',side_effect=AssertionError('second native close')):
                owner.close()
            for fd in held:
                with self.assertRaises(OSError): os.fstat(fd)
            self.assertEqual(len(os.listdir(store.ROOT/directory.relative)),4)

    def test_first_cut_and_cancellation_do_not_renew_or_block_inspection_cleanup(self):
        with archive() as (directory,_,_):
            cancelled=threading.Event();cut=time.monotonic()+5
            with images.MailboxBootSources(directory,deadline=cut,cancel=cancelled.is_set) as owner:
                cancelled.set();owner.check();owner.receipt()
                with self.assertRaises(store.Refused): owner.check_preparation()
                self.assertEqual(owner.deadline,cut)
                cancelled.clear()
                with patch.object(images.time,'monotonic',return_value=cut+1):
                    owner.check()
                    with self.assertRaises(store.Refused): owner.check_preparation()
        for cut,cancel in [(None,lambda:False),(float('inf'),lambda:False),(float('nan'),lambda:False),
                           (time.monotonic()-1,lambda:False),(time.monotonic()+100,lambda:False),
                           (time.monotonic()+5,None),(time.monotonic()+5,lambda:True)]:
            with archive() as (directory,_,_):
                with self.assertRaises(store.Refused):
                    images.MailboxBootSources(directory,deadline=cut,cancel=cancel)
                self.assertEqual(len(os.listdir(store.ROOT/directory.relative)),4)

    def test_original_receipt_and_boot_names_bytes_extent_permissions_and_flags_refuse(self):
        for name in [images.QUALIFICATION_NAME,'initramfs.gz']:
            for change in ['replacement','bytes','extent','mode','symlink','inherit']:
                with self.subTest(name=name,change=change),archive() as (directory,_,_):
                    with images.MailboxBootSources(directory,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
                        fd=owner._qualification.fd if name==images.QUALIFICATION_NAME else owner._sources[name].fd
                        if change in ('replacement','symlink'):
                            original=directory.read_file(name)
                            os.rename(name,'original',src_dir_fd=directory.fd,dst_dir_fd=directory.fd)
                            if change=='replacement': directory.create_file(name,original)
                            else: os.symlink('original',name,dir_fd=directory.fd)
                        elif change=='inherit':
                            os.set_inheritable(fd,True)
                        else:
                            writer=os.open(name,os.O_WRONLY,dir_fd=directory.fd)
                            try:
                                if change=='bytes': os.pwrite(writer,b'X',0)
                                elif change=='extent': os.ftruncate(writer,1)
                                else: os.fchmod(writer,0o644)
                            finally: os.close(writer)
                        with self.assertRaises(store.Refused): owner.check_preparation()

    def test_malformed_or_wrong_archive_and_partial_constructor_refusal_close_every_opened_fd(self):
        with archive() as (directory,bodies,receipt):
            path=store.ROOT/directory.relative/images.QUALIFICATION_NAME
            for field,value in [('program_variant',images.program.TASK_INPUT_DIAGNOSTIC),('work','other')]:
                changed=copy.deepcopy(receipt);changed[field]=value;path.write_text(json.dumps(changed))
                with self.assertRaises(store.Refused):
                    images.MailboxBootSources(directory,deadline=time.monotonic()+5,cancel=lambda:False)
            path.write_bytes(b'{"private-marker":0,"private-marker":1}')
            with self.assertRaises(store.Refused) as caught:
                images.MailboxBootSources(directory,deadline=time.monotonic()+5,cancel=lambda:False)
            self.assertNotIn('private-marker',str(caught.exception))
            changed=copy.deepcopy(receipt);changed['encoding']['gzip']['encoded_sha256_complete_chunks']='a'*64
            path.write_text(json.dumps(changed))
            with self.assertRaises(store.Refused):
                images.MailboxBootSources(directory,deadline=time.monotonic()+5,cancel=lambda:False)
            path.write_text(json.dumps(receipt))
            # Kernel opens first. A real pin failure in the next file must close
            # both its own failed descriptor and all earlier original custody.
            (store.ROOT/directory.relative/'initramfs.gz').write_bytes(b'X'*len(bodies['initramfs.gz']))
            opened=[];original_open=os.open
            def record_open(*args,**kwargs):
                fd=original_open(*args,**kwargs);opened.append(fd);return fd
            with patch.object(os,'open',side_effect=record_open),self.assertRaises(store.Refused):
                images.MailboxBootSources(directory,deadline=time.monotonic()+5,cancel=lambda:False)
            self.assertTrue(opened)
            for fd in set(opened):
                with self.assertRaises(OSError): os.fstat(fd)
            directory.check()


if __name__=='__main__': unittest.main()
