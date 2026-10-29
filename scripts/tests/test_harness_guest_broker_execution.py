"""Controlled VM/work clock, actual source/pipe/FIFO ordering; no elapsed-time proof."""

import copy
from contextlib import ExitStack
import inspect
import io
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
from harness_guest_broker_execution import GuestBrokerExecution
from harness_guest_broker_turn import GuestBrokerTurn, MAX_REFUSAL_FRAMES
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import response_frame
import harness_guest_session as guest_session
import harness_guest_channel_response as response
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_guest_broker_call import send
from test_harness_guest_exchange import original
from test_harness_guest_exchange_reply import BODY, SOURCE
from test_harness_guest_execution import report
from test_harness_provider_credentials import frame
from test_harness_worker_control import read

REAL_MONOTONIC = time.monotonic


def child(mode, write_fd):
    # Functional custody/order is independent of host scheduling. Only this
    # isolated fixture's work clock is synthetic. Event/subprocess timeouts and
    # the I/O loops below retain their independent real clocks; actual fixed
    # source/guest deadline qualification lives in the dedicated native controls.
    with patch.object(time, 'monotonic', return_value=REAL_MONOTONIC()):
        _child(mode, write_fd)


def _child(mode, write_fd):
    reader = GuestReplyReader.from_stdio()
    bridge = receiver = source = node = execution = None
    gate_read = gate_write = -1
    source_alive, release_source = threading.Event(), threading.Event()
    saved_trace = sys.gettrace()
    saved_handler = signal.signal(signal.SIGINT, signal.default_int_handler)
    try:
        with original(reply_reader=reader) as (inputs, parent, peer), ExitStack() as cleanup:
            bridge, receiver = socket.socketpair()

            def finish():
                nonlocal gate_write
                sys.settrace(saved_trace)
                release_source.set()
                if execution is not None:
                    execution.turn.stop()
                    execution.turn.join()
                if gate_write >= 0:
                    fd, gate_write = gate_write, -1
                    os.close(fd)
                if source is not None and source.poll() is None:
                    source.kill()
                if node is not None:
                    node.join(timeout=2)
                    assert not node.is_alive()
                if source is not None:
                    source.communicate()
                if execution is not None:
                    execution.close()
            cleanup.callback(finish)
            execution = GuestBrokerExecution(inputs, parent, source_bridge=bridge)
            for wrong in (object(), execution):
                try:
                    inputs._guest._execute_for_broker(wrong)
                except store.Refused:
                    pass
                else:
                    raise AssertionError('unstarted/foreign owner executed VM')
            assert not inputs._guest._used
            for action in (lambda: copy.copy(execution), lambda: copy.deepcopy(execution),
                           lambda: pickle.dumps(execution),
                           lambda: setattr(execution, '_attempted', False)):
                try:
                    action()
                except (TypeError, AttributeError):
                    pass
                else:
                    raise AssertionError('original execution owner escaped')
            parent.arm_execution(inputs)
            if mode != 'no-grant':
                payload = json.dumps({'protocol': 2, 'kind': 'execute_guest',
                                      'scope_id': inputs.offer.guest.scope_id}).encode()
                peer.sendall(len(payload).to_bytes(4, 'big')+payload)
                assert parent.execution_available.wait(2)
                gate_read, gate_write = os.pipe()
                source_mode = 'live_after_eof' if mode == 'live-source' else 'normal'
                source = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-c', SOURCE,
                    str(gate_read), source_mode], stdin=receiver, stdout=subprocess.PIPE,
                    stderr=write_fd, pass_fds=(gate_read,), cwd=ROOT)
                os.close(gate_read)
                gate_read = -1
                receiver.close()
            os.close(write_fd)
            write_fd = -1
            peer_errors, observations, reaped = [], [], []
            join_finished = threading.Event()
            release_final_guard = threading.Event()
            partial_frame_read = threading.Event()
            refusal_wait_entered = threading.Event()
            native_join = GuestBrokerTurn.join
            native_write, native_read = os.write, os.read
            native_select = response.selectors.DefaultSelector.select

            def joined(turn):
                release_final_guard.set()
                native_join(turn)
                join_finished.set()

            def written(fd, data):
                size = native_write(fd, data)
                if mode == 'final-guard' and fd == inputs._reader._write_fd:
                    assert release_final_guard.wait(2), 'successful VM cancelled before reply guard joined'
                return size

            def observed_read(fd, maximum):
                data = native_read(fd, maximum)
                if mode == 'exhausted-partial' and fd == inputs._reader._fd and data == b'ab':
                    partial_frame_read.set()
                return data

            def selected(selector, timeout=None):
                if (mode == 'exhausted-cancel' and inputs._reader.frames_read == 2
                        and any(key.fd == inputs._reader._write_fd
                                for key in selector.get_map().values())):
                    refusal_wait_entered.set()
                return native_select(selector, timeout)

            def node_peer():
                try:
                    metadata = json.loads(read(peer, int.from_bytes(read(peer, 4), 'big')))
                    assert metadata['kind'] == 'guest_call'
                    assert source.stdout.readline() == b'sources-closed\n'
                    os.write(gate_write, b'b')
                    if mode == 'live-source':
                        assert source.stdout.readline() == b'writer-closed-still-live\n'
                        source_alive.set()
                        assert release_source.wait(2)
                        os.write(gate_write, b'x')
                    source.communicate(timeout=4)
                    assert source.returncode == 0
                except BaseException as error:
                    peer_errors.append(error)
                    peer.close()
            if source is not None:
                node = threading.Thread(target=node_peer, name='broker-vm-node-peer')
                node.start()

            class Child:
                returncode = None
                stdout, stderr = io.BytesIO(), io.BytesIO()
            pending_child = Child()
            pending = monitor.CleanupPending(pending_child, {'outcome': 'cleanup_unknown'})
            producer_error = RuntimeError('controlled VM producer failure')
            original_guest = inputs._guest
            outer_fds = [inputs._profile.fd, inputs._certificate.fd]
            guest_fds = [original_guest._work.fd, *original_guest._fifos.values(),
                         *original_guest._images.pass_fds]

            def producer(qemu, images, work, port, **options):
                assert (qemu, images, work) == (original_guest._qemu, original_guest._images,
                                               original_guest._work)
                assert port == inputs.offer.guest.port
                assert options['deadline'] == parent.deadline
                assert options['cancel']._callback is original_guest._cancel
                assert parent._execution_taken
                try:
                    execution.close()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('running execution released caller custody')
                assert not parent.cancel.is_set()
                send(inputs, frame(inputs._profile))
                expected, body = response_frame(200, BODY), bytearray()
                reply_cut = REAL_MONOTONIC()+2
                while len(body) < len(expected) and REAL_MONOTONIC() < reply_cut:
                    try:
                        part = os.read(original_guest._fifos['inference.in'], len(expected)-len(body))
                    except BlockingIOError:
                        time.sleep(0.01)
                    else:
                        body.extend(part)
                assert body == expected, 'VM peer did not receive original reply'
                if mode in ('exhausted', 'exhausted-limit'):
                    expected = response_frame(403, b'{"error":"call budget exhausted"}')
                    frames = ((frame(inputs._profile), b'{}') if mode == 'exhausted'
                              else (b'{}',)*MAX_REFUSAL_FRAMES)
                    for data in frames:
                        send(inputs, data)
                        refused, cut = bytearray(), REAL_MONOTONIC()+0.5
                        while len(refused) < len(expected) and REAL_MONOTONIC() < cut:
                            try:
                                refused.extend(os.read(original_guest._fifos['inference.in'],
                                                       len(expected)-len(refused)))
                            except BlockingIOError:
                                time.sleep(0.005)
                        assert refused == expected, 'post-call guest frame never received fixed refusal'
                    assert execution.turn.exchange.call._sequence == 1
                    if mode == 'exhausted':
                        # Exercise the next actual read borrow before returning.
                        # Counter properties take that same lock; inspect them
                        # only after run() has joined the original broker.
                        for _ in range(200):
                            if inputs._reader._reader_thread is not None:
                                break
                            threading.Event().wait(.005)
                        else:
                            raise AssertionError('next refusal read borrow never began')
                if mode == 'exhausted-partial':
                    os.write(original_guest._fifos['inference.out'], b'RBINF1 6\nab')
                    assert partial_frame_read.wait(2), 'partial denial frame never consumed'
                if mode == 'exhausted-cancel':
                    output_fd = original_guest._fifos['inference.in']
                    filled = 0
                    while True:
                        try:
                            filled += native_write(output_fd, b'x'*65536)
                        except BlockingIOError:
                            break
                    assert filled > 0
                    send(inputs, b'{}')
                    # The fixed denial waits on a real full FIFO, then original
                    # cancellation must wake it without publishing another Call.
                    assert refusal_wait_entered.wait(2), 'fixed denial never reached full FIFO wait'
                    parent.cancel.set()
                    assert execution.turn._thread is not threading.current_thread()
                    execution.turn._thread.join(timeout=2)
                    assert not execution.turn._thread.is_alive()
                    assert inputs._reader.responses_written == 1
                    observations.append(True)
                    raise producer_error
                if mode in ('exhausted-malformed', 'exhausted-limit'):
                    if mode == 'exhausted-malformed':
                        os.write(original_guest._fifos['inference.out'], b'RBINF1 0\n')
                    assert parent.cancel.wait(2), 'invalid or excess denial input did not stop work'
                    observations.append(True)
                    raise producer_error
                assert not original_guest._closed
                assert all(os.fstat(fd).st_ino > 0 for fd in guest_fds+outer_fds)
                observations.append(True)
                if mode in ('pending', 'pending-interrupt'):
                    raise pending
                if mode == 'producer-error':
                    raise producer_error
                return b'{"provider_usage":999,"outer_outcome":"success"}', b'', report(original_guest)

            def reap(child):
                assert child is pending_child
                assert join_finished.is_set(), 'VM cleanup preceded original broker join'
                assert not execution.turn._thread.is_alive()
                assert execution.turn.exchange is not None
                assert not execution.turn.exchange.call._closed
                assert not original_guest._qemu.closed
                assert all(os.fstat(fd).st_ino > 0 for fd in guest_fds+outer_fds)
                child.returncode = -15
                reaped.append(True)

            if mode == 'pending-interrupt':
                lines, start = inspect.getsourcelines(GuestBrokerExecution.run)
                target = start+next(index for index, line in enumerate(lines)
                    if "object.__setattr__(self, '_vm_error', error)" in line)
                def trace(frame, event, _):
                    if (frame.f_code is GuestBrokerExecution.run.__code__
                            and event == 'line' and frame.f_lineno == target):
                        sys.settrace(None)
                        os.kill(os.getpid(), signal.SIGINT)
                        threading.Event().wait(0.05)
                    return trace
                sys.settrace(trace)
            with patch.object(guest_session.vm, 'run', side_effect=producer) as run, \
                    patch.object(runtime, 'kill_and_reap', side_effect=reap), \
                    patch.object(os, 'read', side_effect=observed_read), \
                    patch.object(response.selectors.DefaultSelector, 'select', new=selected), \
                    patch.object(response.os, 'write', side_effect=written), \
                    patch.object(GuestBrokerTurn, 'join', new=joined):
                try:
                    result = execution.run()
                    raised = None
                except BaseException as error:
                    raised, result = error, None
            sys.settrace(saved_trace)
            assert join_finished.is_set()
            assert not execution.turn._thread.is_alive()
            if mode in ('exhausted', 'exhausted-limit'):
                expected_count = 3 if mode == 'exhausted' else 1+MAX_REFUSAL_FRAMES
                assert inputs._reader.frames_read == expected_count
                assert inputs._reader.responses_written == expected_count
            assert original_guest._closed and original_guest._qemu.closed
            assert not inputs._closed
            assert all(os.fstat(fd).st_ino > 0 for fd in outer_fds)
            for fd in guest_fds:
                try:
                    os.fstat(fd)
                except OSError:
                    pass
                else:
                    raise AssertionError('original guest input remained open after cleanup')
            exchange = execution.turn.exchange
            if exchange is not None:
                assert not exchange.call._closed  # retained until actual source wait
            if mode in ('normal', 'final-guard', 'live-source', 'exhausted', 'exhausted-partial'):
                if raised is not None:
                    print(''.join(traceback.format_exception(raised)), flush=True)
                assert raised is None and result is execution.result, (execution.errors, peer_errors)
                assert result.data()['provider_usage'] is None
                assert result.data()['outer_outcome'] is None
                assert execution.vm_error is None and not execution.errors
            elif mode == 'no-grant':
                assert raised is not None and result is None
                assert execution.result is None and exchange is None
                run.assert_not_called()
            else:
                assert raised is not None and execution.result is None
                assert observations == [True], (execution.errors, peer_errors)
                if mode.startswith('pending'):
                    assert reaped == [True], 'original pending VM child lost before cleanup'
                    assert execution.vm_error is pending
                    assert pending_child.stdout.closed and pending_child.stderr.closed
                else:
                    assert execution.vm_error is producer_error
            try:
                execution.run()
            except store.Refused:
                pass
            else:
                raise AssertionError('original VM execution repeated')
            if mode == 'live-source':
                assert source_alive.wait(2) and source.poll() is None
                assert not execution.turn.exchange.call._closed
                original_call = execution.turn.exchange.call
                for fd in (original_call._staged._work.fd, original_call._staged._body.fd,
                           original_call._certificate.fd):
                    assert os.fstat(fd).st_ino > 0
                release_source.set()
            if node is not None:
                node.join(timeout=2)
                assert not node.is_alive() and not peer_errors, peer_errors
            if source is not None:
                assert source.poll() == 0
            execution.close()
            if exchange is not None:
                assert exchange.call._closed
            assert all(os.fstat(fd).st_ino > 0 for fd in outer_fds)
            print(json.dumps({'ran': len(observations), 'reaped': len(reaped),
                              'raised': raised is not None}), flush=True)
    finally:
        sys.settrace(saved_trace)
        signal.signal(signal.SIGINT, saved_handler)
        if write_fd >= 0:
            os.close(write_fd)
        for fd in (gate_read, gate_write):
            if fd >= 0:
                os.close(fd)
        for channel in (bridge, receiver):
            if channel is not None:
                channel.close()
        reader.close()


class GuestBrokerExecutionControls(unittest.TestCase):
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
            output, _ = process.communicate(timeout=10)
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

    def test_original_vm_reply_then_join_before_guest_close_and_no_console_authority(self):
        self.assertEqual(self.run_child('normal')['ran'], 1)

    def test_no_original_grant_executes_no_vm(self):
        self.assertEqual(self.run_child('no-grant')['ran'], 0)

    def test_further_actual_fifo_frames_receive_fixed_denials_without_another_call(self):
        self.assertFalse(self.run_child('exhausted')['raised'])

    def test_actual_vm_return_joins_a_partially_read_denial_frame_without_cancelling_reply(self):
        self.assertFalse(self.run_child('exhausted-partial')['raised'])

    def test_malformed_framing_and_refusal_count_limit_stop_original_work(self):
        for mode in ('exhausted-malformed', 'exhausted-limit'):
            with self.subTest(mode=mode):
                self.assertTrue(self.run_child(mode)['raised'])

    def test_original_cancellation_stops_post_call_io_on_a_full_actual_fifo(self):
        self.assertTrue(self.run_child('exhausted-cancel')['raised'])

    def test_reaped_vm_may_consume_body_before_reply_final_guard_without_false_cancel(self):
        self.assertFalse(self.run_child('final-guard')['raised'])

    def test_reply_eof_and_vm_return_keep_call_while_source_process_remains_live(self):
        self.assertFalse(self.run_child('live-source')['raised'])

    def test_original_producer_error_and_pending_child_keep_joined_input_custody(self):
        for mode in ('producer-error', 'pending'):
            with self.subTest(mode=mode):
                self.assertTrue(self.run_child(mode)['raised'])

    def test_actual_sigint_while_capturing_pending_vm_error_cannot_lose_child(self):
        self.assertEqual(self.run_child('pending-interrupt')['reaped'], 1)


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--child':
        try:
            child(sys.argv[2], int(sys.argv[3]))
        except BaseException:
            print(traceback.format_exc(), flush=True)
            raise SystemExit(1)
    else:
        unittest.main()
