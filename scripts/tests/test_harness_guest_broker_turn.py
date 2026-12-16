"""Original granted broker thread, actual FIFO/source child, explicit joined custody."""

import copy
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import pickle
import signal
import socket
import subprocess
import sys
import threading
import time
import traceback
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_guest_broker_turn import GuestBrokerTurn
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import response_frame
import harness_private_store as store
from test_harness_guest_broker_call import send
from test_harness_guest_channel_response import drain
from test_harness_guest_exchange import original
from test_harness_guest_exchange_reply import BODY, SOURCE
from test_harness_provider_credentials import frame
from test_harness_worker_control import read
import test_harness_guest_exchange as exchange_fixture


def contains(error, target):
    return error is target or (isinstance(error, BaseExceptionGroup)
        and any(contains(child, target) for child in error.exceptions))


@contextmanager
def original_for_mode(mode, reader):
    with ExitStack() as changes:
        if mode in ('small-response', 'small-response-extra'):
            original_prepare = exchange_fixture.prepare
            def prepare_small_reply(value, **options):
                value['provider']['maximum']['response_bytes'] = len(BODY)
                return original_prepare(value, **options)
            changes.enter_context(patch.object(exchange_fixture, 'prepare', new=prepare_small_reply))
        with original(lifetime_seconds=8, reply_reader=reader) as value:
            yield value


def child(mode, write_fd):
    reader = GuestReplyReader.from_stdio()
    bridge = receiver = source = turn = node = None
    gate_read = gate_write = -1
    peer_errors = []
    try:
        with original_for_mode(mode, reader) as (inputs, parent, peer), ExitStack() as cleanup:
            bridge, receiver = socket.socketpair()

            def finish():
                nonlocal gate_write
                if turn is not None:
                    turn.stop()
                    if mode != 'native-start-unknown':
                        turn.join()
                try:
                    bridge.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                if gate_write >= 0:
                    fd, gate_write = gate_write, -1
                    os.close(fd)
                if source is not None:
                    if source.poll() is None:
                        source.kill()
                    source.communicate()
                if node is not None:
                    node.join(timeout=2)
                    assert not node.is_alive(), 'controlled Node peer not joined'
                if turn is not None and mode != 'native-start-unknown':
                    turn.close()
            cleanup.callback(finish)
            turn = GuestBrokerTurn(inputs, parent, source_bridge=bridge)
            for action in (lambda: copy.copy(turn), lambda: copy.deepcopy(turn),
                           lambda: pickle.dumps(turn),
                           lambda: setattr(turn, '_attempted', False),
                           lambda: turn.__init__(inputs, parent, source_bridge=bridge)):
                try:
                    action()
                except (TypeError, AttributeError):
                    pass
                else:
                    raise AssertionError('original broker custody was copied/reset')
            try:
                GuestBrokerTurn(inputs, parent, source_bridge=parent.channel)
            except store.Refused:
                pass
            else:
                raise AssertionError('aliased control accepted as source bridge')
            assert not parent.cancel.is_set()
            parent.arm_execution(inputs)
            if mode != 'no-grant':
                grant = json.dumps({'protocol': 2, 'kind': 'execute_guest',
                                    'scope_id': inputs.offer.guest.scope_id}).encode()
                peer.sendall(len(grant).to_bytes(4, 'big')+grant)
                assert parent.execution_available.wait(2), 'grant not received'

            active_source = mode in ('normal', 'malformed', 'notice', 'join-error',
                                     'small-response', 'small-response-extra')
            if active_source:
                gate_read, gate_write = os.pipe()
                source = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-c', SOURCE,
                                           str(gate_read), mode], stdin=receiver,
                                          stdout=subprocess.PIPE, stderr=write_fd,
                                          pass_fds=(gate_read,), cwd=ROOT)
                os.close(gate_read)
                gate_read = -1
                receiver.close()
                send(inputs, frame(inputs.profile))

                def node_peer():
                    try:
                        metadata = json.loads(read(peer, int.from_bytes(read(peer, 4), 'big')))
                        assert source.stdout.readline() == b'sources-closed\n'
                        if mode == 'notice':
                            notice = json.dumps({'protocol': 2, 'kind': 'guest_call_notice',
                                'scope_id': metadata['scope_id'], 'sequence': metadata['sequence'],
                                'disposition': 'unknown'}).encode()
                            peer.sendall(len(notice).to_bytes(4, 'big')+notice)
                            assert parent.available.wait(2)
                        os.write(gate_write, b'b')
                        source.communicate(timeout=4)
                        assert source.returncode == 0, 'controlled source failed'
                    except BaseException as error:
                        peer_errors.append(error)
                        peer.close()
                node = threading.Thread(target=node_peer, name='broker-turn-node-peer')
                node.start()
            os.close(write_fd)
            write_fd = -1
            held = [inputs._profile.fd, inputs._certificate.fd, inputs._guest._work.fd,
                    *inputs._guest._fifos.values(), *inputs._guest._images.pass_fds]
            native_start = threading.Thread.start
            startup_error = RuntimeError('controlled error after actual thread start')
            saved_handler = signal.signal(signal.SIGINT, signal.default_int_handler)
            if mode == 'signal-policy':
                signal.signal(signal.SIGINT, signal.SIG_IGN)
            close_entered = threading.Event()
            closer = None
            bootstrap_entered, bootstrap_release = threading.Event(), threading.Event()
            native_bootstrap = turn._thread._bootstrap_inner
            native_started_wait = turn._thread._started.wait

            def delayed_bootstrap():
                bootstrap_entered.set()
                assert bootstrap_release.wait(3)
                native_bootstrap()

            def signal_before_started(*args, **kwargs):
                assert bootstrap_entered.wait(2)
                signal.pthread_kill(parent._thread.ident, signal.SIGINT)
                threading.Event().wait(0.05)
                bootstrap_release.set()
                return native_started_wait(*args, **kwargs)

            def started(thread):
                if thread is turn._thread and mode == 'native-start-unknown':
                    raise startup_error  # controlled failure before any native start
                native_start(thread)
                if thread is turn._thread:
                    if mode == 'start-error':
                        raise startup_error
                    if mode == 'start-sigint':
                        os.kill(os.getpid(), signal.SIGINT)
                    if mode == 'close-race':
                        close_entered.set()
                        assert closing.wait(2)

            if mode == 'close-race':
                closing = threading.Event()
                def close_during_start():
                    assert close_entered.wait(2)
                    closing.set()
                    turn.close()
                closer = threading.Thread(target=close_during_start, name='broker-turn-close-peer')
                closer.start()
            try:
                with patch.object(threading.Thread, 'start', new=started), ExitStack() as starts:
                    if mode == 'start-sigint-window':
                        starts.enter_context(patch.object(turn._thread, '_bootstrap_inner',
                                                         new=delayed_bootstrap))
                        starts.enter_context(patch.object(turn._thread._started, 'wait',
                                                         new=signal_before_started))
                    try:
                        turn.start()
                        start_ok = True
                    except BaseException as error:
                        start_ok = False
                        if mode == 'start-error':
                            assert contains(error, startup_error)
                            assert contains(turn.error, startup_error)
                        elif mode == 'native-start-unknown':
                            assert contains(error, startup_error)
                            assert contains(turn.error, startup_error)
                        elif mode in ('start-sigint', 'start-sigint-window'):
                            assert isinstance(error, KeyboardInterrupt)
                            assert turn._thread.ident is not None, 'native thread lost before startup acknowledgement'
                        elif mode in ('no-grant', 'signal-policy'):
                            assert isinstance(error, store.Refused)
                        else:
                            raise
                if mode == 'native-start-unknown':
                    assert not start_ok and turn._thread.ident is None
                    assert turn.exchange is None
                    try:
                        turn.close()
                    except BaseExceptionGroup:
                        pass
                    else:
                        raise AssertionError('unknown native startup was treated as joined')
                    assert all(os.fstat(fd).st_ino > 0 for fd in held)
                    # The injected function provably never called native start;
                    # only this negative fixture may unwind its untouched inputs.
                    # No production owner flag/permit is reset or forged.
                    print(json.dumps({'start_ok': False, 'joined': False,
                                      'exchange': False, 'error': True}), flush=True)
                    return
                if mode == 'half-stopped-source':
                    bridge.shutdown(socket.SHUT_RD)
                    turn.stop()
                    receiver.settimeout(0.5)
                    assert receiver.recv(1) == b'', 'source write side remained open'
                if mode == 'blocked':
                    turn.stop()  # cancels an actual outstanding FIFO request wait
                first_response = bytearray()
                if mode == 'small-response-extra':
                    expected = response_frame(200, BODY)
                    until = time.monotonic()+2
                    while len(first_response) < len(expected) and time.monotonic() < until:
                        first_response.extend(drain(inputs._guest._fifos['inference.in']))
                        threading.Event().wait(.005)
                    assert first_response == expected
                    send(inputs, frame(inputs.profile))
                    # Let the actual extra request reach its bounded refusal;
                    # join's local stop must not suppress this negative check.
                    turn._thread.join(timeout=2)
                    assert not turn._thread.is_alive()
                turn.join()
                if closer is not None:
                    closer.join(timeout=2)
                    assert not closer.is_alive(), 'concurrent close did not return'
                assert not turn._thread.is_alive()
                assert all(os.fstat(fd).st_ino > 0 for fd in held)
                assert not inputs._closed and not inputs._guest._closed
                assert bridge.fileno() >= 0  # borrowed physical owner survives
                if mode == 'no-grant':
                    assert turn._thread.ident is None and turn.exchange is None
                    assert not parent._execution_taken
                else:
                    assert parent._execution_taken
                if mode == 'signal-policy':
                    assert turn._thread.ident is None
                    assert signal.getsignal(signal.SIGINT) is signal.SIG_IGN
                exchange = turn.exchange
                if mode in ('normal', 'join-error', 'small-response'):
                    assert exchange is not None and exchange.reply is not None, repr(turn.error)
                    assert not exchange.call._closed and not exchange._closed
                    delivery = exchange.call.response_delivery
                    assert delivery is not None, repr(turn.error)
                    delivery.require_original(exchange.call, exchange.reply, inputs.reader)
                    assert turn.error is None, (repr(turn.error), inputs.reader.frames_read,
                                                inputs.reader.responses_written)
                    assert drain(inputs._guest._fifos['inference.in']) == response_frame(200, BODY)
                    inputs.check_preparation()
                if mode == 'malformed':
                    assert turn.error is not None and exchange.reply is None
                    assert not exchange.call._closed
                if mode == 'small-response-extra':
                    assert exchange.reply is not None and exchange.error is None
                    exchange.call.response_delivery.require_original(exchange.call, exchange.reply, inputs.reader)
                    assert isinstance(turn.error, store.Refused)
                    assert str(turn.error) == 'bounded fixed guest refusal required'
                    assert inputs.reader.frames_read == 2 and inputs.reader.responses_written == 1
                    assert not drain(inputs._guest._fifos['inference.in'])
                if mode == 'notice':
                    assert exchange.notice is not None and exchange.notice.disposition == 'unknown'
                    assert not exchange.call._closed
                    assert not drain(inputs._guest._fifos['inference.in'])
                try:
                    turn.start()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('execution receipt/thread was restarted')
                if node is not None:
                    node.join(timeout=2)
                    assert not node.is_alive() and not peer_errors, peer_errors
                if source is not None:
                    assert source.poll() == 0  # actual source reaped before local close
                if mode == 'join-error':
                    join_error = RuntimeError('controlled error after actual join')
                    native_join = GuestBrokerTurn.join
                    def uncertain_join(original_turn):
                        native_join(original_turn)
                        raise join_error
                    with patch.object(GuestBrokerTurn, 'join', new=uncertain_join):
                        try:
                            turn.close()
                        except BaseExceptionGroup as error:
                            assert contains(error, join_error)
                        else:
                            raise AssertionError('unconfirmed join released Call custody')
                    assert not exchange.call._closed
                    assert contains(turn.error, join_error)
                turn.close()
                if exchange is not None:
                    assert exchange.call._closed
                assert all(os.fstat(fd).st_ino > 0 for fd in held)
                print(json.dumps({'start_ok': start_ok, 'joined': True,
                                  'exchange': exchange is not None,
                                  'error': turn.error is not None}), flush=True)
            finally:
                if mode == 'start-sigint-window':
                    bootstrap_release.set()
                    assert native_started_wait(2)
                    turn.join()
                signal.signal(signal.SIGINT, saved_handler)
    finally:
        if write_fd >= 0:
            os.close(write_fd)
        for fd in (gate_read, gate_write):
            if fd >= 0:
                os.close(fd)
        for channel in (bridge, receiver):
            if channel is not None:
                channel.close()
        reader.close()


class GuestBrokerTurnControls(unittest.TestCase):
    def run_child(self, mode):
        read_fd, write_fd = os.pipe()
        process = None
        try:
            process = subprocess.Popen([sys.executable, '-B', __file__, '--child', mode,
                                        str(write_fd)], cwd=ROOT, stdin=subprocess.DEVNULL,
                                       stdout=subprocess.PIPE, stderr=read_fd, pass_fds=(write_fd,))
            os.close(read_fd)
            read_fd = -1
            os.close(write_fd)
            write_fd = -1
            output, _ = process.communicate(timeout=15)
            self.assertEqual(process.returncode, 0, output.decode(errors='replace'))
            return json.loads(output)
        finally:
            for fd in (read_fd, write_fd):
                if fd >= 0:
                    os.close(fd)
            if process is not None:
                if process.poll() is None:
                    process.kill()
                process.communicate()

    def test_actual_grant_source_reply_fifo_and_custody_until_local_close(self):
        self.assertTrue(self.run_child('normal')['exchange'])

    def test_first_valid_reply_does_not_require_room_for_an_unused_denial(self):
        self.assertTrue(self.run_child('small-response')['exchange'])

    def test_extra_request_still_refuses_an_over_bound_denial_without_writing_it(self):
        self.assertTrue(self.run_child('small-response-extra')['exchange'])

    def test_actual_source_refusal_and_terminal_notice_retain_exchange(self):
        for mode in ('malformed', 'notice'):
            with self.subTest(mode=mode):
                self.assertTrue(self.run_child(mode)['exchange'])

    def test_no_original_execution_receipt_starts_no_thread_or_call(self):
        result = self.run_child('no-grant')
        self.assertFalse(result['start_ok'])
        self.assertFalse(result['exchange'])

    def test_actual_pending_request_is_stopped_and_joined_before_close(self):
        for mode in ('blocked', 'half-stopped-source'):
            with self.subTest(mode=mode):
                self.assertTrue(self.run_child(mode)['joined'])

    def test_nonstandard_signal_policy_is_refused_before_thread_creation(self):
        self.assertFalse(self.run_child('signal-policy')['start_ok'])

    def test_actual_started_thread_remains_owned_on_error_and_sigint(self):
        for mode in ('start-error', 'start-sigint', 'start-sigint-window'):
            with self.subTest(mode=mode):
                self.assertFalse(self.run_child(mode)['start_ok'])

    def test_close_racing_actual_start_cannot_leave_a_later_thread(self):
        self.assertTrue(self.run_child('close-race')['joined'])

    def test_join_error_keeps_original_call_until_a_confirmed_join(self):
        self.assertTrue(self.run_child('join-error')['exchange'])

    def test_unknown_native_start_refuses_join_and_local_release(self):
        self.assertFalse(self.run_child('native-start-unknown')['joined'])


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--child':
        try:
            child(sys.argv[2], int(sys.argv[3]))
        except BaseException:
            print(traceback.format_exc(), flush=True)
            raise SystemExit(1)
    else:
        unittest.main()
