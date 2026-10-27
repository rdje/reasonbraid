"""Retained reply/notice races with original objects and an actual source peer.

Each broker runs isolated so its stdio2 reader is adopted before the parent
watcher. The controlled source adopts real rights before threads; no actual
Node admission, provider key/query or VM qualification is implied.
"""

import json
from contextlib import ExitStack
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_exchange import GuestCallExchange
from harness_guest_input_sender import GuestInputSender, _sources
from harness_guest_reply_pipe import GuestReplyReader
import harness_private_store as store
from test_harness_guest_broker_call import send
from test_harness_guest_exchange import original, drain_source_probe
from test_harness_provider_credentials import frame
from test_harness_worker_control import read

BODY = b'data: {"text":"exchange"}\n\n'
SOURCE = r'''
import json,os,socket,sys,time
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_reply_pipe import GuestReplyWriter
from harness_guest_input_capsule import GuestInputReceiver
writer=GuestReplyWriter.from_stdio()
channel=socket.socket(fileno=0)
try:
    with GuestInputReceiver(channel,deadline=time.monotonic()+3).receive() as capsule:
        scope,sequence=capsule.scope_id,capsule.sequence
    print('sources-closed',flush=True)
    if os.read(int(sys.argv[1]),1)!=b'b':
        raise SystemExit(0)
    body=b'data: {"text":"exchange"}\n\n'
    data=json.dumps({'protocol':2,'kind':'guest_source_response','scope_id':scope,
        'sequence':sequence,'response_bytes':len(body)},separators=(',',':')).encode()
    wire=len(data).to_bytes(4,'big')+data+body
    if sys.argv[2]=='malformed': wire+=b'x'
    assert os.write(writer._fd,wire)==len(wire)
    if sys.argv[2]=='live_after_eof':
        writer.close()
        os.close(2)  # controlled peer demonstrates that EOF is not process cleanup
        print('writer-closed-still-live',flush=True)
        os.read(int(sys.argv[1]),1)
finally:
    writer.close()
    channel.detach()
'''


def broker_child(mode, write_fd):
    reader = GuestReplyReader.from_stdio()
    bridge = receiver = probe = thread = owner = None
    gate_read = gate_write = -1
    result = None
    try:
        with original(reply_reader=reader) as (inputs, parent, peer), ExitStack() as cleanup:
            def stop_source_before_outer_inputs():
                nonlocal gate_write
                if bridge is not None:
                    try:
                        bridge.shutdown(socket.SHUT_RDWR)
                    except OSError:
                        pass
                try:
                    if gate_write >= 0:
                        fd, gate_write = gate_write, -1
                        os.close(fd)
                finally:
                    if probe is not None:
                        if thread is not None:
                            drain_source_probe(probe, thread, peer)
                        elif probe.poll() is None:
                            probe.kill()
                            probe.communicate()
                    if owner is not None:
                        owner.close()
            cleanup.callback(stop_source_before_outer_inputs)
            bridge, receiver = socket.socketpair()
            gate_read, gate_write = os.pipe()
            probe = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-c', SOURCE,
                                      str(gate_read), mode], stdin=receiver, stdout=subprocess.PIPE,
                                     stderr=write_fd, pass_fds=(gate_read,), cwd=ROOT)
            os.close(write_fd)
            write_fd = -1  # only the source peer now retains writer ends
            os.close(gate_read)
            gate_read = -1
            receiver.close()
            send(inputs, frame(inputs.profile))
            owner = GuestCallExchange(inputs, parent, source_bridge=bridge)
            descriptors = _sources(owner.call)
            published = threading.Event()
            eof_live, release_source = threading.Event(), threading.Event()
            reply_received = threading.Event()
            errors = []

            def node_peer():
                try:
                    metadata = json.loads(read(peer, int.from_bytes(read(peer, 4), 'big')))
                    if probe.stdout.readline() != b'sources-closed\n':
                        raise AssertionError('original source adoption failed')
                    if not published.wait(2):
                        raise AssertionError('original source publication did not return')
                    if mode in ('notice', 'notice_close_fault'):
                        data = json.dumps({'protocol': 2, 'kind': 'guest_call_notice',
                            'scope_id': metadata['scope_id'], 'sequence': metadata['sequence'],
                            'disposition': 'unknown'}).encode()
                        peer.sendall(len(data).to_bytes(4, 'big') + data)
                        if not parent.available.wait(2):
                            raise AssertionError('original terminal notice not accepted')
                    os.write(gate_write, b'b')
                    if mode == 'live_after_eof':
                        if probe.stdout.readline() != b'writer-closed-still-live\n':
                            raise AssertionError('source did not remain live after EOF')
                        eof_live.set()
                        if not release_source.wait(2):
                            raise AssertionError('caller did not retain source cleanup scope')
                        os.write(gate_write, b'x')
                    probe.communicate(timeout=4)
                    if probe.returncode != 0:
                        raise AssertionError('controlled source peer failed')
                    if mode in ('reply_then_notice', 'notice_during_guard'):
                        if not reply_received.wait(2):
                            raise AssertionError('original reply did not return')
                        data = json.dumps({'protocol': 2, 'kind': 'guest_call_notice',
                            'scope_id': metadata['scope_id'], 'sequence': metadata['sequence'],
                            'disposition': 'refused'}).encode()
                        peer.sendall(len(data).to_bytes(4, 'big') + data)
                except BaseException as error:
                    errors.append(error)
                    peer.close()

            thread = threading.Thread(target=node_peer, name='reply-node-peer')
            thread.start()
            publish = GuestInputSender.publish
            receive = GuestBrokerCall.receive_response
            source_close = GuestInputSender.close
            preparation = GuestBrokerInputs.check_preparation
            stop_failure = RuntimeError('controlled source stop failure')
            close_calls = []

            def publication(sender):
                publish(sender)
                published.set()

            def received(call):
                reply = receive(call)
                if mode == 'post_reply_cancel':
                    parent._cancel('controlled_post_reply_cancel')
                elif mode == 'reply_then_notice':
                    reply_received.set()
                    if not parent.available.wait(2):
                        raise AssertionError('post-reply notice did not arrive')
                return reply

            def closed(sender):
                close_calls.append(sender)
                if mode == 'notice_close_fault' and len(close_calls) == 1:
                    raise stop_failure  # before native shutdown, not an ambiguous FD close
                source_close(sender)

            def prepared(original_inputs):
                if mode == 'notice_during_guard' and owner.reply is not None:
                    reply_received.set()
                    if not parent.available.wait(2):
                        raise AssertionError('notice did not arrive during original guard')
                return preparation(original_inputs)

            caught = None
            value = None
            with patch.object(GuestInputSender, 'publish', new=publication), \
                    patch.object(GuestBrokerCall, 'receive_response', new=received), \
                    patch.object(GuestBrokerInputs, 'check_preparation', new=prepared), \
                    patch.object(GuestInputSender, 'close', new=closed):
                try:
                    value = owner.receive_response()
                except (store.Refused, OSError, BaseExceptionGroup) as error:
                    caught = error
                    assert owner.error is error
            assert owner.call._input_export_published
            assert not owner.call._closed
            assert all(os.fstat(fd).st_ino > 0 for fd in descriptors)
            assert os.fstat(bridge.fileno()).st_ino > 0
            owner.call.check()
            inputs.check()
            for operation in (owner.run, owner.receive_response):
                try:
                    operation()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('exchange attempt slot reset')
            result = {'reply': owner.reply is not None, 'notice': owner.notice is not None,
                      'raised': caught is not None, 'cancelled': parent.cancel.is_set(),
                      'retained': True}
            if owner.reply is not None:
                assert owner.reply.body_for(owner.call) == BODY
            if mode in ('reply', 'live_after_eof'):
                assert value is owner.reply and owner.notice is None and caught is None
                assert not parent.cancel.is_set() and parent._thread.is_alive()
                if mode == 'live_after_eof':
                    assert eof_live.wait(2) and probe.poll() is None
                    assert all(os.fstat(fd).st_ino > 0 for fd in descriptors)
                    result['source_live_after_eof'] = True
                    release_source.set()
            elif mode == 'notice':
                assert value is owner.notice and value.disposition == 'unknown'
                assert owner.reply is None and isinstance(owner.error, store.Refused)
            elif mode == 'reply_then_notice':
                assert value is owner.notice and value.disposition == 'refused'
                assert owner.reply is not None and owner.error is None and caught is None
            elif mode == 'notice_during_guard':
                assert caught is None and owner.notice is not None, 'accepted notice lost during reply guard'
                assert value is owner.notice and owner.reply is not None
                assert isinstance(owner.error, store.Refused)
            elif mode == 'notice_close_fault':
                assert isinstance(caught, BaseExceptionGroup)
                assert caught.exceptions[1] is stop_failure
                assert isinstance(caught.exceptions[0], store.Refused)
                assert owner.notice.disposition == 'unknown'
            elif mode == 'post_reply_cancel':
                assert isinstance(caught, store.Refused) and owner.reply is not None
            else:
                assert mode == 'malformed' and isinstance(caught, store.Refused)
                assert owner.reply is None and owner.notice is None
            thread.join(timeout=5)
            assert not thread.is_alive() and not errors, repr(errors)
            assert probe.poll() == 0  # consume this actual source child before local cleanup
            owner.close()
            inputs.check()
            result['source_reaped_before_close'] = True
    finally:
        for fd in (write_fd, gate_read, gate_write):
            if fd >= 0:
                os.close(fd)
        if bridge is not None:
            bridge.close()
        if receiver is not None:
            receiver.close()
        if probe is not None:
            if thread is not None:
                drain_source_probe(probe, thread, peer)
            elif probe.poll() is None:
                probe.kill()
                probe.communicate()
        if owner is not None:
            owner.close()
        reader.close()
    print(json.dumps(result), flush=True)


class ExchangeReplyControls(unittest.TestCase):
    def run_child(self, mode):
        read_fd, write_fd = os.pipe()
        process = None
        try:
            process = subprocess.Popen([sys.executable, '-B', __file__, '--broker', mode,
                                        str(write_fd)], stdout=subprocess.PIPE, stderr=read_fd,
                                       pass_fds=(write_fd,), cwd=ROOT)
            os.close(read_fd)
            read_fd = -1
            os.close(write_fd)
            write_fd = -1
            output, _ = process.communicate(timeout=15)
            self.assertEqual(process.returncode, 0, output.decode(errors='replace'))
            result = json.loads(output)
            self.assertTrue(result['retained'])
            self.assertTrue(result['source_reaped_before_close'])
            return result
        finally:
            for fd in (read_fd, write_fd):
                if fd >= 0:
                    os.close(fd)
            if process is not None and process.poll() is None:
                process.kill()
                process.communicate()

    def test_reply_returns_before_terminal_notice_without_releasing_custody(self):
        result = self.run_child('reply')
        self.assertTrue(result['reply'])
        self.assertFalse(result['notice'])
        self.assertFalse(result['raised'])

    def test_original_terminal_notice_wins_before_source_body(self):
        result = self.run_child('notice')
        self.assertTrue(result['notice'])
        self.assertFalse(result['reply'])
        self.assertFalse(result['raised'])

    def test_eof_from_a_live_source_does_not_release_original_inputs(self):
        result = self.run_child('live_after_eof')
        self.assertTrue(result['reply'])
        self.assertTrue(result['source_live_after_eof'])

    def test_notice_after_complete_body_preserves_both_original_observations(self):
        result = self.run_child('reply_then_notice')
        self.assertTrue(result['reply'])
        self.assertTrue(result['notice'])
        self.assertFalse(result['raised'])

    def test_notice_during_final_original_guard_is_taken_with_reply_and_error_retained(self):
        result = self.run_child('notice_during_guard')
        self.assertTrue(result['reply'])
        self.assertTrue(result['notice'])
        self.assertFalse(result['raised'])

    def test_malformed_source_body_retains_error_and_original_inputs(self):
        result = self.run_child('malformed')
        self.assertTrue(result['raised'])
        self.assertFalse(result['reply'])

    def test_cancellation_after_body_retains_actual_reply_as_data(self):
        result = self.run_child('post_reply_cancel')
        self.assertTrue(result['raised'])
        self.assertTrue(result['reply'])
        self.assertTrue(result['cancelled'])

    def test_notice_and_operation_cause_survive_a_second_stop_error(self):
        result = self.run_child('notice_close_fault')
        self.assertTrue(result['raised'])
        self.assertTrue(result['notice'])


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--broker':
        try:
            broker_child(sys.argv[2], int(sys.argv[3]))
        except BaseException:
            import traceback
            print(json.dumps({'failure': traceback.format_exc()}), flush=True)
            raise SystemExit(1)
    else:
        unittest.main()
