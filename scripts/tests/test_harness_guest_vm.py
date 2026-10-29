import hashlib
import copy
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_vm as vm
import probe_harness_guest_vm as diagnostic
import harness_guest_composite as composite
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import Executable
from project_env import local_directory
from test_harness_monitored_worker import fixture


def policy(**updates):
    values = dict(cpu_seconds=vm.CPU_SECONDS, footprint_bytes=vm.FOOTPRINT_BYTES,
                  deadline=time.monotonic()+3, output_bytes=vm.LOG_BYTES)
    values.update(updates)
    return monitor.Limits(**values)


class GuestVMControls(unittest.TestCase):
    def test_paused_judge_accepts_confirmed_graceful_cancellation_without_final_cpu_claim(self):
        pins={'kernel':list(composite.PINS['kernel']),'drivers.squashfs':list(composite.PINS['drivers']),
              'initramfs.gz':[123,'a'*64]}
        inputs={'immutable_input_readbacks':{name:{'bytes':pin[0],'sha256':pin[1],'full_held_fd_pin_verified':True} for name,pin in pins.items()},
                'disk_logical_bytes':composite.DISK_BYTES,'source_artifact_disk_modified':False,
                'child_input_read_bytes':None,'disk_child_written_bytes':None,'image_qualified':False,'launch_qualified':False}
        child={'outcome':'cancelled','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
               'strength':'monitored','accounting_scope':'trusted-direct-process','hard_caps':False,'launch_qualified':False,
               'peak_memory_bytes':None,'process_tree_cpu_seconds':None,'process_tree_memory_bytes':None,
               'cpu_observed_seconds':0.03,'footprint_max_observed_bytes':33000000,'sample_count':91,
               'cpu_guard_seconds':vm.CPU_SECONDS,'footprint_guard_bytes':vm.FOOTPRINT_BYTES,'output_retained_bytes':0,
               'final_cpu_observed':False}
        value={'inputs':inputs,'child':child,'start_paused':True,'input_reverified':True,'image_qualified':False,'launch_qualified':False,
               'scope':'fixed-trusted-diagnostic-vm','profile':composite.program.PROFILE_ID,'qemu_version':vm.QEMU_VERSION,'accelerator':'hvf',
               'guest_memory_bytes':2*1024*1024*1024,'guest_cpu_count':1,'inherited_file_descriptors':3,'inherited_directory_descriptors':0,
               'boot_input_transport':'private-bound-regular-files',
               'console_limit_bytes':vm.LOG_BYTES,'wall_guard_seconds':vm.WALL_SECONDS,'stdout_bytes':0,'stderr_bytes':0,
               'immutable_input_pins':pins,'artifact_qualification_sha256':'b'*64}
        value.update({key:False for key in ('guest_nic_configured','host_share_configured','monitor_configured','guest_agent_configured','semihosting_configured')})
        report={'scope':'native-paused-fixed-vm-descriptor-startup','host_profile':'darwin-27.0-arm64','vm':value,
                'provider_calls':0,'vm_children':1,'full_guest_qualified':False,'launch_qualified':False,'stderr_expected_termination_only':True}
        self.assertTrue(diagnostic.qualifies(report))
        for label in ('darwin-27.0-arm64', 'darwin-27.0.1-arm64'):
            changed=copy.deepcopy(report);changed['host_profile']=label
            self.assertTrue(diagnostic.qualifies(changed))
        for label in ('darwin-27.0.2-arm64', 'darwin-27.0.1-x86_64', 'linux-27.0.1-arm64', None, True, [], {}):
            changed=copy.deepcopy(report);changed['host_profile']=label
            self.assertFalse(diagnostic.qualifies(changed))
        for path,bad in ((('vm','child','child_exit'),1),(('vm','child','child_exit'),True),
                         (('vm','child','outcome'),'completed'),(('vm','child','direct_child_reaped'),False),
                         (('vm','child','group_signals_confirmed'),False),(('vm','inherited_file_descriptors'),4),
                         (('vm','start_paused'),False),(('full_guest_qualified',),True)):
            forged=copy.deepcopy(report);target=forged
            for key in path[:-1]:target=target[key]
            target[path[-1]]=bad
            self.assertFalse(diagnostic.qualifies(forged),path)
        forged=copy.deepcopy(report);forged['vm']['inputs']['immutable_input_readbacks']['kernel']['sha256']='a'*64
        self.assertFalse(diagnostic.qualifies(forged))

    def test_distinct_vm_policy_keeps_preparation_limits_and_hard_tree_refusals(self):
        args = [sys.executable, '-B', '-c', 'pass']
        with patch.object(monitor, 'supported_host', return_value=True):
            vm.admission(args, policy(), 'monitored', 'trusted-direct-process', None)
            with self.assertRaises(store.Refused): monitor.admit(args, policy(), 'monitored', 'trusted-direct-process', None)
            for strength, scope in (('hard', 'trusted-direct-process'), ('monitored', 'whole-process-tree')):
                with self.assertRaises(store.Refused): vm.admission(args, policy(), strength, scope, None)
            for value in (policy(cpu_seconds=True), policy(footprint_bytes=True), policy(output_bytes=vm.LOG_BYTES+1),
                          policy(deadline=float('nan')), policy(deadline=time.monotonic()+46), policy(interval=0.01)):
                with self.assertRaises(store.Refused): vm.admission(args, value, 'monitored', 'trusted-direct-process', None)
            cancelled = threading.Event(); cancelled.set()
            with self.assertRaises(store.Refused): vm.admission(args, policy(), 'monitored', 'trusted-direct-process', cancelled)

    def test_shared_engine_inherits_only_declared_file_descriptor(self):
        with fixture() as work:
            work.create_file('permitted', b'permitted inherited bytes')
            fd = os.open('permitted', os.O_RDONLY|os.O_CLOEXEC, dir_fd=work.fd)
            directory_fd = work.fd
            try:
                code = "import os; print(os.read("+str(fd)+",64).decode());\ntry: os.fstat("+str(directory_fd)+")\nexcept OSError: print('directory absent')"
                stdout, stderr, receipt = monitor._run([sys.executable, '-B', '-c', code], work, policy(),
                    strength='monitored', accounting_scope='trusted-direct-process', cancel=None,
                    _admission=vm.admission, _pass_fds=(fd,))
            finally: os.close(fd)
            self.assertEqual(stdout, b'permitted inherited bytes\ndirectory absent\n'); self.assertEqual(stderr, b'')
            self.assertEqual(receipt['outcome'], 'completed'); self.assertTrue(receipt['direct_child_reaped'])
            self.assertTrue(receipt['group_signals_confirmed']); self.assertTrue(receipt['final_cpu_observed'])
            self.assertFalse(receipt['hard_caps']); self.assertIsNone(receipt['process_tree_memory_bytes'])

    def test_invalid_inheritance_refuses_before_child_and_output_guard_retains_prefix(self):
        with fixture() as work:
            for descriptors in ([4], (True,), (0,), (4,4), (4,5,6,7,8,9)):
                with patch.object(monitor.subprocess, 'Popen', side_effect=AssertionError('spawned')):
                    with self.assertRaises(store.Refused): monitor._run([sys.executable, '-B', '-c', 'pass'], work, policy(),
                        strength='monitored', accounting_scope='trusted-direct-process', cancel=None,
                        _admission=vm.admission, _pass_fds=descriptors)
            stdout, stderr, row = monitor._run([sys.executable, '-B', '-c', 'import os; os.write(1,b"x"*65537)'], work, policy(),
                strength='monitored', accounting_scope='trusted-direct-process', cancel=None, _admission=vm.admission)
            self.assertEqual(row['outcome'], 'output_limit'); self.assertFalse(row['output_complete'])
            self.assertLessEqual(len(stdout)+len(stderr), vm.LOG_BYTES)
            self.assertEqual(row['output_retained_bytes'], len(stdout)+len(stderr))
            self.assertTrue(row['direct_child_reaped']); self.assertTrue(row['group_signals_confirmed'])

    def test_vm_cancel_consumes_child_and_keeps_sampled_unknown_dimensions(self):
        with fixture() as work:
            cancelled = threading.Event(); timer = threading.Timer(0.1, cancelled.set); timer.start()
            try:
                stdout, stderr, row = monitor._run([sys.executable, '-B', '-c', 'import time; print("started",flush=True); time.sleep(10)'], work, policy(),
                    strength='monitored', accounting_scope='trusted-direct-process', cancel=cancelled, _admission=vm.admission)
            finally: timer.cancel(); timer.join()
            self.assertEqual(row['outcome'], 'cancelled'); self.assertIn(b'started',stdout)
            self.assertTrue(row['direct_child_reaped']); self.assertTrue(row['group_signals_confirmed'])
            self.assertFalse(row['launch_qualified']); self.assertIsNone(row['peak_memory_bytes'])

    def test_private_fifo_shape_mode_and_missing_channel_refuse(self):
        with fixture() as work:
            with self.assertRaises(FileNotFoundError): vm.check_channel(work)
            for name in ('inference.in','inference.out'): os.mkfifo(name, 0o600, dir_fd=work.fd)
            vm.check_channel(work)
            os.chmod('inference.in', 0o644, dir_fd=work.fd)
            with self.assertRaises(store.Refused): vm.check_channel(work)
            os.chmod('inference.in', 0o600, dir_fd=work.fd)
            os.unlink('inference.out', dir_fd=work.fd); work.create_file('inference.out',b'ordinary')
            with self.assertRaises(store.Refused): vm.check_channel(work)

    def test_held_pread_proof_ignores_child_cursor_but_refuses_changed_bytes(self):
        with fixture() as work:
            data=b'bounded immutable input';work.create_file('input',data)
            fd=os.open('input',os.O_RDONLY|os.O_CLOEXEC,dir_fd=work.fd)
            try:
                os.lseek(fd,len(data),os.SEEK_SET)
                proof=vm.verify_fd(work,fd,(len(data),hashlib.sha256(data).hexdigest()),deadline=time.monotonic()+3,cancel=lambda:False)
                self.assertTrue(proof['full_held_fd_pin_verified']);self.assertEqual(os.lseek(fd,0,os.SEEK_CUR),len(data))
                with self.assertRaises(store.Refused):vm.verify_fd(work,fd,(len(data),'a'*64),deadline=time.monotonic()+3,cancel=lambda:False)
                with self.assertRaises(store.Refused):vm.verify_fd(work,fd,(True,'a'*64),deadline=time.monotonic()+3,cancel=lambda:False)
                with self.assertRaises(store.Refused):vm.verify_fd(work,fd,(len(data),proof['sha256']),deadline=time.monotonic()+3,cancel=lambda:True)
            finally:os.close(fd)

    def test_images_bind_current_receipt_readonly_sources_and_fresh_separate_disk(self):
        parent=local_directory(store.ROOT,'target/harness-gateway-probes/test-tmp')
        with tempfile.TemporaryDirectory(dir=parent) as temporary, store.Directory.root(Path(temporary)) as root, \
             root.walk('artifacts',create=True,private=True) as artifacts, root.walk('work',create=True,private=True) as work:
            bodies={'kernel':b'kernel','drivers.squashfs':b'driver','initramfs.gz':b'compressed'}
            pins={name:(len(body),hashlib.sha256(body).hexdigest()) for name,body in bodies.items()}
            for name,body in bodies.items():artifacts.create_file(name,body)
            artifacts.create_file('disk.raw',b'original fixture disk')
            artifacts.create_file('current-qualification.json',json.dumps({'work':artifacts.relative,'encoding':{'gzip':{
                'encoded_bytes_known_written':pins['initramfs.gz'][0],'encoded_sha256_complete_chunks':pins['initramfs.gz'][1]}}}).encode())
            zero_sha=hashlib.sha256(b'\0'*4096).hexdigest()
            with patch.object(vm.artifacts,'qualifies',return_value=True),patch.object(composite,'DISK_BYTES',4096), \
                 patch.object(vm,'DISK_SHA256',zero_sha),patch.object(composite,'PINS',dict(kernel=pins['kernel'],drivers=pins['drivers.squashfs'])):
                with vm.Images(artifacts,work,deadline=time.monotonic()+3,cancel=lambda:False) as images:
                    inherited=images.pass_fds;self.assertEqual(len(inherited),3);self.assertNotIn(artifacts.fd,inherited)
                    for source in images.held.values():
                        with self.assertRaises(OSError):os.write(source.fd,b'x')
                    os.pwrite(images.disk_fd,b'guest',0)
                    with self.assertRaises(store.Refused):images.check()
                    proof=images.reverify(deadline=time.monotonic()+3,cancel=lambda:False)
                    self.assertEqual(proof['disk_logical_bytes'],4096);self.assertIsNone(proof['disk_child_written_bytes'])
                    self.assertFalse(proof['source_artifact_disk_modified'])
                    # Equal bytes in a replacement name are insufficient: QEMU
                    # must open the same inode that the host held and qualified.
                    os.rename('kernel','held-original',src_dir_fd=artifacts.fd,dst_dir_fd=artifacts.fd)
                    artifacts.create_file('kernel',b'kernel')
                    with self.assertRaises(store.Refused):images.check(consumed=True)
                for fd in inherited:
                    with self.assertRaises(OSError):os.fstat(fd)
            self.assertEqual(artifacts.read_file('disk.raw'),b'original fixture disk')

    def test_fixed_arguments_bind_private_boot_names_and_driver_disk_fdsets(self):
        with fixture() as work:
            for name in ('inference.in','inference.out'):os.mkfifo(name,0o600,dir_fd=work.fd)
            qemu=Executable.__new__(Executable);qemu.path=Path('/public/installed/qemu');qemu.fd=-1
            images=vm.Images.__new__(vm.Images);images.work=work;images.held={};images.task_input_required=False
            images.artifact_work=work
            class Held:
                def __init__(self,fd):self.fd=fd
            images.held={name:Held(fd) for name,fd in zip(('kernel','initramfs.gz','drivers.squashfs'),(90,91,92))};images.disk_fd=93;images.disk_read_fd=94
            with patch.object(Executable,'check'),patch.object(vm.Images,'check'):
                for port in (True,0,65536,'80'):
                    with self.assertRaises(store.Refused):vm.arguments(qemu,images,work,port)
                args=vm.arguments(qemu,images,work,1234,start_paused=True)
                self.assertEqual(args[-1],'-S');self.assertIn(str(store.ROOT/work.relative/'kernel'),args)
                self.assertIn(str(store.ROOT/work.relative/'initramfs.gz'),args)
                self.assertNotIn('/dev/fd/90',args);self.assertNotIn('/dev/fd/91',args)
                self.assertIn('fd=93,set=1',args);self.assertIn('fd=92,set=2',args)
                self.assertIn('fd=94,set=1',args)
                self.assertIn('if=none,id=drivers,format=raw,readonly=on,file=/dev/fdset/2',args)
                self.assertNotIn('-virtfs',args);self.assertEqual(args[args.index('-nic')+1],'none')
                self.assertEqual(args[args.index('-m')+1],'2048');self.assertEqual(args[args.index('-smp')+1],'1')
                with self.assertRaises(store.Refused):vm.arguments(qemu,images,work,1234,start_paused='yes')
