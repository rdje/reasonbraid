"""Actual original Task startup/FIFO/seven-rights export; no provider or VM.

Subjects: harness_system_input_sender.py, harness_system_broker_call.py.
Small runtime/image fixtures are simulated; imported handles and socket I/O are real.
"""
import array
import copy
from contextlib import contextmanager
import json
import os
from pathlib import Path
import pickle
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'scripts'), str(ROOT / 'scripts/tests')]
import harness_private_store as store
from harness_guest_task_wire import receive_task_input
from harness_serial_startup import SerialStartup
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_broker_call import SystemBrokerCall
from harness_system_input_capsule import SystemInputReceiver
import harness_system_input_sender as sender
from probe_harness_task_input import samples
from test_harness_guest_input_capsule import observe_rights
from test_harness_guest_task_wire import SCOPE, records, frame as task_frame
from test_harness_provider_credentials import frame as request_frame
from test_harness_serial_broker_worker import roles
from test_harness_system_broker import sources, refuse, assert_closed


@contextmanager
def original():
    saved = os.dup(0)
    startup = None
    try:
        with roles() as (bootstrap, writer, _, peer, _, publish), sources() as (value, _, _):
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            publish()
            startup = SerialStartup.from_stdio()
            data = samples()['simple']
            packet = b''.join(task_frame(row) for row in records(data))
            assert writer.write(packet) == len(packet)
            cut = startup.startup_started + 5
            receive_task_input(startup, SCOPE, deadline=cut, cancel=threading.Event().is_set)
            cancel = threading.Event()
            with SystemBrokerInputs.from_task_startup(json.dumps(value).encode(), startup,
                    deadline=cut, cancel=cancel.is_set) as inputs:
                raw = request_frame(inputs.profile)
                os.write(inputs.guest._fifos['inference.out'], b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw)
                with SystemBrokerCall(inputs, 1) as call:
                    yield call, inputs, startup, peer, cancel
    finally:
        if startup is not None:
            startup.finish()
        os.dup2(saved, 0)
        os.close(saved)


def actual_sources(call):
    staged, profile = call._staged, call._inputs._profile
    return (staged._work.fd, staged._body.fd, profile.fd, profile.directory.fd,
            profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)


def run_case(case):
    with original() as (call, inputs, startup, peer, cancel):
        key_opens = []
        def audit(event, args):
            if event == 'open' and isinstance(args[0], (str, bytes)) and os.fsdecode(args[0]).split('/')[-1] == 'api-key.json':
                key_opens.append(True)
                raise AssertionError('source export attempted credential access')
        sys.addaudithook(audit)
        owner = sender.SystemInputSender(call)
        repeat = sender.SystemInputSender(call)
        bridge = startup._slots[0]._bridge
        assert owner._channel is bridge and owner._slot is call._source_slot
        fds = actual_sources(call)
        originals = {fd: (os.fstat(fd).st_dev, os.fstat(fd).st_ino) for fd in fds}
        if case in ('valid', 'partial', 'close-coordination'):
            receiver = None if case == 'close-coordination' else SystemInputReceiver(peer, deadline=inputs._deadline)
            real_sendmsg, real_send = socket.socket.sendmsg, socket.socket.send
            attempts, writes, errors = [], [], []
            entered, done = threading.Event(), threading.Event()
            def close_call():
                entered.set()
                try:
                    call.close()
                except BaseException as error:
                    errors.append(error)
                finally:
                    done.set()
            closer = threading.Thread(target=close_call)
            def sendmsg(sock, buffers, ancillary, *args):
                if sock is not bridge:
                    return real_sendmsg(sock, buffers, ancillary, *args)
                attempts.append(ancillary)
                if case == 'partial':
                    if len(attempts) == 1:
                        raise InterruptedError('controlled before native send')
                    if len(attempts) == 2:
                        raise BlockingIOError('controlled before native send')
                if case == 'close-coordination':
                    closer.start()
                    assert entered.wait(1) and not done.is_set()
                    assert all(os.fstat(fd).st_ino > 0 for fd in fds)
                result = real_sendmsg(sock, [buffers[0][:1]] if case == 'partial' else buffers, ancillary, *args)
                writes.append(result)
                return result
            def send(sock, data, *args):
                result = real_send(sock, data, *args)
                if sock is bridge:
                    writes.append(result)
                return result
            try:
                with patch.object(socket.socket, 'sendmsg', new=sendmsg), patch.object(socket.socket, 'send', new=send):
                    assert owner.publish() is None
            finally:
                if closer.ident is not None:
                    closer.join(2)
            assert not closer.is_alive() and not errors
            assert call._input_export_attempted and call._input_export_published
            assert owner._cut <= inputs._deadline
            if case == 'partial':
                assert len(attempts) == 3 and writes[0] == 1 and sum(writes[1:]) > 4
            if case == 'close-coordination':
                assert done.is_set() and call._closed
                receiver = SystemInputReceiver(peer, deadline=inputs._deadline)
            with observe_rights() as (received, _), receiver.receive_for_response() as capsule:
                assert len(received) == 7
                for original_fd, actual in zip(fds, received):
                    assert (os.fstat(actual).st_dev, os.fstat(actual).st_ino) == originals[original_fd]
                assert (capsule.scope_id, capsule.sequence) == (SCOPE, 1)
                capsule.check()
                if not call._closed:
                    # Actual same opened producer sources, not equal-byte copies.
                    from harness_guest_call import GuestCallOffer
                    from harness_serial_control import parse_offer
                    offered = parse_offer(call.offer_frame()[4:])
                    labels = GuestCallOffer(offered.scope_id, offered.sequence, offered.work,
                        offered.request_bytes, offered.output_tokens, offered.request_sha256)
                    capsule.match_inputs(profile=inputs.profile, work=call.staged.work,
                        body=call.staged.body, request=call.staged.request, offer=labels)
            assert_closed(received)
            for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                try:
                    operation(owner)
                except TypeError:
                    pass
                else:
                    raise AssertionError('source exporter copied')
            refuse(owner.publish)
            if not call._closed:
                refuse(repeat.publish)
                call.check_preparation()
        else:
            receiver = SystemInputReceiver(peer, deadline=inputs._deadline)
            if case == 'source':
                work = call.staged.work
                os.rename('request.json', 'held-original', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                work.create_file('request.json', call._staged._body.expected)
            elif case in ('cancel', 'shutdown-error'):
                cancel.set()
            elif case == 'blocking':
                bridge.setblocking(True)
            elif case == 'inheritable':
                os.set_inheritable(bridge.fileno(), True)
            elif case == 'closed-call':
                call.close()
            elif case == 'backpressure':
                while True:
                    try:
                        bridge.send(b'x'*4096)
                    except BlockingIOError:
                        break
            real_sendmsg = socket.socket.sendmsg
            real_select = sender.selectors.DefaultSelector.select
            real_pin = sender.source_pin
            shutdown = KeyboardInterrupt('controlled original bridge shutdown failure')
            real_shutdown = socket.socket.shutdown
            def sendmsg(sock, buffers, ancillary, *args):
                if case == 'partial-cancel' and sock is bridge:
                    result = real_sendmsg(sock, [buffers[0][:1]], ancillary, *args)
                    cancel.set()
                    return result
                return real_sendmsg(sock, buffers, ancillary, *args)
            def select(selector, *args):
                result = real_select(selector, *args)
                if case == 'stop-after-wait' and result:
                    startup.close()
                return result
            mutated = []
            def pin(fd, role, device):
                if case == 'epoch-window' and role == 1 and not mutated:
                    current = os.fstat(fd)
                    os.utime('request.json', ns=(current.st_atime_ns, current.st_mtime_ns+1000000),
                             dir_fd=call._staged._work.fd)
                    mutated.append(True)
                return real_pin(fd, role, device)
            def close(sock, direction):
                if case == 'shutdown-error' and sock is bridge:
                    raise shutdown
                return real_shutdown(sock, direction)
            with patch.object(socket.socket, 'sendmsg', new=sendmsg), \
                    patch.object(sender.selectors.DefaultSelector, 'select', new=select), \
                    patch.object(sender, 'source_pin', new=pin), \
                    patch.object(socket.socket, 'shutdown', new=close):
                if case == 'shutdown-error':
                    try:
                        owner.publish()
                    except BaseExceptionGroup as error:
                        assert type(error.exceptions[0]) is store.Refused
                        assert error.exceptions[1] is shutdown
                    else:
                        raise AssertionError('original send and shutdown causes lost')
                else:
                    refuse(owner.publish)
            assert call._input_export_attempted and not call._input_export_published
            assert owner._attempted
            if case == 'shutdown-error':
                # Failed shutdown stays owned by startup's physical close; do not
                # wait on a peer that has not received EOF or retry that syscall.
                pass
            elif case == 'backpressure':
                assert owner._cut == inputs._deadline
                peer.setblocking(False)
                while True:
                    data, ancillary, _, _ = peer.recvmsg(4096, socket.CMSG_SPACE(64))
                    assert ancillary == []
                    if not data:
                        break
                    assert set(data) == {ord('x')}
            else:
                with observe_rights() as (received, _):
                    refuse(receiver.receive)
                if case == 'partial-cancel':
                    assert len(received) == 7
                else:
                    assert received == []
                assert_closed(received)
            if case == 'epoch-window':
                assert mutated == [True]
        if not call._closed:
            for fd, pin in originals.items():
                assert (os.fstat(fd).st_dev, os.fstat(fd).st_ino) == pin
        inputs.check()
        owner.close()
        owner.close()
        assert bridge.fileno() >= 0 and not key_opens
        return {'case': case, 'key_opens': len(key_opens), 'provider_calls': 0, 'vm_starts': 0,
                'actual_sources': 7, 'original_bridge_borrowed_until_finish': True}


class SystemInputSenderControls(unittest.TestCase):
    def test_no_foreign_call_bridge_or_label_arguments(self):
        with self.assertRaises(store.Refused):
            sender.SystemInputSender(object())
        with self.assertRaises(TypeError):
            sender.SystemInputSender(object(), socket.socket)

    def test_original_startup_bridge_seven_sources_once_cuts_and_cleanup(self):
        for case in ('valid', 'partial', 'close-coordination', 'source', 'cancel', 'blocking',
                     'inheritable', 'closed-call', 'backpressure', 'partial-cancel',
                     'stop-after-wait', 'epoch-window', 'shutdown-error'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--case', case],
                                        cwd=ROOT, capture_output=True, timeout=15)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                observed = json.loads(result.stdout)
                self.assertEqual(observed['actual_sources'], 7)
                print(result.stdout.decode().strip())


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--case':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
