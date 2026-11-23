"""Actual original system Call/slot/reply/FIFO; runtime fixtures simulated.

Subjects: harness_system_broker_response.py, harness_system_broker_call.py.
No key/runtime query/provider/VM is selected by the response operations.
"""
from contextlib import contextmanager
import copy
import json
import os
from pathlib import Path
import pickle
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]
from harness_guest_broker_response import receive_response as fixture_receive
from harness_guest_session import GuestSession
from harness_guest_task_wire import receive_task_input
from harness_inference_broker import response_frame
import harness_private_store as store
from harness_serial_startup import SerialStartup
from harness_system_broker_call import SystemBrokerCall
from harness_system_broker_inputs import SystemBrokerInputs
import harness_system_broker_response as response
from harness_system_input_capsule import SystemInputReceiver
from harness_system_input_sender import SystemInputSender
from probe_harness_task_input import samples
from test_harness_guest_channel_response import drain
from test_harness_guest_task_wire import records, frame as task_frame, SCOPE
from test_harness_provider_credentials import frame as request_frame
from test_harness_serial_broker_worker import roles
from test_harness_system_broker import sources, refuse

BODY = b'data: {"text":"bounded system reply"}\n\n'


@contextmanager
def original(lifetime=8):
    saved = os.dup(0)
    startup = None
    try:
        with roles() as (bootstrap, writer, _, peer, reply_writer, publish), sources() as (value, _, _):
            value['lifetime_ms'] = int(lifetime*1000)
            value['provider']['lifetime_ms'] = min(value['provider']['lifetime_ms'], value['lifetime_ms'])
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            startup = SerialStartup.from_stdio()
            packet = b''.join(task_frame(row) for row in records(samples()['simple']))
            assert writer.write(packet) == len(packet)
            cut = startup.startup_started+lifetime
            cancel = threading.Event()
            receive_task_input(startup, SCOPE, deadline=cut, cancel=cancel.is_set)
            with SystemBrokerInputs.from_task_startup(json.dumps(value).encode(), startup,
                    deadline=cut, cancel=cancel.is_set) as inputs:
                raw = request_frame(inputs.profile)
                os.write(inputs.guest._fifos['inference.out'], b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw)
                with SystemBrokerCall(inputs, 1) as call:
                    yield call, inputs, startup, peer, reply_writer, cancel
    finally:
        if startup is not None:
            startup.finish()
        os.dup2(saved, 0)
        os.close(saved)


def wire(call, *, body=BODY, **changes):
    value = {'protocol': 1, 'kind': 'system_source_response',
             'scope_id': call._inputs.offer.guest.scope_id, 'sequence': call._sequence,
             'response_bytes': len(body)}
    value.update(changes)
    metadata = json.dumps(value, separators=(',', ':')).encode()
    return len(metadata).to_bytes(4, 'big')+metadata+body


def immutable(owner, constructor):
    for action in (lambda: copy.copy(owner), lambda: copy.deepcopy(owner), lambda: pickle.dumps(owner),
                   constructor, lambda: setattr(owner, '_call', object())):
        try:
            action()
        except (TypeError, AttributeError):
            pass
        else:
            raise AssertionError('original system response owner escaped')


def run_case(case):
    key_opens = []
    def audit(event, args):
        if event == 'open' and isinstance(args[0], (str, bytes)) and os.fsdecode(args[0]).split('/')[-1] == 'api-key.json':
            key_opens.append(True)
            raise AssertionError('response path opened a credential')
    sys.addaudithook(audit)
    with original() as (call, inputs, startup, peer, writer, cancel):
        held = (call.staged._work.fd, call.staged._body.fd, inputs.profile.fd,
                inputs.guest._work.fd, *inputs.guest._fifos.values())
        reader = call._reply_reader
        channel = inputs.reader
        slot_fds = (call._source_slot._bridge.fileno(), reader._fd)
        if case != 'unpublished':
            SystemInputSender(call).publish()
            with SystemInputReceiver(peer, deadline=inputs._deadline).receive() as capsule:
                capsule.check()
        data = wire(call)
        if case == 'fixture':
            data = wire(call, protocol=2, kind='guest_source_response')
        elif case == 'scope':
            data = wire(call, scope_id='foreign')
        elif case == 'bool':
            data = wire(call, sequence=True)
        elif case == 'maximum':
            data = wire(call, response_bytes=inputs.offer.provider.maximum.response_bytes+1)
        elif case == 'unknown':
            data = wire(call, authority=True)
        elif case == 'truncated':
            data = data[:-1]
        elif case == 'extra':
            data += b'x'
        assert writer.write(data) == len(data)
        writer.close()  # Actual original pipe EOF, not an injected receipt result.
        native_read, native_write = os.read, os.write
        reads, writes = [], []
        primary = OSError('controlled original system FIFO failure')
        cleanup = OSError('controlled local FIFO cleanup failure')
        def read(fd, size):
            if fd == reader._fd:
                reads.append(size)
                if case == 'partial-cancel' and len(reads) == 2:
                    cancel.set()
                    raise InterruptedError('controlled actual partial reply cancellation')
            partial = case == 'partial' and fd == reader._fd and len(reads) == 1
            return native_read(fd, min(size, 1) if partial else size)
        receipt_failure = None
        try:
            with patch.object(os, 'read', new=read):
                reply = call.receive_response()
        except store.Refused as error:
            receipt_failure = error
        rejected = case in ('fixture','scope','bool','maximum','unknown','truncated','extra','unpublished','partial-cancel')
        assert rejected == (receipt_failure is not None), (repr(receipt_failure), len(reads), time.monotonic()-startup.startup_started, call._response_cut, inputs._deadline)
        assert call._response_attempted and reader._receipt_attempted
        if case == 'unpublished':
            assert call._response_cut is None
        else:
            assert call._response_cut <= inputs._deadline
        assert all(os.fstat(fd).st_ino > 0 for fd in (*held, *slot_fds))
        if rejected:
            assert cancel.is_set() and call.response_delivery is None
            before = len(reads)
            def forbidden(*args):
                raise AssertionError('failed receipt attempted another pipe read')
            with patch.object(os, 'read', new=forbidden):
                refuse(call.receive_response)
            assert len(reads) == before
        else:
            assert reply.body_for(call) == BODY
            assert call._response_cut+1 < inputs._deadline
            immutable(reply, response.SystemCallReply)
            refuse(lambda: reply.body_for(object()))
            # Closed fixture APIs refuse the system family without consuming it.
            refuse(lambda: fixture_receive(call))
            refuse(lambda: channel.write_response(reply))
            assert not cancel.is_set() and not call._response_delivery_attempted
            if case == 'foreign':
                with GuestSession(inputs.offer.guest.runtime_profile, inputs.offer.guest.artifacts,
                        deadline=inputs._deadline, cancel=inputs._cancel,
                        task_data=startup._task_input) as foreign:
                    other = foreign.prepare_inference_channel(4096)
                    refuse(lambda: response.write_response(other, reply))
                    assert not other._closed.is_set() and not channel._closed.is_set()
                for wrong in (object(), BODY, None):
                    refuse(lambda: response.write_response(channel, wrong))
                assert not cancel.is_set() and not call._response_delivery_attempted
            if case == 'cancelled':
                cancel.set()
            elif case == 'replaced':
                work_fd = inputs.guest._work.fd
                os.rename('inference.in','held.in',src_dir_fd=work_fd,dst_dir_fd=work_fd)
                os.mkfifo('inference.in',0o600,dir_fd=work_fd)
            elif case == 'backpressure':
                while True:
                    try:
                        native_write(inputs.guest._fifos['inference.in'], b'x'*65536)
                    except BlockingIOError:
                        break
            def write(fd, data):
                if fd == channel._write_fd:
                    writes.append(len(data))
                    if case == 'partial' and len(writes) == 1:
                        raise BlockingIOError('controlled pre-progress EAGAIN')
                    if case == 'partial' and len(writes) == 2:
                        raise InterruptedError('controlled pre-progress EINTR')
                    if case == 'partial' and len(writes) == 3:
                        return native_write(fd, data[:5])
                    if case == 'failure':
                        raise primary
                return native_write(fd,data)
            caught = None
            original_cut = call._response_cut
            with patch.object(os,'write',new=write):
                try:
                    if case == 'expired-cut':
                        with patch.object(response.time,'monotonic',return_value=call._response_cut+.001):
                            response.write_response(channel,reply)
                    elif case == 'failure':
                        native_close = channel.close
                        def close():
                            native_close()
                            raise cleanup
                        with patch.object(type(channel),'close',lambda owner: close()):
                            response.write_response(channel,reply)
                    else:
                        response.write_response(channel,reply)
                except BaseException as error:
                    caught = error
            failed = case in ('cancelled','replaced','backpressure','expired-cut','failure')
            assert failed == (caught is not None), repr(caught)
            assert call._response_cut == original_cut
            if failed:
                assert call.response_delivery is None and not call._response_delivered
                assert channel.responses_written == 0 and cancel.is_set()
                if case == 'failure':
                    assert isinstance(caught, BaseExceptionGroup) and caught.exceptions == (primary,cleanup)
                else:
                    assert type(caught) is store.Refused, repr(caught)
                if case == 'expired-cut':
                    assert not writes
                if case == 'backpressure':
                    assert time.monotonic() >= original_cut and not writes
            else:
                delivery = call.response_delivery
                assert type(delivery) is response.SystemResponseDelivery
                delivery.require_original(call,reply,channel)
                immutable(delivery,response.SystemResponseDelivery)
                refuse(lambda: delivery.require_original(call,reply,object()))
                assert call._response_delivered and channel.responses_written == 1
                assert drain(inputs.guest._fifos['inference.in']) == response_frame(200,BODY)
                if case == 'partial':
                    assert len(reads) >= 5 and len(writes) >= 4
                before = len(writes)
                with patch.object(os,'write',new=write):
                    refuse(lambda: response.write_response(channel,reply))
                assert len(writes) == before
                call.close()
                assert reply.body_for(call) == BODY
                delivery.require_original(call,reply,channel)  # Metadata only after close.
        # No receipt/delivery failure releases the physical root's reply/bridge.
        assert all(os.fstat(fd).st_ino > 0 for fd in slot_fds)
        if case == 'replaced':
            refuse(inputs.check)  # The changed original FIFO stays invalid.
            assert all(os.fstat(fd).st_ino > 0 for fd in held)
        else:
            inputs.check()
        assert not key_opens and threading.active_count() == 1
        return {'case':case,'receipt':not rejected,'delivered':call._response_delivered,
                'pipe_reads':len(reads),'fifo_writes':len(writes),'key_opens':0,'provider_calls':0,'vm_starts':0}


class SystemBrokerResponseControls(unittest.TestCase):
    def test_actual_system_reply_and_original_fifo_delivery(self):
        for case in ('valid','partial','foreign','fixture','scope','bool','maximum','unknown','truncated',
                     'extra','unpublished','partial-cancel','cancelled','replaced','backpressure','expired-cut','failure'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable,'-I','-B','-S',__file__,'--case',case],
                                        cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--case':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
