"""Actual ordered original FIFO/slot/reply custody; no VM/Node/provider proof."""
import array
from contextlib import contextmanager, ExitStack
import hashlib
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
from harness_guest_input_capsule import GuestInputReceiver
from harness_inference_broker import response_frame
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_lifecycle_wire import parse_lifecycle_frame
import harness_mailbox_producer_inputs as inputs
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_mailbox_input_wire as input_wire
import harness_mailbox_source_messages as messages
import harness_private_store as store
from harness_serial_startup import BOOTSTRAP
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_provider import body, frame as request_frame
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_serial_broker_worker import exact
from test_harness_serial_startup import live


@contextmanager
def roles(capacity):
    """Create and retain every bootstrap/slot endpoint before any thread starts."""
    prepare_native_image_baseline()
    with ExitStack() as held:
        sender, bootstrap = socket.socketpair()
        held.enter_context(sender); held.enter_context(bootstrap)
        def pipe():
            read, write = os.pipe()
            os.set_blocking(read, False); os.set_blocking(write, False)
            return (held.enter_context(os.fdopen(read, 'rb', buffering=0)),
                    held.enter_context(os.fdopen(write, 'wb', buffering=0)))
        incoming, node_write = pipe()
        node_read, outgoing = pipe()
        bridges, peers, replies, writers = [], [], [], []
        for _ in range(capacity):
            bridge, peer = socket.socketpair()
            held.enter_context(bridge); held.enter_context(peer)
            bridge.setblocking(False)
            reply, writer = pipe()
            bridges.append(bridge); peers.append(peer); replies.append(reply); writers.append(writer)
        rights = [incoming.fileno(), outgoing.fileno()]
        for bridge, reply in zip(bridges, replies, strict=True):
            rights.extend((bridge.fileno(), reply.fileno()))
        packet = BOOTSTRAP + bytes((capacity,))
        assert sender.sendmsg([packet], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                         array.array('i', rights))]) == len(packet)
        sender.shutdown(socket.SHUT_WR)
        incoming.close(); outgoing.close()
        for bridge, reply in zip(bridges, replies, strict=True):
            bridge.close(); reply.close()
        yield bootstrap, node_write, node_read, peers, writers


def write_all(fd, data, cut):
    remaining = memoryview(data)
    while remaining:
        assert time.monotonic() < cut
        assert select.select([], [fd], [], max(0, cut-time.monotonic()))[1]
        try:
            count = os.write(fd, remaining)
        except (BlockingIOError, InterruptedError):
            continue
        assert count > 0
        remaining = remaining[count:]


def run_case(case):
    capacity = 8 if case == 'eight' else 3 if case == 'foreign-delivery' else 2
    saved = os.dup(0)
    startup = source = sender = reader = None
    release = threading.Event()
    errors, read_errors = [], []
    try:
        with roles(capacity) as (bootstrap, node_write, node_read, peers, writers), \
                tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-ordered-') as temporary:
            parent = Path(temporary)
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            baseline = live()
            for writer in writers:
                baseline.pop(writer.fileno())  # These actual peers must close for reply EOF.
            startup = MailboxStartup.from_stdio()
            settings = preparation()
            settings['startup_lifetime_ms'] = 5000 if case == 'cut' else 30000
            relative = parent.relative_to(ROOT).as_posix()
            for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                              ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
                settings[key] = relative+'/'+name
            original_data = sample()
            original_data['command']['input'].update(body='same original\r\ninput', message_id='input', reply_to='prior')
            original_data['command']['root']['root_message_id'] = 'root'
            original = encode(original_data)
            cut = startup.startup_started + settings['startup_lifetime_ms']/1000
            prepared = frame(settings) + b''.join(input_wire.input_frames(settings['scope_id'], original))
            def prepare_parent():
                try:
                    assert exact(node_read, len(CLOCK_STARTED), cut) == CLOCK_STARTED
                    write_all(node_write.fileno(), prepared, cut)
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    assert json.loads(exact(node_read, size, cut))['kind'] == 'guest_mailbox_ready'
                    write_all(node_write.fileno(), execution_frame({'protocol': 5, 'kind': 'guest_mailbox_execute',
                        'scope_id': settings['scope_id'], 'input_sha256': hashlib.sha256(original).hexdigest()}), cut)
                except BaseException as error:
                    errors.append(error)
            with controlled(startup, parent, 'original'):
                sender = threading.Thread(target=prepare_parent); sender.start()
                startup.announce_clock(); startup.receive_input()
                source = MailboxProfileSources.from_startup(startup).prepare_work()
                startup.announce_readiness(); startup.receive_execution()
                sender.join(2); assert not sender.is_alive() and not errors, errors
                state, calls, request_bytes, replies = source._state, [], [], []
                producer = source.prepare_producer_inputs()
                count = capacity if case in ('two', 'eight') else 2 if case == 'foreign-delivery' else 1
                for index in range(count):
                    value = body(original); value['max_output_tokens'] = 200+index
                    raw = request_frame(value)
                    write_all(state.vm._fifos[1][1], b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw, cut)
                    assert producer.read_request() == raw
                    staged = producer.prepare_request(); call = staged.prepare_call()
                    assert call._source_slot is startup._root._slots[index]
                    assert call.data.sequence == index+1 and call._deadline == startup.deadline == producer.deadline
                    call.publish()
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    assert json.loads(exact(node_read, size, cut)) == json.loads(call.offer_frame()[4:])
                    call.export_inputs()
                    # Bootstrap/control threads are joined before this actual lease import.
                    receiver = GuestInputReceiver(peers[index], deadline=cut)
                    capsule = receiver.receive()
                    try:
                        capsule.check()
                        assert capsule.sequence == index+1 and len(capsule._fds) == 8
                        assert os.pread(capsule._fds[1], len(staged.canonical_data)+1, 0) == staged.canonical_data
                    finally:
                        capsule.close()
                    with unittest.TestCase().assertRaises(store.Refused):
                        call.prepare_next_inputs()  # Publication/export alone is insufficient.
                    assert len(state.producers) == index+1 and not state.stop.is_set()
                    reply_body = b'exact original reply '+bytes((index,))
                    packet = messages.response_frame({'protocol': 5, 'kind': messages.RESPONSE,
                        'call': json.loads(call.offer_frame()[4:]), 'response_bytes': len(reply_body),
                        'response_sha256': hashlib.sha256(reply_body).hexdigest()}) + reply_body
                    write_all(writers[index].fileno(), packet, cut); writers[index].close()
                    reply = call.receive_response()
                    with unittest.TestCase().assertRaises(store.Refused):
                        call.prepare_next_inputs()  # A received reply has not been delivered.
                    delivery = call.deliver_response(); delivery.require_original(call, reply)
                    expected = response_frame(200, reply_body)
                    assert os.read(state.vm._fifos[0][1], len(expected)+1) == expected
                    calls.append(call); request_bytes.append(staged.canonical_data); replies.append(reply)
                    for prior, prior_reply in zip(calls, replies, strict=True):
                        assert prior.retained_response() is prior_reply
                        prior.response_delivery.require_original(prior, prior_reply)
                    if index+1 < count:
                        producer = call.prepare_next_inputs()
                        assert producer._previous is call and state.producers[index+1] is producer
                        with unittest.TestCase().assertRaises(store.Refused):
                            call.prepare_next_inputs()
                for prior in calls: prior.check_preparation()
                assert len(set(request_bytes)) == count
                assert len({call.data.work for call in calls}) == count
                assert source.retained_producer_inputs() is state.producers[0]
                assert state.producers[0].retained_request().retained_call() is calls[0]
                last = calls[-1]
                if case in ('two', 'eight'):
                    with unittest.TestCase().assertRaises(store.Refused): last.prepare_next_inputs()
                    for extra in (1, last.data, last.response_delivery):
                        with unittest.TestCase().assertRaises(TypeError): last.prepare_next_inputs(extra)
                    publication = source.publish_lifecycle()
                    prefix = exact(node_read, 4, cut)
                    size = int.from_bytes(prefix, 'big')
                    assert 0 < size <= input_wire.MAX_FRAME_BYTES
                    snapshot = parse_lifecycle_frame(startup.offer.scope_id,
                                                     prefix + exact(node_read, size, cut))
                    assert publication.published and publication.retired
                    assert publication.snapshot == snapshot and snapshot.source_sequence == count
                    with unittest.TestCase().assertRaises(store.Refused):
                        source.publish_lifecycle()
                elif case == 'failed-next':
                    failure = OSError('controlled next original reader acquisition failure')
                    with patch.object(inputs.io, 'FileIO', side_effect=failure):
                        with unittest.TestCase().assertRaises(OSError) as caught: last.prepare_next_inputs()
                        assert caught.exception is failure
                    assert len(state.producers) == 2 and state.producers[-1]._previous is last
                    assert state.producers[-1]._primary is source.private_causes[0] is failure
                    with unittest.TestCase().assertRaises(store.Refused): last.prepare_next_inputs()
                    assert len(state.producers) == 2 and state.stop.is_set()
                elif case in ('canceled-read', 'prior-close', 'prior-request', 'prior-call', 'prior-export'):
                    producer = last.prepare_next_inputs()
                    entered = threading.Event()
                    native_select = inputs.broker.select.select
                    def paused(reading, writing, exceptional, timeout=None):
                        if producer._reader in reading:
                            entered.set(); assert release.wait(2)
                            timeout = 0
                        return native_select(reading, writing, exceptional, timeout)
                    def read():
                        try: producer.read_request()
                        except BaseException as error: read_errors.append(error)
                    pins = live()
                    with patch.object(inputs.broker.select, 'select', side_effect=paused):
                        reader = threading.Thread(target=read); reader.start(); assert entered.wait(2)
                        with unittest.TestCase().assertRaises(inputs.MailboxProducerReadPending) as pending:
                            if case == 'prior-close': state.producers[0].close()
                            elif case == 'prior-request': last._staged.close()
                            elif case == 'prior-call': last.close()
                            elif case == 'prior-export': last.retained_input_export().close()
                            else: source.close()
                        assert pending.exception.owner is producer and not state.finished
                        assert not state.producers[0]._closed and not state.vm._closed
                        assert all((os.fstat(fd).st_dev, os.fstat(fd).st_ino) == pin[:2] for fd, pin in pins.items())
                        with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): startup.finish()
                        release.set(); reader.join(2); assert not reader.is_alive()
                    assert len(read_errors) == 1 and isinstance(read_errors[0], inputs.broker.Refused)
                    pending.exception.finish_cleanup()
                    assert last.retained_response() is replies[0]
                elif case == 'foreign-delivery':
                    actual = last._response_delivery
                    object.__setattr__(last, '_response_delivery', calls[0].response_delivery)
                    try:
                        with unittest.TestCase().assertRaises(store.Refused): last.prepare_next_inputs()
                        assert len(state.producers) == 2 and not state.stop.is_set()
                    finally:
                        object.__setattr__(last, '_response_delivery', actual)
                    producer = last.prepare_next_inputs(); assert len(state.producers) == 3
                elif case == 'current-refusal':
                    path = ROOT/last.data.work/'request.json'
                    path.rename(path.with_name('original-request.json'))
                    path.write_bytes(request_bytes[-1]); path.chmod(0o600)
                    with unittest.TestCase().assertRaises(store.Refused): last.prepare_next_inputs()
                    assert len(state.producers) == 1
                elif case == 'cut':
                    time.sleep(max(0, startup.deadline-time.monotonic())+.01)
                    with unittest.TestCase().assertRaises(store.Refused): last.prepare_next_inputs()
                    assert len(state.producers) == 1 and last._deadline == cut
                else:
                    raise AssertionError(case)
                source.close(); startup.finish()
                for writer in writers: writer.close()
                assert state.finished and all(owner._finished for owner in state.producers)
                assert live() == baseline
                return {'case': case, 'calls': count, 'retained_requests': len(state.producers),
                        'leftovers': 0, 'all_threads_joined': True, 'node_vm_provider_proof': False}
    finally:
        if source is not None: source._state.stop.set()
        release.set()
        for thread in (sender, reader):
            if thread is not None:
                thread.join(2)
                assert not thread.is_alive()
        if source is not None: source.close()
        if startup is not None: startup.finish()
        os.dup2(saved, 0); os.close(saved)


class OrderedMailboxControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-ordered-lookup-') as lookup:
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+lookup,
                                     __file__, '--child', case], cwd=ROOT, capture_output=True, timeout=50)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        row = json.loads(result.stdout)
        self.assertEqual(row['leftovers'], 0)
        self.assertTrue(row['all_threads_joined'])
        print(result.stdout.decode().strip())
    def test_two_distinct_original_requests_and_retained_predecessor(self): self.child('two')
    def test_actual_eight_slot_capacity_and_no_ninth_factory(self): self.child('eight')
    def test_failed_next_factory_remains_owned_and_cannot_reset(self): self.child('failed-next')
    def test_canceled_next_read_keeps_all_predecessor_files_until_return(self): self.child('canceled-read')
    def test_closing_a_predecessor_keeps_the_active_next_request_owned(self): self.child('prior-close')
    def test_closing_predecessor_staging_preserves_the_next_reader(self): self.child('prior-request')
    def test_closing_predecessor_call_preserves_the_next_reader(self): self.child('prior-call')
    def test_closing_predecessor_export_preserves_the_next_reader(self): self.child('prior-export')
    def test_another_actual_delivery_cannot_select_a_new_request(self): self.child('foreign-delivery')
    def test_current_staged_file_refusal_precedes_next_claim(self): self.child('current-refusal')
    def test_next_request_cannot_renew_the_original_cut(self): self.child('cut')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
