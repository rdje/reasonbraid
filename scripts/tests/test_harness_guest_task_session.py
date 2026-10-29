"""Protected task image/file/argument custody; real files, simulated runtime."""
from contextlib import contextmanager
import hashlib
import io
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_guest_session as session
import harness_guest_vm as vm
from harness_guest_task_input import TaskInput
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from probe_harness_task_input import samples
from test_harness_guest_session import inputs

SMALL_TASK_PIN = (len(b'compressed'),hashlib.sha256(b'compressed').hexdigest())


@contextmanager
def prepared():
    with inputs() as (profile,artifacts,attempts),patch.object(vm,'TASK_INITRAMFS_PIN',SMALL_TASK_PIN):
        cut = time.monotonic()+3
        cancel = threading.Event()
        with session.GuestSession(profile,artifacts,deadline=cut,cancel=cancel.is_set,
                                  task_data=samples()['opaque']) as owner:
            yield owner,cancel,cut


def qemu():
    value = vm.Executable.__new__(vm.Executable)
    value.path = store.ROOT/'target/simulated-fixed-qemu';value.fd = -1
    return value


class TaskSessionControls(unittest.TestCase):
    def test_task_input_and_image_retained_without_process_or_inheritance(self):
        with prepared() as (owner,cancel,cut):
            task = owner._task_input;fd = task._held.fd
            self.assertTrue(owner._images.task_input_required)
            self.assertEqual(owner._images.pins['initramfs.gz'],SMALL_TASK_PIN)
            self.assertEqual(task.data,samples()['opaque'])
            self.assertEqual(task.deadline,cut)
            self.assertEqual(owner._work.read_file('task-input.json'),task.data)
            self.assertNotIn(fd,owner._images.pass_fds)
            self.assertFalse(task.is_set());cancel.set();self.assertTrue(task.is_set())
            task.check()
            with self.assertRaises(store.Refused):task.checked_path()
        self.assertTrue(task.is_set())
        with self.assertRaises(OSError):os.fstat(fd)

    def test_wrong_image_and_mixed_or_invalid_task_refuse_without_vm_disk(self):
        with inputs() as (profile,artifacts,attempts):
            for options in ({'task_data':b'{}'},
                            {'task_data':samples()['simple'],'require_serial_actions':True}):
                with self.assertRaises(store.Refused):
                    session.GuestSession(profile,artifacts,deadline=time.monotonic()+3,cancel=lambda:False,**options)
            self.assertEqual(os.listdir(attempts.fd),[])
            with self.assertRaisesRegex(store.Refused,'exact fixed task-input image'):
                session.GuestSession(profile,artifacts,deadline=time.monotonic()+3,cancel=lambda:False,
                                     task_data=samples()['simple'])
            for name in os.listdir(attempts.fd):
                with attempts.walk(name,private=True) as work:
                    with self.assertRaises(FileNotFoundError):work.read_file('vm-disk.raw')

    def test_arguments_bind_exact_task_owner_work_image_and_fixed_firmware_name(self):
        with prepared() as (owner,_,_),patch.object(vm.Executable,'check'):
            task = owner._task_input
            args = vm.arguments(qemu(),owner._images,owner._work,1234,task_input=task)
            self.assertEqual(len(args),54)
            self.assertEqual(args[-2:],['-fw_cfg','name=opt/reasonbraid/task-v1,file='+str(task.checked_path())])
            self.assertNotIn('$(touch',' '.join(args))
            with self.assertRaises(store.Refused):vm.arguments(qemu(),owner._images,owner._work,1234)
            with patch.object(TaskInput,'checked_path',return_value=store.ROOT/'target/repo,comma/task-input.json'):
                escaped = vm.arguments(qemu(),owner._images,owner._work,1234,task_input=task)
                self.assertIn('repo,,comma/task-input.json',escaped[-1])
            with owner._work.walk('other',create=True,private=True) as other,TaskInput(
                    other,task.data,deadline=task.deadline,cancel=lambda:False) as foreign:
                with self.assertRaises(store.Refused):vm.arguments(qemu(),owner._images,owner._work,1234,task_input=foreign)

    def test_original_cut_and_cancellation_association_required_before_query(self):
        with prepared() as (owner,_,cut),patch.object(vm.Executable,'check'),patch.object(vm.Executable,'query') as query:
            task = owner._task_input
            for deadline,cancel in ((None,task),(cut+1,task),(cut,None)):
                with self.assertRaisesRegex(store.Refused,'original task input cut'):
                    vm.run(qemu(),owner._images,owner._work,1234,task_input=task,deadline=deadline,cancel=cancel)
            query.assert_not_called()

    def test_input_replaced_during_runtime_query_refuses_before_vm(self):
        with prepared() as (owner,_,cut),patch.object(vm.Executable,'check'):
            task = owner._task_input
            def version(*_,**__):
                os.rename('task-input.json','held-original',src_dir_fd=owner._work.fd,dst_dir_fd=owner._work.fd)
                owner._work.create_file('task-input.json',task.data)
                return b'QEMU emulator version '+vm.QEMU_VERSION.encode()+b'\n'
            with patch.object(vm.Executable,'query',side_effect=version),patch.object(monitor,'_run') as run:
                with self.assertRaises(store.Refused):
                    vm.run(qemu(),owner._images,owner._work,1234,task_input=task,deadline=cut,cancel=task)
                run.assert_not_called()

    def test_pending_vm_cleanup_keeps_original_task_and_other_scopes_held(self):
        with inputs() as (profile,artifacts,_),patch.object(vm,'TASK_INITRAMFS_PIN',SMALL_TASK_PIN):
            owner = session.GuestSession(profile,artifacts,deadline=time.monotonic()+3,cancel=lambda:False,
                                         task_data=samples()['opaque'])
            task = owner._task_input;fd = task._held.fd
            fds = [fd,owner._work.fd,*owner._fifos.values(),*owner._images.pass_fds]
            class Child:
                returncode = None
                stdout,stderr = io.BytesIO(),io.BytesIO()
            child = Child();observed = []
            def consume(original):
                observed.append(original is child and not task._closed and not owner._qemu.closed
                                and all(os.fstat(handle).st_ino>0 for handle in fds))
                task.check();original.returncode = -15
            with patch.object(runtime,'kill_and_reap',side_effect=consume):
                with self.assertRaises(store.Refused):
                    with owner:raise monitor.CleanupPending(child,{'outcome':'cleanup_unknown'})
            self.assertEqual(observed,[True]);self.assertTrue(task._closed)
            for handle in fds:
                with self.assertRaises(OSError):os.fstat(handle)

    def test_session_passes_actual_task_and_original_signal_cut_to_fixed_vm(self):
        with prepared() as (owner,_,cut),patch.object(session.vm,'run',return_value=(b'',b'',{})) as run, \
                patch.object(session.GuestExecutionResult,'_observed',return_value='controlled result'):
            self.assertEqual(owner._execute_body(1234),'controlled result')
            self.assertIs(run.call_args.kwargs['task_input'],owner._task_input)
            self.assertIs(run.call_args.kwargs['cancel'],owner._task_input)
            self.assertEqual(run.call_args.kwargs['deadline'],cut)


if __name__ == '__main__':unittest.main()
