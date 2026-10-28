"""Real protected Calls, pipe replies and guest FIFOs; no Node/provider/VM grant."""

from contextlib import closing, ExitStack
import copy
import json
import os
import pickle
from pathlib import Path
import subprocess
import sys
import threading
import time
import traceback
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import response_frame
import harness_guest_channel_response as response
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import prepare, sources
from test_harness_guest_broker_response import BODY, publish_sources, wire
from test_harness_guest_channel import launch
from test_harness_provider_credentials import frame


def drain(fd):
    data = bytearray()
    while True:
        try:
            part = os.read(fd, 65536)
        except BlockingIOError:
            return bytes(data)
        if not part:
            return bytes(data)
        data.extend(part)


def child(mode):
    reader = GuestReplyReader.from_stdio()  # actual fixed slot before threads
    with closing(reader), sources() as (value, _, _, _), ExitStack() as stack:
        configure(value)
        cancel = threading.Event()
        lifetime = 1.5 if mode == 'backpressure' else (8 if mode == 'expired-cut' else 4)
        deadline = time.monotonic() + lifetime
        inputs = stack.enter_context(prepare(value, cancel=cancel.is_set,
                                             reply_reader=reader, deadline=deadline))
        send(inputs, frame(inputs.profile))
        call = stack.enter_context(GuestBrokerCall(inputs, 1))
        publish_sources(call, inputs)
        reply = call.receive_response()
        assert call.response_delivery is None
        channel, guest = inputs._reader, inputs._guest
        output_fd = guest._fifos['inference.in']
        held = [call._staged._work.fd, call._staged._body.fd, call._certificate.fd,
                inputs._profile.fd, guest._work.fd, *guest._fifos.values()]
        copies = [channel._fd, channel._write_fd]
        native_write, native_read = os.write, os.read
        writes = []
        read_thread, read_results, entered = None, [], threading.Event()
        if mode == 'foreign':
            other = stack.enter_context(prepare(value, cancel=threading.Event().is_set,
                                                 deadline=deadline))
            for wrong in (object(), reply.body_for(call), None):
                try:
                    channel.write_response(wrong)
                except store.Refused:
                    pass
                else:
                    raise AssertionError('caller bytes accepted as reply')
            try:
                other._reader.write_response(reply)
            except store.Refused:
                pass
            else:
                raise AssertionError('foreign Session accepted original reply')
            assert not call._response_delivery_attempted and not cancel.is_set()
            assert not channel._closed.is_set() and not other._reader._closed.is_set()
        if mode == 'cancelled':
            cancel.set()
        if mode == 'closed':
            call.close()
            held = held[3:]  # Call's own explicit cleanup has already run
        if mode == 'replaced':
            os.rename('inference.in', 'held.in', src_dir_fd=guest._work.fd,
                      dst_dir_fd=guest._work.fd)
            os.mkfifo('inference.in', 0o600, dir_fd=guest._work.fd)
        if mode == 'backpressure':
            filled = 0
            while True:
                try:
                    filled += native_write(output_fd, b'x'*65536)
                except BlockingIOError:
                    break
            assert filled > 0
        if mode == 'expired-cut':
            # Advance the clock at the consumer boundary, retaining the actual
            # receipt's frozen cut and original root; no counterfeit reply.
            assert call._response_cut is not None and call._response_cut+1 < deadline

        def write(fd, data):
            if fd == channel._write_fd:
                writes.append(len(data))
                if mode == 'partial' and len(writes) == 1:
                    raise BlockingIOError('controlled pre-progress EAGAIN')
                if mode == 'partial' and len(writes) == 2:
                    raise InterruptedError('controlled pre-progress EINTR')
                if mode in ('partial', 'partial-cancel') and len(writes) == (3 if mode == 'partial' else 1):
                    size = native_write(fd, data[:5])
                    if mode == 'partial-cancel':
                        cancel.set()
                    return size
            return native_write(fd, data)

        def read(fd, size):
            data = native_read(fd, size)
            if fd == channel._fd and data == b'ab':
                entered.set()
            return data

        try:
            with patch.object(os, 'write', side_effect=write), \
                    patch.object(os, 'read', side_effect=read), ExitStack() as clocks:
                if mode == 'expired-cut':
                    clocks.enter_context(patch.object(response.time, 'monotonic',
                                                     return_value=call._response_cut+1))
                if mode == 'concurrent':
                    native_write(guest._fifos['inference.out'], b'RBINF1 6\nab')
                    read_thread, read_results = launch(channel)
                    assert entered.wait(2), 'original request reader never entered'
                try:
                    assert channel.write_response(reply) is None  # Existing return contract.
                    accepted = True
                except store.Refused:
                    accepted = False
            count = channel.responses_written
            assert all(os.fstat(fd).st_ino > 0 for fd in held)
            if mode != 'replaced':
                inputs.check()  # metadata only; no renewed work permission
            else:
                assert os.stat('inference.in', dir_fd=guest._work.fd).st_ino > 0
            if mode == 'backpressure':
                output = drain(output_fd)
                assert output == b'x'*filled, 'blocked attempt wrote extra bytes'
            else:
                output = drain(output_fd)
            if accepted:
                assert output == response_frame(200, BODY)
                assert call._response_delivered and count == 1
                delivery = call.response_delivery
                assert type(delivery) is response.GuestResponseDelivery
                delivery.require_original(call, reply, channel)
                for values in ((object(), reply, channel), (call, object(), channel),
                               (call, reply, object())):
                    try: delivery.require_original(*values)
                    except store.Refused: pass
                    else: raise AssertionError('foreign delivery binding accepted')
                for action in (response.GuestResponseDelivery, lambda:copy.copy(delivery),
                               lambda:pickle.dumps(delivery),
                               lambda:setattr(delivery,'_call',None)):
                    try: action()
                    except (TypeError,AttributeError): pass
                    else: raise AssertionError('delivery owner reconstructed or changed')
                assert 'BODY' not in repr(delivery)
                if read_thread is not None:
                    assert read_thread.is_alive(), 'write required the read lock'
                before = len(writes)
                try:
                    with patch.object(os, 'write', side_effect=write):
                        channel.write_response(reply)
                except store.Refused:
                    pass
                else:
                    raise AssertionError('original reply delivery repeated')
                assert len(writes) == before
                assert call.response_delivery is delivery
                call.close()
                delivery.require_original(call, reply, channel)  # Historical data only.
            else:
                assert not call._response_delivered and count == 0
                assert call.response_delivery is None
                assert cancel.is_set() and channel._closed.is_set()
                for fd in copies:
                    try:
                        os.fstat(fd)
                    except OSError:
                        pass
                    else:
                        raise AssertionError('failed delivery retained owned FIFO copy')
                if mode == 'partial-cancel':
                    assert output == response_frame(200, BODY)[:5]
                elif mode != 'backpressure':
                    assert not output
                before = len(writes)
                try:
                    with patch.object(os, 'write', side_effect=write):
                        channel.write_response(reply)
                except store.Refused:
                    pass
                else:
                    raise AssertionError('failed delivery was replayed')
                assert len(writes) == before
            result = {'accepted': accepted, 'writes': len(writes), 'count': count,
                      'attempted': call._response_delivery_attempted,
                      'held': True, 'cancelled': cancel.is_set()}
        finally:
            channel.close()
            if read_thread is not None:
                read_thread.join(timeout=2)
                assert not read_thread.is_alive(), 'original read did not stop'
                assert len(read_results) == 1 and isinstance(read_results[0], store.Refused)
        print(json.dumps(result), flush=True)


class GuestChannelResponseControls(unittest.TestCase):
    def run_child(self, mode):
        read_fd, write_fd = os.pipe()
        process = None
        try:
            process = subprocess.Popen([sys.executable, '-B', __file__, '--child', mode],
                                       cwd=ROOT, stdin=subprocess.DEVNULL,
                                       stdout=subprocess.PIPE, stderr=read_fd)
            os.close(read_fd)
            read_fd = -1
            payload = wire()
            self.assertEqual(os.write(write_fd, payload), len(payload))
            os.close(write_fd)
            write_fd = -1
            output, _ = process.communicate(timeout=10)
            self.assertEqual(process.returncode, 0, output.decode(errors='replace'))
            return json.loads(output)
        finally:
            if read_fd >= 0:
                os.close(read_fd)
            if write_fd >= 0:
                os.close(write_fd)
            if process is not None:
                if process.poll() is None:
                    process.kill()
                process.communicate()

    def test_actual_original_reply_exact_frame_once_and_foreign_refusal(self):
        for mode in ('normal', 'foreign', 'partial'):
            with self.subTest(mode=mode):
                result = self.run_child(mode)
                self.assertTrue(result['accepted'])
                self.assertEqual(result['count'], 1)
                self.assertTrue(result['held'])

    def test_expired_cancelled_closed_and_replaced_sources_do_no_write(self):
        for mode in ('expired-cut', 'cancelled', 'closed', 'replaced'):
            with self.subTest(mode=mode):
                result = self.run_child(mode)
                self.assertFalse(result['accepted'])
                self.assertTrue(result['attempted'])
                self.assertEqual(result['writes'], 0)

    def test_original_cancel_after_partial_write_prevents_replay(self):
        result = self.run_child('partial-cancel')
        self.assertFalse(result['accepted'])
        self.assertEqual(result['writes'], 1)

    def test_actual_full_fifo_stops_at_original_deadline(self):
        result = self.run_child('backpressure')
        self.assertFalse(result['accepted'])
        self.assertEqual(result['writes'], 0)

    def test_original_request_wait_does_not_block_response_or_close(self):
        self.assertTrue(self.run_child('concurrent')['accepted'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        try:
            child(sys.argv[2])
        except BaseException:
            print(traceback.format_exc(), flush=True)
            raise SystemExit(1)
    else:
        unittest.main()
