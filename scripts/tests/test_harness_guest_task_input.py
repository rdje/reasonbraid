import copy
import json
import os
from pathlib import Path
import pickle
import sys
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_guest_task_input as task
import harness_private_store as store
import harness_runtime_profile as policy
from probe_harness_task_input import samples
from test_harness_monitored_worker import fixture
from task_context_fixture import context_task, encoded, identifier


class TaskInputControls(unittest.TestCase):
    def test_context_contribution_revision_and_blind_data_preserve_exact_private_bytes(self):
        for kind in ('contribute','revise','blind-contribute'):
            value = context_task('revise' if kind == 'revise' else 'contribute')
            if kind == 'blind-contribute':
                value['context']['events'][1]['body'] = {'blind':True}
            data = json.dumps(value,ensure_ascii=True,indent=1).encode()
            with self.subTest(kind=kind), fixture() as work, task.TaskInput(
                    work,data,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
                owner.check_preparation()
                self.assertEqual(owner.data,data)
                self.assertEqual(work.read_file(task.TASK_NAME),data)
                self.assertEqual(os.pread(owner._held.fd,len(data)+1,0),data)

    def test_context_closed_shapes_types_order_and_revision_lineage_refuse_before_file(self):
        original = context_task('revise')
        changes = [
            ((), 'version', True), ((), 'version', 3), ((), 'extra', 'selector'),
            ((), 'context', None), (('work',), 'kind', 'other'),
            (('work',), 'target_event_id', None),
            (('work',), 'target_event_id', identifier('evt',2)),
            (('work',), 'target_event_id', identifier('evt',99)),
            (('work',), 'agent_role', identifier('rol',2)),
            (('work',), 'extra', 'selector'),
            (('context',), 'tenant_id', identifier('thr',1)),
            (('context',), 'thread_id', 'thr_invalid'),
            (('context',), 'reader_id', True), (('context',), 'lease_epoch', True),
            (('context',), 'lease_epoch', 0), (('context',), 'lease_epoch', 2**63),
            (('context',), 'through_version', True), (('context',), 'through_version', 2),
            (('context',), 'extra', 'selector'), (('context',), 'events', []),
            (('context','events',0), 'event_type', 'thread.other'),
            (('context','events',1), 'event_id', identifier('evt',1)),
            (('context','events',1), 'aggregate_version', True),
            (('context','events',1), 'aggregate_version', 3),
            (('context','events',1), 'event_type', ''),
            (('context','events',1), 'event_type', 'x'*129),
            (('context','events',1), 'event_type', 'contains\0nul'),
            (('context','events',1), 'committed_at', '2026-02-30T00:00:00Z'),
            (('context','events',1), 'committed_at', 'tomorrow'),
            (('context','events',1), 'body', []),
            (('context','events',1), 'body', {'blind':True}),
            (('context','events',1), 'body', {'content':True}),
            (('context','events',2), 'body', {'blind':True}),
            (('context','events',2), 'body', {'content':'x','target_event_id':identifier('evt',99)}),
            (('context','events',2), 'extra', 'selector'),
        ]
        for path,name,value in changes:
            changed = copy.deepcopy(original)
            row = changed
            for part in path: row = row[part]
            row[name] = value
            with self.subTest(path=path,name=name), fixture() as work:
                with self.assertRaises(store.Refused):
                    task.TaskInput(work,encoded(changed),deadline=time.monotonic()+5,cancel=lambda:False)
                with self.assertRaises(FileNotFoundError): work.read_file(task.TASK_NAME)
        for remove in (('context',),('work','target_event_id'),('context','events',1,'committed_at')):
            changed = copy.deepcopy(original);row = changed
            for part in remove[:-1]: row = row[part]
            del row[remove[-1]]
            with self.assertRaises(store.Refused):task.validate_task(encoded(changed))
        changed = context_task();changed['work']['target_event_id'] = identifier('evt',3)
        with self.assertRaises(store.Refused):task.validate_task(encoded(changed))

    def test_context_complete_count_byte_utf8_and_nonfinite_bounds(self):
        value = context_task()
        event = value['context']['events'][-1]
        for count in (64,65):
            expanded = copy.deepcopy(value)
            for i in range(4,count+1):
                row = copy.deepcopy(event);row.update(event_id=identifier('evt',i),aggregate_version=i)
                expanded['context']['events'].append(row)
            expanded['context']['through_version'] = count
            if count == 64:task.validate_task(encoded(expanded))
            else:
                with self.assertRaises(store.Refused):task.validate_task(encoded(expanded))
        for size in (32768,32769):
            base = context_task();base['context']['events'][0]['body']['padding'] = ''
            base['context']['events'][0]['body']['padding'] = 'x'*(size-len(encoded(base)))
            data = encoded(base);self.assertEqual(len(data),size)
            if size == 32768:task.validate_task(data)
            else:
                with self.assertRaises(store.Refused):task.validate_task(data)
        for field,maximum in (('agent_role',1024),('subject',4096),('objective',16384)):
            bad = context_task();bad['work'][field] = 'é'*(maximum//2+1)
            with self.assertRaises(store.Refused):task.validate_task(encoded(bad))
        for data in (b'{"version":2,'+encoded(value)[1:],
                     encoded(value).replace(b'"lease_epoch":1',b'"lease_epoch":NaN'),
                     encoded(value).replace(b'"untrusted objective"',b'"\\ud800"'),
                     encoded(value).replace(b'"untrusted objective"',b'1e999')):
            with self.assertRaises(store.Refused):task.validate_task(data)
        for body in ({'text':'\ud800'},{'number':float('inf')}):
            bad = context_task();bad['context']['events'][0]['body'] = body
            with self.assertRaises(store.Refused):task.validate_task(json.dumps(bad).encode())
        bad = context_task();bad['context']['events'][0]['body'] = {'number':0}
        with self.assertRaises(store.Refused):
            task.validate_task(encoded(bad).replace(b'"number":0',b'"number":1e999'))
        for instant in ('-262143-01-01T00:00:00.123456789Z','+262142-12-31T23:59:60Z',
                        '2000-02-29T00:00:00Z'):
            good = context_task();good['context']['events'][0]['committed_at'] = instant
            task.validate_task(encoded(good))

    def test_context_file_replacement_and_original_cut_still_refuse(self):
        data = encoded(context_task('revise'))
        for cause in ('replacement','expired','cancelled'):
            with self.subTest(cause=cause), fixture() as work:
                cancel = threading.Event();cut = time.monotonic()+5
                with task.TaskInput(work,data,deadline=cut,cancel=cancel.is_set) as owner:
                    if cause == 'replacement':
                        os.rename(task.TASK_NAME,'original.json',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                        work.create_file(task.TASK_NAME,data)
                    elif cause == 'cancelled':cancel.set()
                    with mock.patch.object(policy.time,'monotonic',return_value=cut+1 if cause=='expired' else cut-1):
                        with self.assertRaises(store.Refused):owner.check_preparation()
                        if cause != 'replacement':owner.check()

    def test_exact_private_readonly_cursor_independent_input_and_close_once(self):
        data = samples()['opaque']
        with fixture() as work:
            owner = task.TaskInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False)
            fd = owner._held.fd
            with owner:
                self.assertEqual(owner.data,data)
                self.assertIs(owner.work,work)
                self.assertEqual(owner.checked_path(),store.ROOT/work.relative/task.TASK_NAME)
                self.assertFalse(os.get_inheritable(fd))
                os.lseek(fd,0,os.SEEK_END)
                owner.check_preparation()
                self.assertEqual(os.pread(fd,len(data)+1,0),data)
                with self.assertRaises(OSError):
                    os.write(fd,b'changed')
                self.assertNotIn('touch',repr(owner))
            with mock.patch.object(os,'close',side_effect=AssertionError('second native close')):
                owner.close()
            with self.assertRaises(OSError):
                os.fstat(fd)
            self.assertEqual(work.read_file(task.TASK_NAME),data)

    def test_closed_schema_duplicates_and_field_limits_refuse_before_creation(self):
        original = json.loads(samples()['simple'])
        bad_values = []
        for field,value in [('kind','guest_fixture'),('profile','other'),('version',True),
                            ('version',2),('work',{}),('extra','selector')]:
            bad = copy.deepcopy(original);bad[field] = value;bad_values.append(json.dumps(bad).encode())
        for field,value in [('kind','revise'),('agent_role',True),('subject',None),
                            ('agent_role','é'*513),('subject','x'*4097),('objective','x'*16385),
                            ('objective','\ud800'),('target_event_id','ignored')]:
            bad = copy.deepcopy(original);bad['work'][field] = value;bad_values.append(json.dumps(bad).encode())
        bad_values += [b'{"kind":"guest_task",'+samples()['simple'][1:],b'\xff',b'NaN',b'[]',b'{}']
        for data in bad_values:
            with self.subTest(data=data[:40]), fixture() as work:
                with self.assertRaises(store.Refused):
                    task.TaskInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False)
                with self.assertRaises(FileNotFoundError):
                    work.read_file(task.TASK_NAME)

    def test_final_byte_boundary_and_noncanonical_json_preserve_exact_bytes(self):
        boundary = samples()['boundary']
        self.assertEqual(len(boundary),32768)
        with fixture() as work, task.TaskInput(work,boundary,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
            self.assertEqual(owner.data,boundary)
            owner.check()
        # Valid whitespace/escapes are retained, never silently canonicalized.
        data = json.dumps(json.loads(samples()['opaque']),ensure_ascii=True,indent=1).encode()
        with fixture() as work, task.TaskInput(work,data,deadline=time.monotonic()+5,cancel=lambda:False) as owner:
            self.assertEqual(work.read_file(task.TASK_NAME),data)
            owner.check()
        for data in (boundary+b' ',b'',None,'text',bytearray(boundary)):
            with self.assertRaises(store.Refused):
                task.validate_task(data)

    def test_existing_file_is_never_adopted_overwritten_or_deleted(self):
        for data in (b'operator bytes',samples()['simple']):
            with fixture() as work:
                work.create_file(task.TASK_NAME,data)
                with self.assertRaises(FileExistsError):
                    task.TaskInput(work,samples()['simple'],deadline=time.monotonic()+5,cancel=lambda:False)
                self.assertEqual(work.read_file(task.TASK_NAME),data)

    def test_original_name_bytes_extent_and_mode_changes_refuse(self):
        for change in ('replacement','bytes','extent','mode','symlink'):
            with self.subTest(change=change), fixture() as work, task.TaskInput(
                    work,samples()['simple'],deadline=time.monotonic()+5,cancel=lambda:False) as owner:
                if change in ('replacement','symlink'):
                    os.rename(task.TASK_NAME,'original.json',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    if change == 'replacement':
                        work.create_file(task.TASK_NAME,owner.data)
                    else:
                        os.symlink('original.json',task.TASK_NAME,dir_fd=work.fd)
                else:
                    fd = os.open(task.TASK_NAME,os.O_WRONLY,dir_fd=work.fd)
                    try:
                        if change == 'bytes': os.pwrite(fd,b'X',0)
                        elif change == 'extent': os.ftruncate(fd,1)
                        else: os.fchmod(fd,0o644)
                    finally:
                        os.close(fd)
                with self.assertRaises(store.Refused):
                    owner.check_preparation()

    def test_expiry_cancel_and_closed_refuse_new_use_without_losing_cleanup_inspection(self):
        for cause in ('expired','cancelled'):
            with fixture() as work:
                cancel = threading.Event();cut = time.monotonic()+5
                with task.TaskInput(work,samples()['simple'],deadline=cut,cancel=cancel.is_set) as owner:
                    if cause == 'cancelled': cancel.set()
                    with mock.patch.object(policy.time,'monotonic',return_value=cut+1 if cause=='expired' else cut-1):
                        owner.check()
                        with self.assertRaises(store.Refused): owner.checked_path()
                with self.assertRaises(store.Refused): owner.check()

    def test_invalid_original_cut_or_pre_cancel_refuses_without_file(self):
        for cut,cancel in ((None,lambda:False),(float('inf'),lambda:False),
                           (time.monotonic()-1,lambda:False),(time.monotonic()+5,None),
                           (time.monotonic()+5,lambda:True)):
            with fixture() as work:
                with self.assertRaises(store.Refused):
                    task.TaskInput(work,samples()['simple'],deadline=cut,cancel=cancel)
                with self.assertRaises(FileNotFoundError): work.read_file(task.TASK_NAME)

    def test_owner_cannot_be_reinitialized_copied_serialized_or_mutated(self):
        with fixture() as work, task.TaskInput(work,samples()['simple'],deadline=time.monotonic()+5,cancel=lambda:False) as owner:
            for operation in (lambda:copy.copy(owner),lambda:copy.deepcopy(owner),lambda:pickle.dumps(owner),
                              lambda:owner.__init__(work,owner.data,deadline=time.monotonic()+5,cancel=lambda:False)):
                with self.assertRaises(TypeError): operation()
            with self.assertRaises(AttributeError): owner._data = b'replacement'
            with self.assertRaises(AttributeError): del owner._held
            owner.check()

    def test_enter_refusal_closes_its_unused_descriptor(self):
        with fixture() as work:
            cancel = threading.Event();cut = time.monotonic()+5
            owner = task.TaskInput(work,samples()['simple'],deadline=cut,cancel=cancel.is_set)
            self.assertEqual(owner.deadline,cut)
            fd = owner._held.fd
            cancel.set()
            with self.assertRaises(store.Refused):
                owner.__enter__()
            with self.assertRaises(OSError):
                os.fstat(fd)
            self.assertEqual(work.read_file(task.TASK_NAME),owner.data)


if __name__ == '__main__':
    unittest.main()
