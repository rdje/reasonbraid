"""Actual mailbox prep files/FDs with small disk/pins and simulated runtime."""
import copy
from contextlib import contextmanager
import hashlib
import os
from pathlib import Path
import pickle
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_vm as mailbox
import harness_mailbox_firmware_wire as wire
import harness_private_store as store
from harness_runtime_profile import metadata_stamp
from test_harness_mailbox_images import archive
from test_harness_mailbox_input import sample, encode


@contextmanager
def inputs():
    with archive() as (artifacts,_,_):
        with store.Directory.root() as root,root.walk(
                artifacts.relative.rsplit('/',1)[0],private=True) as parent:
            with parent.walk('work',create=True,private=True) as work:
                parent.create_file('fixed-qemu',b'simulated installed runtime')
                path=store.ROOT/parent.relative/'fixed-qemu'
                class Runtime:
                    def __init__(self,name):
                        if name!='qemu-system-aarch64': raise AssertionError('wrong fixed runtime')
                        self.path=path
                        self.fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_CLOEXEC)
                        self.stamp=metadata_stamp(os.fstat(self.fd))
                    def check(self):
                        if metadata_stamp(os.fstat(self.fd))!=self.stamp or metadata_stamp(os.stat(path))!=self.stamp:
                            raise store.Refused('controlled runtime changed')
                    def close(self):
                        fd,self.fd=self.fd,-1
                        if fd>=0: os.close(fd)
                    def __enter__(self):return self
                    def __exit__(self,*_):self.close()
                cancelled=threading.Event();cut=time.monotonic()+5
                with patch.object(mailbox,'Executable',Runtime), \
                        patch.object(mailbox.vm.composite,'DISK_BYTES',8192), \
                        patch.object(mailbox.vm,'DISK_SHA256',hashlib.sha256(b'\0'*8192).hexdigest()), \
                        mailbox.MailboxBootSources(artifacts,deadline=cut,cancel=cancelled.is_set) as boot:
                    data=encode(sample())+b' '*10
                    yield boot,work,data,cancelled,parent


def descriptors(owner):
    return [owner.input._held.fd,owner._disk_fd,owner._disk_read_fd,owner._qemu.fd,
            *(fd for _,fd,_ in owner._fifos),*owner._firmware.descriptor_data]


class MailboxVmPreparationControls(unittest.TestCase):
    def test_exact_full_input_private_disk_fifos_fixed_argv_and_single_cleanup(self):
        with inputs() as (boot,work,data,_,_):
            owner=mailbox.MailboxVmPreparation(boot,work,data);held=descriptors(owner)
            self.assertIs(owner.boot_sources,boot);self.assertIs(owner.work,work)
            self.assertEqual(len(data),413136)
            self.assertEqual(owner.input.data,data)
            self.assertEqual(owner.deadline,boot.deadline)
            self.assertEqual(work.read_file('mailbox-input.json',maximum=413136),data)
            self.assertEqual(os.pread(owner._disk_read_fd,8193,0),b'\0'*8192)
            self.assertEqual(owner.pass_fds,(boot._sources['drivers.squashfs'].fd,owner._disk_fd,owner._disk_read_fd))
            args=owner.arguments(1234)
            self.assertEqual(len(args),52+2*(1+wire.MAX_PARTS))
            self.assertEqual(len(held),6+1+wire.MAX_PARTS)
            self.assertEqual(args[52:],owner._firmware.arguments())
            self.assertIn('name='+wire.FIRMWARE_NAME+',file='+str(store.ROOT/work.relative/wire.MANIFEST_FILE),args)
            self.assertNotIn('task-v1',' '.join(args));self.assertNotIn('$(touch',' '.join(args))
            self.assertEqual(owner.arguments(1234,start_paused=True)[-1],'-S')
            for port in (0,65536,True,'1234'):
                with self.assertRaises(store.Refused):owner.arguments(port)
            with self.assertRaises(store.Refused):owner.arguments(1234,start_paused='yes')
            for operation in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),lambda:pickle.dumps(owner),
                              lambda:owner.__init__(boot,work,data)):
                with self.assertRaises(TypeError):operation()
            with self.assertRaises(AttributeError):owner._boot=None
            owner.close()
            with patch.object(os,'close',side_effect=AssertionError('second native close')):owner.close()
            for fd in held:
                with self.assertRaises(OSError):os.fstat(fd)
            boot.check_preparation();work.check()
            self.assertEqual(set(os.listdir(work.fd)),{'mailbox-input.json','inference.in','inference.out','vm-disk.raw',
                wire.MANIFEST_FILE,*(wire.part_file(i) for i in range(wire.MAX_PARTS))})

    def test_invalid_input_borrowed_work_collisions_and_original_cancel_refuse_without_disk(self):
        for case in ('data','work','cancel','input-collision','fifo-collision','manifest-collision','part-collision'):
            with self.subTest(case=case),inputs() as (boot,work,data,cancelled,_):
                chosen=work
                if case=='data':data=b'{}'
                elif case=='work':chosen=boot.artifact_directory
                elif case=='cancel':cancelled.set()
                elif case=='input-collision':work.create_file('mailbox-input.json',data,maximum=413136)
                elif case=='fifo-collision':os.mkfifo('inference.in',0o600,dir_fd=work.fd)
                elif case=='manifest-collision':work.create_file(wire.MANIFEST_FILE,b'original manifest')
                else:work.create_file(wire.part_file(0),b'original part')
                expected=(store.Refused,FileExistsError)
                with self.assertRaises(expected):mailbox.MailboxVmPreparation(boot,chosen,data)
                self.assertNotIn('vm-disk.raw',os.listdir(work.fd))
                if case=='input-collision':self.assertEqual(work.read_file('mailbox-input.json',maximum=413136),data)

    def test_prepared_names_flags_first_cut_and_cancellation_never_supply_new_use(self):
        for case in ('input','disk','disk-size','fifo','inherit','work','cancel','boot-close','cut'):
            with self.subTest(case=case),inputs() as (boot,work,data,cancelled,parent):
                with mailbox.MailboxVmPreparation(boot,work,data) as owner:
                    if case=='input':
                        os.rename('mailbox-input.json','original-input',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                        work.create_file('mailbox-input.json',data,maximum=413136)
                    elif case=='disk':os.pwrite(owner._disk_fd,b'X',0)
                    elif case=='disk-size':os.ftruncate(owner._disk_fd,1)
                    elif case=='fifo':
                        os.rename('inference.in','original-fifo',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                        os.mkfifo('inference.in',0o600,dir_fd=work.fd)
                    elif case=='inherit':os.set_inheritable(owner._disk_read_fd,True)
                    elif case=='work':os.rename('work','original-work',src_dir_fd=parent.fd,dst_dir_fd=parent.fd)
                    elif case=='cancel':
                        cancelled.set();owner.check();self.assertTrue(owner.input.is_set())
                    elif case=='boot-close':
                        boot.close();self.assertTrue(owner.input.is_set())
                    if case=='cut':
                        with patch.object(mailbox.vm.time,'monotonic',return_value=boot.deadline+1):
                            owner.check()
                            with self.assertRaises(store.Refused):owner.arguments(1234)
                    else:
                        with self.assertRaises(store.Refused):owner.arguments(1234)
                    self.assertEqual(owner.deadline,boot.deadline)

    def test_partial_preparation_failure_preserves_original_error_and_closes_own_fds(self):
        with inputs() as (boot,work,data,_,_):
            opened=[];original_open=os.open;failure=OSError('controlled original runtime open failure')
            def record_open(*args,**kwargs):
                fd=original_open(*args,**kwargs);opened.append(fd);return fd
            with patch.object(os,'open',side_effect=record_open), \
                    patch.object(mailbox,'Executable',side_effect=failure):
                with self.assertRaises(OSError) as caught:mailbox.MailboxVmPreparation(boot,work,data)
            self.assertIs(caught.exception,failure)
            for fd in set(opened):
                with self.assertRaises(OSError):os.fstat(fd)
            boot.check_preparation();work.check()


if __name__=='__main__':unittest.main()
