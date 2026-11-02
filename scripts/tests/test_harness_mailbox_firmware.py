"""Original private firmware files and controlled public-shell reconstruction."""
import copy
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from harness_mailbox_firmware import MailboxFirmware
import harness_mailbox_firmware_wire as wire
from harness_mailbox_input import MailboxInput
import harness_guest_program as program
import harness_private_store as store
import harness_monitored_worker as monitor
from harness_runtime_dependencies import PublicCommandCleanupPending
from test_harness_monitored_worker import FixtureMetric
from project_env import local_directory
from test_harness_mailbox_input import private_work,sample,encode


def raw():return encode(sample())+b' '*10


class MailboxFirmwareControls(unittest.TestCase):
    def test_full_parts_manifest_exact_actual_readonly_files_and_cleanup(self):
        data=raw();manifest,parts=wire.split_input(data)
        self.assertEqual((len(data),len(parts)),(413136,13))
        self.assertTrue(all(0<len(part)<=32768 for part in parts))
        self.assertEqual(b''.join(parts),data)
        self.assertEqual(manifest,('RBMAILBOX2 413136 '+hashlib.sha256(data).hexdigest()+' 13\n').encode())
        with private_work() as work,MailboxInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False) as original:
            owner=MailboxFirmware(original);held=owner.descriptor_data
            self.assertEqual(len(held),14)
            args=owner.arguments();self.assertEqual(len(args),28)
            for name,asset in owner._files:
                self.assertFalse(os.get_inheritable(asset.fd))
                self.assertEqual(os.pread(asset.fd,len(asset.expected)+1,0),asset.expected)
                with self.assertRaises(OSError):os.write(asset.fd,b'changed')
                self.assertEqual(work.read_file(asset.name,maximum=wire.PART_BYTES),asset.expected)
                self.assertIn('name='+name+',file='+str(store.ROOT/work.relative/asset.name),args)
                self.assertLessEqual(len(name.encode()),55)
            with self.assertRaises(TypeError):copy.copy(owner)
            with self.assertRaises(AttributeError):owner._input=None
            owner.close()
            with patch.object(os,'close',side_effect=AssertionError('second close')):owner.close()
            for fd in held:
                with self.assertRaises(OSError):os.fstat(fd)
            original.check();os.fstat(work.fd)
        for data in (b'',b'x'*413137,'text',bytearray(b'data')):
            with self.assertRaises(ValueError):wire.split_input(data)
        for index in (-1,13,True,'0'):
            with self.assertRaises(ValueError):wire.part_name(index)

    def test_changed_part_manifest_inheritance_and_original_cancel_refuse_new_use(self):
        for change in ('part','manifest','inherit','cancel','input-close'):
            with self.subTest(change=change),private_work() as work:
                cancel=threading.Event()
                with MailboxInput(work,raw(),deadline=time.monotonic()+5,cancel=cancel.is_set) as original,MailboxFirmware(original) as owner:
                    if change in ('part','manifest'):
                        name=wire.part_file(0) if change=='part' else wire.MANIFEST_FILE
                        value=work.read_file(name,maximum=wire.PART_BYTES)
                        os.rename(name,'original-carrier',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                        work.create_file(name,value,maximum=wire.PART_BYTES)
                    elif change=='inherit':os.set_inheritable(owner.descriptor_data[-1],True)
                    elif change=='cancel':cancel.set();owner.check()
                    else:original.close()
                    with self.assertRaises((store.Refused,OSError)):owner.arguments()

    def test_partial_constructor_failure_preserves_existing_file_and_closes_every_own_fd(self):
        with private_work() as work,MailboxInput(work,raw(),deadline=time.monotonic()+5,cancel=lambda:False) as original:
            work.create_file(wire.part_file(1),b'preserved original')
            opened=[];native=os.open
            def record(*args,**kwargs):
                fd=native(*args,**kwargs);opened.append(fd);return fd
            with patch.object(os,'open',side_effect=record):
                with self.assertRaises(FileExistsError):MailboxFirmware(original)
            for fd in set(opened):
                with self.assertRaises(OSError):os.fstat(fd)
            self.assertEqual(work.read_file(wire.part_file(1)),b'preserved original')
            original.check()

    def test_fixed_guest_reconstruction_and_missing_duplicate_corrupt_unknown_parts_refuse(self):
        data=raw();manifest,parts=wire.split_input(data)
        parent=local_directory(store.ROOT,'target/harness-gateway-probes/mailbox-firmware-shell')
        # Only the two fixed absolute guest roots are replaced with local relative
        # fixture roots. Kernel module/hash commands are controlled public seams.
        script=program.MAILBOX_FIRMWARE_INPUT.replace('/sys/firmware/qemu_fw_cfg/by_key','by_key').replace('/data/state','state')
        prefix='''set -eu
modprobe() { test "$*" = qemu_fw_cfg; }
observe() { printf 'CONTROL_OBSERVATION %s=%s\\n' "$1" "$2"; }
sha256sum() { python3 -B -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest()+"  "+sys.argv[1])' "$1"; }
'''
        for change in ('exact','missing','duplicate','corrupt','unknown'):
            with self.subTest(change=change),tempfile.TemporaryDirectory(dir=parent) as temporary:
                root=Path(temporary);(root/'state').mkdir();(root/'by_key').mkdir()
                definitions=[(wire.FIRMWARE_NAME,manifest)]+[(wire.part_name(i),part) for i,part in enumerate(parts)]
                if change=='missing':definitions.pop()
                elif change=='duplicate':definitions[-1]=definitions[-2]
                elif change=='unknown':definitions[-1]=(wire.FIRMWARE_NAME+'/extra',definitions[-1][1])
                for index,(name,body) in enumerate(definitions):
                    directory=root/'by_key'/str(index+32);directory.mkdir()
                    (directory/'name').write_text(name+'\n');(directory/'size').write_text(str(len(body))+'\n')
                    (directory/'raw').write_bytes(b'X'+body[1:] if change=='corrupt' and index==1 else body)
                (root/'controlled-guest.sh').write_text(prefix+script)
                relative=str(root.relative_to(store.ROOT))
                with store.Directory.root() as directory, directory.walk(relative,private=True) as work, \
                        patch.object(monitor,'supported_host',return_value=True), \
                        patch.object(monitor,'public_api',return_value=object()), \
                        patch.object(monitor,'OwnedMetrics',FixtureMetric):
                    try:
                        stdout,stderr,child=monitor.monitored_command(['/bin/sh','controlled-guest.sh'],work,
                            monitor.Limits(2,128*1024*1024,time.monotonic()+10,output_bytes=8192),
                            strength='monitored',accounting_scope='trusted-direct-process')
                    except monitor.CleanupPending as pending:
                        PublicCommandCleanupPending(pending.child,work,errors=pending.errors).finish_before_unwind()
                        raise
                self.assertTrue(child['direct_child_reaped'] and child['group_signals_confirmed'])
                result=subprocess.CompletedProcess([],child['child_exit'],stdout,stderr)
                if change=='exact':
                    self.assertEqual(result.returncode,0,result.stderr)
                    self.assertEqual((root/'state/mailbox-input.json').read_bytes(),data)
                    self.assertIn(b'firmware_mailbox_read=true',result.stdout)
                    self.assertIn(b'RB_MAILBOX_INPUT_PARTS 13',result.stdout)
                else:
                    self.assertNotEqual(result.returncode,0)
                    self.assertNotIn(b'firmware_mailbox_read=true',result.stdout)


if __name__=='__main__':unittest.main()
