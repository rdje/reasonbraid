"""Actual original mailbox Call/slot eight-lease export and quiescent adoption."""
import copy
import errno
import gc
import json
import os
from pathlib import Path
import pickle
import socket
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_mailbox_input_export as module
from harness_guest_input_capsule import GuestInputReceiver
from harness_mailbox_input_match import match_inputs
import harness_private_store as store
from test_harness_guest_input_capsule import observe_rights
from test_harness_mailbox_producer_call import run_call
from test_harness_serial_startup import live


def run_export(case, *, terminal=False):
    expected_close=[]
    def inspect(startup,call,peer):
        source=startup.retained_profile_sources()
        state=source._state
        staged=call._staged
        originals=module._sources(call,state)
        original_pins=tuple(module.source_pin(fd,role,state.provider.root.device)
                            for role,fd in enumerate(originals))
        baseline=live()
        receiver=GuestInputReceiver(peer,deadline=startup.deadline)
        receive=receiver.receive if terminal else receiver.receive_for_response
        reply_pin=os.fstat(call._reply_reader._fd)
        assert threading.active_count()==1
        native_sendmsg=socket.socket.sendmsg
        native_send=socket.socket.send
        native_pin=module.source_pin
        sends,transfers,failures=[],[],[]
        entered,release=threading.Event(),threading.Event()
        sender=None
        owner=capsule=None
        error=OSError(errno.EIO,'controlled original mailbox source send failure')
        def sendmsg(channel,buffers,ancillary,*args):
            assert channel is call._source_slot._bridge
            sends.append('rights')
            if case=='zero': return 0
            if case in ('partial','fragmented'): count=native_sendmsg(channel,[buffers[0][:1]],ancillary,*args)
            else: count=native_sendmsg(channel,buffers,ancillary,*args)
            transfers.append(count)
            if case in ('cancel-partial','close-active'):
                if case=='cancel-partial': startup.close()
                else:
                    entered.set()
                    assert release.wait(2)
            return count
        def send(channel,data,*args):
            sends.append('plain')
            if case=='partial':
                raise error
            return native_send(channel,data,*args)
        changed=[]
        def pins(fd,role,device):
            if case=='version-race' and role==1 and not changed:
                changed.append(True)
                path=ROOT/staged.work_relative/'request.json'
                path.write_bytes(staged.canonical_data)  # Same bytes, new version; never recapture it.
            return native_pin(fd,role,device)
        def exporting():
            nonlocal owner
            try: owner=call.export_inputs()
            except BaseException as actual: failures.append(actual)
        try:
            assert call.retained_input_export() is None
            for operation in (module.MailboxInputExport,lambda:call.export_inputs(peer)):
                with unittest.TestCase().assertRaises(TypeError): operation()
            assert call._input_export is None
            if case=='cancel-before': startup.close()
            if case=='replace-file':
                path=ROOT/staged.work_relative
                (path/'request.json').rename(path/'original-request.json')
                (path/'request.json').write_bytes(staged.canonical_data)
                (path/'request.json').chmod(0o600)
            with patch.object(socket.socket,'sendmsg',sendmsg),patch.object(socket.socket,'send',send), \
                    patch.object(module,'source_pin',side_effect=pins):
                if case=='close-active':
                    sender=threading.Thread(target=exporting)
                    sender.start();assert entered.wait(2)
                    try: source.close()
                    except module.MailboxInputExportPending as pending:
                        assert pending.owner is call._input_export and pending.startup is startup
                        held_pending=pending
                    else: raise AssertionError('active eight-lease sender lost original source scopes')
                    assert all(os.fstat(fd).st_ino==pin[1] for fd,pin in baseline.items())
                    assert not state.finished and not staged._finished
                    with unittest.TestCase().assertRaises(module.MailboxInputExportPending): held_pending.finish_cleanup()
                    with unittest.TestCase().assertRaises(store.Refused): call.export_inputs()
                    release.set();sender.join(2);assert not sender.is_alive()
                    held_pending.finish_cleanup()
                else: exporting()
            negative=case in ('zero','partial','cancel-partial','close-active','cancel-before','replace-file','version-race')
            if negative:
                assert owner is None and len(failures)==1
                assert call.retained_input_export() is None
                assert call.private_causes==source.private_causes==(failures[0],)
                assert state.finished and staged._finished and state.vm._closed
                assert call._input_export._finished and not call._input_export.published
                if case=='partial': assert failures[0] is error
                with observe_rights() as (received,_):
                    try: capsule=receive()
                    except store.Refused:
                        assert case not in ('cancel-partial','close-active') or received
                    except OSError as stopped:
                        assert case in ('cancel-partial','close-active') and stopped.errno==errno.ENOTCONN
                    else:
                        assert case in ('cancel-partial','close-active')
                        assert len(received)==8
                        capsule.check()  # Independent metadata only; no original use after root stop.
                    if case in ('partial','cancel-partial','close-active'): assert len(received)==8
                    else: assert received==[]
                if capsule is None:
                    for fd in received:
                        with unittest.TestCase().assertRaises(OSError): os.fstat(fd)
            else:
                assert not failures and type(owner) is module.MailboxInputExport
                assert owner.published and call.retained_input_export() is owner
                if case=='fragmented':
                    assert sends==['rights','plain'] and transfers==[1]
                else:
                    assert sends==['rights'] and transfers[0]>4
                with observe_rights() as (received,_): capsule=receive()
                assert len(received)==8 and tuple(capsule._pins)==original_pins
                assert (capsule.scope_id,capsule.sequence)==(call.data.scope_id,call.data.sequence)
                for original,actual in zip(originals,received):
                    a,b=os.fstat(original),os.fstat(actual)
                    assert (a.st_dev,a.st_ino)==(b.st_dev,b.st_ino)
                    assert not os.get_inheritable(actual)
                match_inputs(capsule,profile=state.provider,work=staged._work,body=staged._body,
                             certificate=staged._certificate,request=call._request,call=call.data)
                if terminal:
                    assert receiver._response_capsule is None
                    call._reply_reader.check()
                    held_reply=os.fstat(call._reply_reader._fd)
                    assert (held_reply.st_dev,held_reply.st_ino)==(reply_pin.st_dev,reply_pin.st_ino)
                    assert call._reply_reader is call._source_slot._reply
                for operation in (copy.copy,copy.deepcopy,pickle.dumps):
                    with unittest.TestCase().assertRaises(TypeError): operation(owner)
                del owner;gc.collect();owner=call.retained_input_export()
                assert owner is call._input_export and owner.published
                if case=='close-fault':
                    exact=KeyboardInterrupt('controlled source bridge stop interruption')
                    native_shutdown=socket.socket.shutdown
                    calls=[]
                    def shutdown(channel,how):
                        if channel is owner._channel:
                            calls.append(how)
                            native_shutdown(channel,how)
                            if len(calls)==1: raise exact
                            return
                        return native_shutdown(channel,how)
                    capsule.close();capsule=None
                    expected_close.append(exact)
                    with patch.object(socket.socket,'shutdown',shutdown):
                        for _ in range(2):
                            with unittest.TestCase().assertRaises(KeyboardInterrupt) as caught: source.close()
                            assert caught.exception is exact
                    assert calls==[socket.SHUT_WR,socket.SHUT_RD]
                    assert state.finished and staged._finished and state.producer._finished
                    assert staged._body.fd==staged._certificate.fd==staged._work.fd==-1
                    assert source.private_causes==(exact,)
                else:
                    source.close()
                    capsule.check()  # Received native copies outlive retired originals.
                    for fd in originals:
                        with unittest.TestCase().assertRaises(OSError): os.fstat(fd)
                    assert owner.published and owner._finished
            with unittest.TestCase().assertRaises(store.Refused): call.export_inputs()
            assert not (ROOT/startup.offer.provider_profile).parent.joinpath('credentials/unopened.key').exists()
            return {'case':case,'received':len(received),'sources_retired':state.finished,'terminal':terminal,
                    'export_published':call._input_export.published,'all_sender_threads_joined':sender is None or not sender.is_alive()}
        finally:
            release.set()
            if sender is not None: sender.join(2)
            assert sender is None or not sender.is_alive()
            if capsule is not None: capsule.close()
    return run_call('normal',inspect,expected_close)


class MailboxInputExportControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-export-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()),[])
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                                   __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=20)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['export']['all_sender_threads_joined'])
        print(result.stdout.decode().strip())
    def test_exact_original_eight_leases_and_independent_custody(self): self.child('normal')
    def test_first_byte_rights_and_plain_remainder_transfer_once(self): self.child('fragmented')
    def test_zero_write_spends_original_export_without_rights(self): self.child('zero')
    def test_partial_rights_then_send_failure_drains_actual_imports(self): self.child('partial')
    def test_complete_rights_then_cancel_is_not_known_unused(self): self.child('cancel-partial')
    def test_close_keeps_actual_sender_and_all_outer_scopes(self): self.child('close-active')
    def test_original_cancel_before_export_sends_no_rights(self): self.child('cancel-before')
    def test_equal_byte_replaced_source_refuses(self): self.child('replace-file')
    def test_version_change_between_guard_and_pin_is_not_recaptured(self): self.child('version-race')
    def test_bridge_stop_failure_still_retires_all_staged_files_once(self): self.child('close-fault')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child': print(json.dumps(run_export(sys.argv[2]),sort_keys=True))
    else: unittest.main()
