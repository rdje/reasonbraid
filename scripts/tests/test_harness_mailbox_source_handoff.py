"""Original publisher/export to unchanged native source; no Node or use grant."""
import errno
import json
import os
from pathlib import Path
import signal
import socket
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
import harness_monitored_worker as monitor
import harness_owned_child as owned
from harness_mailbox_source_channel import CLOCK_STARTED
from harness_mailbox_source_startup import BOOTSTRAP
from harness_mailbox_source_wire import preparation_frame
import harness_mailbox_source_messages as wire
from harness_provider_credentials import CredentialLease
from harness_provider_stdin import CredentialStdin
from probe_harness_mailbox_source_main import _read, _message, _SourceEnded
from probe_harness_mailbox_source_transport import _channels, _rights
from probe_harness_mailbox_source_child import transfer
from test_harness_mailbox_producer_call import run_call
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_request_inputs import KEY
from test_harness_serial_startup import live

# Producer preparation's blanket child prohibition stays active. This control
# alone starts one exact unchanged source entry; no QEMU/guest process escapes it.
NATIVE_POPEN=subprocess.Popen
ENTRY=ROOT/'scripts/harness_mailbox_source_worker.py'


def _join(child, cut):
    """Consume this authentic session leader while every secret/file stays held."""
    natural=False
    while child.returncode is None:
        try:
            if owned.exited_unreaped(child):
                natural=True
                break
            if time.monotonic()>=cut:
                break
            time.sleep(.01)
        except BaseException:
            owned.kill_and_reap(child)
            raise
    if child.returncode is None:
        owned.kill_and_reap(child)
    if not natural:
        raise AssertionError('fixed source did not finish before its original cut')


def run_handoff(case):
    assert case in ('normal','partial')
    prepare_native_image_baseline()
    expected_close=[]
    def inspect(startup,call,peer,reply):
        assert threading.active_count()==1
        state=call._state()
        baseline=live()
        call.check_preparation()
        credential=ROOT/state.provider.settings.credential_path
        credential.write_bytes(json.dumps({'version':state.provider.settings.credential_version,
            'kind':'api-key','value':KEY}).encode())
        credential.chmod(0o600)
        child=None
        actual_error=OSError(errno.EIO,'controlled partial original source handoff')
        exported=None
        primary=None
        observed_ready=False
        native_sendmsg=socket.socket.sendmsg
        native_send=socket.socket.send
        sends=[]
        def sendmsg(channel,buffers,ancillary,*args):
            assert channel is call._source_slot._bridge
            sends.append('rights')
            return native_sendmsg(channel,[buffers[0][:1] if case=='partial' else buffers[0]],ancillary,*args)
        def send(channel,data,*args):
            assert channel is call._source_slot._bridge
            if case=='partial':raise actual_error
            return native_send(channel,data,*args)
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-handoff-source-lookup-') as temporary, \
                socket.socket() as reservation, \
                CredentialLease(state.provider,call._request,deadline=call._deadline) as key, CredentialStdin(key) as header, \
                _channels() as (bootstrap,child_bootstrap,_unused_bridge,_unused_child_bridge,pairs):
            lookup=Path(temporary)
            assert list(lookup.iterdir())==[]
            reservation.bind(('127.0.0.1',0)) # Retain a non-listening port; no HTTP peer or external endpoint.
            port=reservation.getsockname()[1]
            (incoming,node_write),(node_read,outgoing),(_unused_reply_read,_unused_reply_write)=pairs
            source_descriptors=(key.fd,header.fd)
            source_pins={fd:(os.fstat(fd).st_dev,os.fstat(fd).st_ino) for fd in source_descriptors}
            original_reply=os.fstat(call._reply_reader._fd)
            environment={'PATH':os.environ.get('PATH',os.defpath),'LANG':'C','LC_ALL':'C',
                'HOME':str(lookup),'TMPDIR':str(lookup),'XDG_CACHE_HOME':str(lookup),'PYTHONNOUSERSITE':'1'}
            command=[sys.executable,'-I','-B','-S','-X','pycache_prefix='+str(lookup),str(ENTRY)]
            try:
                mask=signal.pthread_sigmask(signal.SIG_BLOCK,signal.valid_signals()-{signal.SIGKILL,signal.SIGSTOP})
                try:
                    child=NATIVE_POPEN(command,stdin=child_bootstrap,stdout=peer,stderr=reply,
                        cwd=ROOT/call.data.work,env=environment,close_fds=True,start_new_session=True)
                finally:signal.pthread_sigmask(signal.SIG_SETMASK,mask)
                child_bootstrap.close()
                _rights(bootstrap,BOOTSTRAP,[incoming.fd,outgoing.fd,header.fd],key.deadline)
                bootstrap.shutdown(socket.SHUT_WR)
                incoming.close();outgoing.close()
                assert _read(node_read.fd,len(CLOCK_STARTED),child,key.deadline)==CLOCK_STARTED
                remaining=int((key.deadline-time.monotonic())*1000)
                call_value=json.loads(call.offer_frame()[4:])
                transfer(node_write.fd,preparation_frame({'protocol':5,'kind':'prepare_mailbox_source',
                    'provider_profile':state.provider.relative,'fixture_port':port,'lifetime_ms':remaining,
                    'call':call_value}),key.deadline,writing=True)
                with patch.object(socket.socket,'sendmsg',sendmsg),patch.object(socket.socket,'send',send):
                    try:exported=call.export_inputs()
                    except BaseException as error:
                        primary=error
                        assert case=='partial' and error is actual_error,error
                        expected_close.append(error)
                if case=='normal':
                    ready=_message(node_read.fd,wire.parse_ready,child,key.deadline)
                    assert ready.call==call.data and ready.response_bytes==wire.MAX_RESPONSE_BYTES
                    observed_ready=True
                    key.check();header.check();call.check_preparation()
                    assert call.retained_input_export() is exported
                else:
                    try:_message(node_read.fd,wire.parse_ready,child,key.deadline)
                    except _SourceEnded:pass
                    else:raise AssertionError('partial capsule reached source Ready')
                    assert call.private_causes==startup.retained_profile_sources().private_causes==(actual_error,)
                    assert call.retained_input_export() is None
                call._reply_reader.check() # Physical custody, including after export refusal.
                held=os.fstat(call._reply_reader._fd)
                assert (held.st_dev,held.st_ino)==(original_reply.st_dev,original_reply.st_ino)
                node_write.close() # No dispatch frame: the actual source must finish unused preparation.
            finally:
                node_write.close()
                if child is not None:
                    _join(child,key.deadline)
                    # Even failed/closed publisher state cannot retire actual
                    # key/header FDs while its independent source is still live.
                    assert all((os.fstat(fd).st_dev,os.fstat(fd).st_ino)==pin
                        for fd,pin in source_pins.items())
                bootstrap.close()
            assert child.returncode==(0 if case=='normal' else 1)
            assert list(lookup.iterdir())==[]
            if case=='normal':key.check();header.check();call.check_preparation()
        for fd in source_descriptors:
            try:os.fstat(fd)
            except OSError as error:assert error.errno==errno.EBADF
            else:raise AssertionError('key/header survived actual source join and close')
        current=live()
        if case=='normal':
            assert current==baseline
        else:
            # Failed export closes its actual outer publisher scopes. These
            # expected retirements are allowed; no new/reused descriptor is.
            assert state.finished
            assert all(baseline.get(fd)==stamp for fd,stamp in current.items())
        return {'ready':observed_ready,'source_exit':child.returncode,'source_joined':True,
            'key_held_through_source_join':True,'key_header_closed':True,'separate_reply_retained':True,
            'rights_sends':len(sends),'dispatch_frames_sent':0,'first_error_retained':primary is actual_error if primary else False}
    return run_call(
        'normal',
        expected_close=expected_close,
        inspect_source=inspect,
        startup_lifetime_ms=15000,
    )


class MailboxSourceHandoffControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-handoff-parent-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()),[])
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=25)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout);proof=record['export']
        self.assertEqual(record['leftovers'],0);self.assertTrue(record['all_threads_joined'])
        self.assertEqual(proof['ready'],case=='normal');self.assertEqual(proof['source_exit'],0 if case=='normal' else 1)
        for field in ('source_joined','key_held_through_source_join','key_header_closed','separate_reply_retained'):
            self.assertTrue(proof[field],field)
        self.assertEqual(proof['rights_sends'],1);self.assertEqual(proof['dispatch_frames_sent'],0)
        self.assertEqual(proof['first_error_retained'],case=='partial')
        print(result.stdout.decode().strip())
    @unittest.skipUnless(monitor.supported_host(), 'ready handoff requires a qualified monitored worker host')
    def test_actual_publisher_eight_leases_reach_fixed_source_ready_and_join_before_key_close(self):
        self.child('normal')
    def test_partial_actual_export_refuses_in_fixed_source_and_joins_before_key_close(self):self.child('partial')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_handoff(sys.argv[2]),sort_keys=True))
    else:unittest.main()
