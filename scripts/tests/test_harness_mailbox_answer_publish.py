"""Actual original answer sends after diagnostic first Call; no Node/VM proof."""
import copy
import gc
import json
import os
from pathlib import Path
import pickle
import select
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_mailbox_answer_publish as module
from harness_data_control import FixedDataControl
from harness_mailbox_answer_wire import answer_frames,classify_output,decode_answer_frames
from harness_mailbox_startup import MailboxStartupCleanupPending
import harness_private_store as store
from test_harness_mailbox_first_call import run_flow
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads


def run_answer(case):
    text='x'*65536 if case in ('maximum','request-change','call-change') else '' if case=='empty' else 'a\0b' if case=='nul' else 'original answer'
    before={}
    def prepare(startup,source,_node_write,_node_read):
        before.update(live())
        if case!='missing-watch':startup.start_parent_watch()
    def inspect(startup,source,_node_write,node_read):
        expected=classify_output(text.encode())
        call=source.retained_first_call().call
        encoded=b''.join(answer_frames(call.data.scope_id,call.data.sequence,expected))
        current=live();held={fd:pin for fd,pin in before.items() if current.get(fd)==pin}
        first=OSError('controlled original answer partial write failure')
        write_fd=startup._control.write_fileno()
        native_send=FixedDataControl.send;native_check=module._check
        request_type=type(call._request);native_request_check=request_type.check
        received=bytearray();sent=[];checks=[];errors=[];results=[];reader_errors=[]
        done=threading.Event();entered=threading.Event();release=threading.Event()
        worker=reader=None;token_fault=KeyboardInterrupt('controlled answer token release interruption')
        token_caught=[];flag_changed=[]
        def read():
            try:
                while True:
                    if not select.select([node_read],[],[],.01)[0]:
                        if done.is_set():return
                        continue
                    chunk=os.read(node_read.fileno(),3 if case=='short' else 65536)
                    assert chunk;received.extend(chunk)
            except BaseException as error:reader_errors.append(error)
        def send(channel,data):
            assert channel is startup._control
            owner=source.retained_answer_publication()
            assert owner._record is startup._publishing and owner._record.active is threading.current_thread()
            sent.append(True)
            if case in ('duplicate','close-active') and len(sent)==1:
                entered.set();assert release.wait(3)
            if case=='zero':return 0
            if case=='partial-error' and len(sent)==2:raise first
            if case=='short' and len(sent)<=2:
                raise BlockingIOError() if len(sent)==1 else InterruptedError()
            count=native_send(channel,data[:7] if case in ('short','partial-error') else data)
            if case=='cancel-full':source._state.stop.set()
            return count
        def request_check(request, profile):
            owner=source.retained_answer_publication()
            if (case=='maximum' and request is call._request and owner is not None
                    and 0 < owner.bytes_sent < len(encoded)):
                raise AssertionError('whole immutable request reparsed between answer writes')
            return native_request_check(request, profile)
        def check(owner, *, full=True):
            checks.append(True)
            if case=='physical' and len(checks)==3:
                os.set_inheritable(write_fd,True);flag_changed.append(True)
            if case=='request-change' and len(checks)==5:
                fd=os.open('request.json',os.O_WRONLY,dir_fd=call._staged._work.fd)
                try:os.write(fd,b' ')
                finally:os.close(fd)
            if case=='call-change' and len(checks)==5:
                object.__setattr__(call.data,'scope_id','changed-answer-scope')
            answer=native_check(owner, full=full)
            if case=='guard-cut' and len(checks)==3:
                time.sleep(max(0,startup.deadline-time.monotonic())+.01)
            return answer
        target=next(n for n,line in enumerate(Path(module.__file__).read_text().splitlines(),1)
                    if line=='        with root._lock:')
        def trace(frame,event,_arg):
            if (case=='token-interrupt' and frame.f_code is module._release.__code__
                    and event=='line' and frame.f_lineno==target and not token_caught):
                token_caught.append(token_fault);raise token_fault
            return trace
        def publish():
            previous=sys.gettrace()
            try:
                if case=='token-interrupt':sys.settrace(trace)
                results.append(source.publish_answer())
            except BaseException as error:errors.append(error)
            finally:sys.settrace(previous)
        def held_files():
            assert not source._state.finished and not source._state.vm._closed
            for fd,pin in held.items():
                row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2]
        try:
            assert source.retained_answer_publication() is None
            for invalid in (module.MailboxAnswerPublication,lambda:source.publish_answer(b'caller body')):
                with unittest.TestCase().assertRaises(TypeError):invalid()
            reader=_ThreadCustody(target=read,args=());reader.start()
            with patch.object(FixedDataControl,'send',new=send),patch.object(module,'_check',side_effect=check), \
                    patch.object(request_type,'check',new=request_check):
                worker=_ThreadCustody(target=publish,args=());worker.start()
                if case in ('duplicate','close-active'):
                    assert entered.wait(3)
                    owner=source.retained_answer_publication()
                    with unittest.TestCase().assertRaises(store.Refused):source.publish_answer()
                    assert not source._state.stop.is_set() and not startup.is_set()
                    if case=='close-active':
                        try:source.close()
                        except module.MailboxAnswerPending as pending:
                            assert pending.owner.is_same_publication(owner) and pending.startup is startup
                            held_files()
                            with unittest.TestCase().assertRaises(module.MailboxAnswerPending):pending.finish_cleanup()
                        else:raise AssertionError('active answer lost original source scopes')
                        with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
                    release.set()
                _finish_threads(worker)
            if flag_changed:os.set_inheritable(write_fd,False);flag_changed.clear()
            done.set();_finish_threads(reader);assert not reader_errors,reader_errors
            owner=source.retained_answer_publication();assert owner is not None
            if case=='token-interrupt':
                assert token_caught and len(errors)==1 and isinstance(errors[0],module.MailboxAnswerPending)
                assert owner.published and not owner.retired and startup._publishing is owner._record
                assert owner.private_causes[0] is source.private_causes[0] is token_fault
                with unittest.TestCase().assertRaises(module.MailboxAnswerPending):source.close()
                held_files()
                with patch.object(FixedDataControl,'send',side_effect=AssertionError('answer send repeated')):
                    errors[0].finish_cleanup()
                assert startup._publishing is False and owner.retired
            else:
                assert owner.retired and startup._publishing is False
            failed=case in ('zero','partial-error','cancel-full','close-active','guard-cut','physical','missing-watch','request-change','call-change')
            if failed:
                assert len(errors)==1 and not results and not owner.published,errors
                assert owner.private_causes and owner.private_causes[0] is source.private_causes[0]
            elif case!='token-interrupt':
                assert not errors and len(results)==1 and results[0].is_same_publication(owner),errors
                assert owner.published and not owner.private_causes
            if case in ('maximum','normal','empty','nul','short','duplicate','cancel-full','token-interrupt'):
                assert bytes(received)==encoded,(len(received),len(encoded))
                assert decode_answer_frames(call.data.scope_id,call.data.sequence,bytes(received))==expected
            if case in ('zero','guard-cut','physical','missing-watch'):assert not received and not owner.published
            if case in ('guard-cut','physical','missing-watch'):assert not sent
            if case in ('request-change','call-change'):
                first_frame_bytes=4+int.from_bytes(encoded[:4],'big')
                assert len(sent)==1 and bytes(received)==encoded[:first_frame_bytes]
                assert not owner.published
            if case=='partial-error':
                assert bytes(received)==encoded[:7] and owner.bytes_sent==7
                assert owner.private_causes[0] is first
            assert owner.bytes_sent==len(received)
            if case!='missing-watch':assert owner.result is source.execution_result
            causes=owner.private_causes;del owner;gc.collect();owner=source.retained_answer_publication()
            assert owner.private_causes==causes
            for copier in (copy.copy,copy.deepcopy,pickle.dumps):
                with unittest.TestCase().assertRaises(TypeError):copier(owner)
            with unittest.TestCase().assertRaises(store.Refused):source.publish_answer()
            assert owner.private_causes==causes
            watch=startup.retained_parent_watch()
            if watch is not None:watch.close();assert watch.joined and watch.retired
            source.close();startup.finish()
            return {'case':case,'published':owner.published,'retired':owner.retired,
                    'bytes_sent':owner.bytes_sent,'causes':len(causes),'kind':expected['kind']}
        finally:
            release.set()
            if worker is not None:_finish_threads(worker)
            if flag_changed:os.set_inheritable(write_fd,False)
            done.set()
            if reader is not None:_finish_threads(reader)
            owner=source.retained_answer_publication()
            if owner is not None and not owner.retired:owner.finish_cleanup()
    return run_flow('normal',before_flow=prepare,inspect_flow=inspect,answer_text=text)


class MailboxAnswerPublicationControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-answer-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=45)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        value=json.loads(result.stdout);self.assertEqual(value['leftovers'],0)
        self.assertTrue(value['all_threads_joined']);self.assertEqual(value['full_input_bytes'],413136)
        self.assertEqual(value['vm_children_joined'],1);self.assertEqual(value['source_peers_joined'],1)
        self.assertFalse(value['actual_vm_qualified']);self.assertFalse(value['node_qualified'])
        self.assertFalse(value['default_worker_activated']);print(result.stdout.decode().strip())
    def test_original_derived_answer_and_retained_alias(self):self.child('normal')
    def test_complete_maximum_answer_uses_all_original_chunks(self):self.child('maximum')
    def test_actual_empty_final_text_is_named_nonpublishable(self):self.child('empty')
    def test_actual_nul_final_text_is_named_nonpublishable(self):self.child('nul')
    def test_actual_short_writes_and_eagain_eintr_preserve_full_bytes(self):self.child('short')
    def test_zero_write_fails_without_a_published_flag(self):self.child('zero')
    def test_partial_native_write_error_preserves_first_cause(self):self.child('partial-error')
    def test_full_bytes_before_cancel_do_not_publish_success(self):self.child('cancel-full')
    def test_active_close_preserves_all_outer_scopes(self):self.child('close-active')
    def test_duplicate_active_call_does_not_cancel_original(self):self.child('duplicate')
    def test_original_cut_crossing_after_wait_sends_no_byte(self):self.child('guard-cut')
    def test_changed_original_pipe_flags_refuse_before_send(self):self.child('physical')
    def test_missing_actual_parent_watch_sends_no_byte(self):self.child('missing-watch')
    def test_interrupted_token_release_retries_no_send(self):self.child('token-interrupt')
    def test_current_request_bytes_change_refuses_after_first_answer_fragment(self):self.child('request-change')
    def test_current_original_call_labels_change_refuses_after_first_answer_fragment(self):self.child('call-change')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_answer(sys.argv[2]),sort_keys=True))
    else:unittest.main()
