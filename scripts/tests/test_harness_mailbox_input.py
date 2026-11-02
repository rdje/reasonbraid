import copy
from contextlib import contextmanager
import json
import os
from pathlib import Path
import pickle
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_mailbox_input as mailbox
import harness_private_store as store
import harness_runtime_profile as policy
from project_env import local_directory


@contextmanager
def private_work():
    parent = local_directory(store.ROOT,'target/harness-gateway-probes/mailbox-input')
    with tempfile.TemporaryDirectory(dir=parent) as temporary:
        with store.Directory.root(Path(temporary)) as root, root.walk('work',create=True,private=True) as work:
            yield work


def sample():
    counts = {name:2**64-1 for name in mailbox.RESOURCES}
    start,end = '+262142-12-31T23:59:59.999999996Z','+262142-12-31T23:59:59.999999999Z'
    return {'kind':'guest_mailbox','profile':'darwin_arm64_serial_mailbox','version':1,'command':{
        'command_id':'mbc_ffffffff-ffff-7fff-8fff-ffffffffffff',
        'input':{'tenant_id':'ten_ffffffff-ffff-7fff-8fff-ffffffffffff','message_id':'\1'*1024,
            'sender_role':'rol_ffffffff-ffff-7fff-8fff-fffffffffffe','recipient_role':'rol_ffffffff-ffff-7fff-8fff-ffffffffffff',
            'kind':'reply','body':'\1'*65536,'reply_to':'\3'*1024,'created_at':start,'expires_at':end},
        'root':{'root_message_id':'\2'*1024,'input_depth':2**32-2,'limits':{
            'per_attempt':counts.copy(),'per_root':counts.copy(),'max_reply_depth':2**32-1,
            'max_concurrent':2**32-1,'issued_at':start,'expires_at':end}},
        'reservation':{'reservation_id':'mrv_ffffffff-ffff-7fff-8fff-ffffffffffff','held':counts.copy(),
            'issued_at':'+262142-12-31T23:59:59.999999997Z','expires_at':'+262142-12-31T23:59:59.999999998Z'},
        'policy_version':2**64-1,'authorization_id':'authz_ffffffff-ffff-7fff-8fff-ffffffffffff','lease_epoch':2**63-1}}


def encode(value):
    return json.dumps(value,separators=(',',':'),ensure_ascii=True,allow_nan=False).encode('ascii')


def check_original_input(data):
    """Actual reader/private-file proof, also called by the Rust producer control."""
    mailbox.validate_mailbox(data)
    with private_work() as work:
        with mailbox.MailboxInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
            fd = owner._held.fd
            if owner.data != data or work.read_file(mailbox.MAILBOX_NAME,maximum=mailbox.MAX_MAILBOX_BYTES) != data:
                raise AssertionError('exact original mailbox bytes lost')
            if os.get_inheritable(fd): raise AssertionError('inherited mailbox descriptor')
            os.lseek(fd,0,os.SEEK_END)
            owner.check_preparation()
            if os.pread(fd,len(data)+1,0) != data: raise AssertionError('cursor dependent mailbox bytes')
            try:
                os.write(fd,b'changed')
            except OSError:
                pass
            else:
                raise AssertionError('mailbox descriptor is writable')
        try:
            os.fstat(fd)
        except OSError:
            pass
        else:
            raise AssertionError('mailbox descriptor remains open')
        if work.read_file(mailbox.MAILBOX_NAME,maximum=mailbox.MAX_MAILBOX_BYTES) != data:
            raise AssertionError('close changed or deleted original mailbox bytes')


class MailboxInputControls(unittest.TestCase):
    def test_full_bound_exact_private_input_and_alternate_json_bytes(self):
        data = encode(sample())
        self.assertEqual(len(data),mailbox.MAX_MAILBOX_BYTES-10)
        check_original_input(data)
        check_original_input(data+b' '*10)
        small = sample();small['command']['input']['body']='雪\r\nkeep $(untrusted) literal'
        check_original_input(encode(small))
        # Raw spelling/whitespace is held unchanged, never re-serialized.
        check_original_input(b' '+encode(small)+b' ')
        for data in (data+b' '*11,b'',b'\xff',b'NaN',b'[]',None,'text',bytearray(data)):
            with self.assertRaises(store.Refused): mailbox.validate_mailbox(data)

    def test_closed_shape_scalar_bounds_and_cross_part_relationships_before_creation(self):
        original = sample();original['command']['input']['body']='private-participant-marker'
        bad = []
        for path,value in [
            (('version',),True),(('version',),2),(('profile',),'darwin_arm64_serial_task'),
            (('runtime_profile',),'private-selector'),(('command','lease_epoch'),0),
            (('command','policy_version'),2**64),(('command','input','body'),'a\0b'),
            (('command','input','body'),'x'*65537),(('command','input','body'),'\ud800'),
            (('command','input','reply_to'),None),(('command','input','message_id'),'x'*1025),
            (('command','root','input_depth'),2**32-1),(('command','root','input_depth'),True),
            (('command','root','root_message_id'),'\1'*1024),
            (('command','root','limits','max_concurrent'),0),
            (('command','root','limits','per_root','calls'),0),
            (('command','reservation','held','calls'),0),
            (('command','reservation','issued_at'),'+262142-12-31T23:59:59.999999999Z'),
            (('command','input','created_at'),'2026-02-30T00:00:00Z'),
            (('command','input','created_at'),'2026-01-01T24:00:00Z'),
            (('command','input','tenant_id'),'rol_ffffffff-ffff-7fff-8fff-ffffffffffff'),
        ]:
            changed = copy.deepcopy(original);target=changed
            for key in path[:-1]: target=target[key]
            target[path[-1]]=value;bad.append(encode(changed))
        changed=copy.deepcopy(original);del changed['command']['reservation']['held']['output_tokens'];bad.append(encode(changed))
        raw=encode(original);bad.extend([b'{"version":1,'+raw[1:],raw.replace(b'"held":{',b'"held":{"calls":1,',1)])
        for data in bad:
            with self.subTest(prefix=data[:40]), private_work() as work:
                with self.assertRaises(store.Refused) as caught:
                    mailbox.MailboxInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False)
                self.assertNotIn('private-participant-marker',str(caught.exception))
                self.assertNotIn('private-selector',str(caught.exception))
                with self.assertRaises(FileNotFoundError): work.read_file(mailbox.MAILBOX_NAME)

    def test_actual_held_name_bytes_extent_mode_and_existing_file_refusals(self):
        data=encode(sample())
        for change in ('replacement','bytes','extent','mode','symlink'):
            with self.subTest(change=change),private_work() as work,mailbox.MailboxInput(
                    work,data,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
                if change in ('replacement','symlink'):
                    os.rename(mailbox.MAILBOX_NAME,'original.json',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    if change=='replacement': work.create_file(mailbox.MAILBOX_NAME,data,maximum=mailbox.MAX_MAILBOX_BYTES)
                    else: os.symlink('original.json',mailbox.MAILBOX_NAME,dir_fd=work.fd)
                else:
                    fd=os.open(mailbox.MAILBOX_NAME,os.O_WRONLY,dir_fd=work.fd)
                    try:
                        if change=='bytes': os.pwrite(fd,b'X',0)
                        elif change=='extent': os.ftruncate(fd,1)
                        else: os.fchmod(fd,0o644)
                    finally: os.close(fd)
                with self.assertRaises(store.Refused): owner.check_preparation()
        with private_work() as work:
            work.create_file(mailbox.MAILBOX_NAME,data,maximum=mailbox.MAX_MAILBOX_BYTES)
            with self.assertRaises(FileExistsError):
                mailbox.MailboxInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False)
            self.assertEqual(work.read_file(mailbox.MAILBOX_NAME,maximum=mailbox.MAX_MAILBOX_BYTES),data)

    def test_cut_cancel_readonly_ownership_and_single_close(self):
        data=encode(sample())
        with private_work() as work:
            cancel=threading.Event();cut=time.monotonic()+5
            owner=mailbox.MailboxInput(work,data,deadline=cut,cancel=cancel.is_set);fd=owner._held.fd
            self.assertIs(owner.work,work);self.assertEqual(owner.deadline,cut)
            self.assertEqual(owner.checked_path(),store.ROOT/work.relative/mailbox.MAILBOX_NAME)
            for operation in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),lambda:pickle.dumps(owner),
                              lambda:owner.__init__(work,data,deadline=cut,cancel=cancel.is_set)):
                with self.assertRaises(TypeError): operation()
            with self.assertRaises(AttributeError): owner._data=b'changed'
            with self.assertRaises(AttributeError): del owner._held
            cancel.set();self.assertTrue(owner.is_set());owner.check()
            with self.assertRaises(store.Refused): owner.checked_path()
            owner.close()
            with mock.patch.object(os,'close',side_effect=AssertionError('second native close')): owner.close()
            with self.assertRaises(OSError): os.fstat(fd)
        for cut,cancel in ((None,lambda:False),(float('inf'),lambda:False),(time.monotonic()-1,lambda:False),
                           (time.monotonic()+5,None),(time.monotonic()+5,lambda:True)):
            with private_work() as work:
                with self.assertRaises(store.Refused): mailbox.MailboxInput(work,data,deadline=cut,cancel=cancel)
                with self.assertRaises(FileNotFoundError): work.read_file(mailbox.MAILBOX_NAME)
        with private_work() as work,mailbox.MailboxInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
            with mock.patch.object(policy.time,'monotonic',return_value=owner.deadline+1):
                owner.check()
                with self.assertRaises(store.Refused): owner.check_preparation()


if __name__=='__main__': unittest.main()
