"""Original ordered controller with diagnostic native guest and private peers."""
import hashlib
import io
import json
import os
from pathlib import Path
import select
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
import harness_mailbox_first_call as flow
import harness_mailbox_coordinator as coordinator
from harness_data_control import FixedDataControl
from harness_mailbox_answer_wire import decode_answer_frames
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_lifecycle_wire import parse_lifecycle_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_mailbox_input_wire as input_wire
import harness_monitored_worker as monitor
import harness_owned_child as owned
import harness_private_store as store
from probe_harness_prepared_guest import _ThreadCustody, _finish_threads
from test_harness_guest_task_answer import console, events
from test_harness_mailbox_first_call import NATIVE_POPEN, RESPONSE, join_peer
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_ordered_calls import roles, write_all
from test_harness_mailbox_producer_execution import VERSION
from test_harness_mailbox_provider import body, frame as request_frame
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_monitored_worker import FixtureMetric
from test_harness_serial_broker_worker import exact
from test_harness_serial_startup import live

GUEST = '''import os,select,sys,time
cut,count,delayed,extra=float(sys.argv[1]),int(sys.argv[2]),sys.argv[3]=='yes',sys.argv[4]=='yes'
def write(fd,data):
 while data:
  assert time.monotonic()<cut
  if not select.select([],[fd],[],.02)[1]:continue
  try:n=os.write(fd,data[:65536])
  except (BlockingIOError,InterruptedError):continue
  assert n>0;data=data[n:]
def read(fd,size):
 data=bytearray()
 while len(data)<size:
  assert time.monotonic()<cut
  if not select.select([fd],[],[],.02)[0]:continue
  try:part=os.read(fd,size-len(data))
  except (BlockingIOError,InterruptedError):continue
  assert part;data.extend(part)
 return bytes(data)
out=os.open('inference.out',os.O_RDWR|os.O_NONBLOCK)
incoming=os.open('inference.in',os.O_RDWR|os.O_NONBLOCK)
try:
 for index in range(count):
  request=open('controlled.request-'+str(index),'rb').read()
  write(out,b'RBINF1 '+str(len(request)).encode()+b'\\n'+request)
  header=b''
  while not header.endswith(b'\\n'):
   header+=read(incoming,1);assert len(header)<40
  tag,status,size=header.strip().split(b' ')
  assert tag==b'RBOUT1' and status==b'200'
  assert read(incoming,int(size))==open('controlled.response','rb').read()
  if delayed and index==0:
   open('between-marker','wb').close()
   while not os.path.exists('release-marker'):
    assert time.monotonic()<cut;time.sleep(.01)
 if extra:
  request=open('controlled.request-0','rb').read()
  write(out,b'RBINF1 '+str(len(request)).encode()+b'\\n'+request)
 sys.stdout.buffer.write(open('controlled.console','rb').read())
finally:os.close(incoming);os.close(out)
'''


def run_case(case):
    coordinated = case.startswith('coordinator-')
    case = case.removeprefix('coordinator-')
    terminal_output = coordinated or case == 'closed'
    capacity = 8 if case in ('eight', 'early', 'over-capacity') else 2
    count = 8 if case == 'eight' else 9 if case == 'over-capacity' else 1 if case == 'after-join' else 2
    delayed = case in ('delayed', 'cancel-between', 'deadline-between')
    saved = os.dup(0)
    root = source = initial = parent_task = runner = None
    children, peers, peer_rows, parent_errors, failures, results = [], [], [], [], [], []
    terminal, answer_writes = bytearray(), []
    native_next = flow._next_or_join
    native_send = FixedDataControl.send
    stop = threading.Event()
    try:
        with roles(capacity) as (bootstrap, node_write, node_read, bridges, writers), \
                tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-ordered-execution-') as temporary:
            parent = Path(temporary); os.dup2(bootstrap.fileno(), 0, inheritable=True)
            external = {fd for peer in bridges for fd in (peer.fileno(),)} | {w.fileno() for w in writers}
            baseline = {fd: stamp for fd, stamp in live().items() if fd not in external}
            root = MailboxStartup.from_stdio(); settings = preparation()
            settings['startup_lifetime_ms'] = 5000 if case == 'deadline-between' else 30000
            relative = parent.relative_to(ROOT).as_posix()
            for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                              ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
                settings[key] = relative+'/'+name
            value = sample()
            value['command']['input'].update(body='exact ordered original\r\ninput', message_id='input', reply_to='prior')
            value['command']['root']['root_message_id'] = 'root'
            original = encode(value)
            incoming = frame(settings)+b''.join(input_wire.input_frames(settings['scope_id'], original))
            cut = root.startup_started+settings['startup_lifetime_ms']/1000
            lookups = []
            for index in range(capacity):
                lookup = parent/('peer-lookup-'+str(index)); lookup.mkdir(mode=0o700); lookups.append(lookup)
            vm_lookup = parent/'vm-lookup'; vm_lookup.mkdir(mode=0o700)
            response = parent/'peer.response'; response.write_bytes(RESPONSE); response.chmod(0o600)
            def prepare_parent():
                try:
                    assert exact(node_read, len(CLOCK_STARTED), cut) == CLOCK_STARTED
                    write_all(node_write.fileno(), incoming, cut)
                    size = int.from_bytes(exact(node_read, 4, cut), 'big')
                    assert json.loads(exact(node_read, size, cut))['kind'] == 'guest_mailbox_ready'
                    write_all(node_write.fileno(), execution_frame({'protocol': 5, 'kind': 'guest_mailbox_execute',
                        'scope_id': settings['scope_id'], 'input_sha256': hashlib.sha256(original).hexdigest()}), cut)
                except BaseException as error: parent_errors.append(error)
            def read_control(size):
                data = bytearray()
                while len(data) < size and not stop.is_set():
                    # Observe the real cutoff refusal and its actual joins;
                    # this fixture bound admits no product/guest/peer work.
                    assert time.monotonic() < cut+3, ('fixture control read', case, len(data))
                    if not select.select([node_read], [], [], .02)[0]: continue
                    part = os.read(node_read.fileno(), size-len(data)); assert part
                    data.extend(part)
                return bytes(data) if len(data) == size else None
            def serve():
                try:
                    for index in range(min(count, capacity)):
                        prefix = read_control(4)
                        if prefix is None: return
                        size = int.from_bytes(prefix, 'big'); metadata = read_control(size)
                        if metadata is None: return
                        assert json.loads(metadata)['sequence'] == index+1
                        peer_case = 'bad-reply' if case == 'bad-second' and index == 1 else 'normal'
                        command = [sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(lookups[index]),
                            str(ROOT/'scripts/tests/test_harness_mailbox_first_call.py'), '--peer',
                            str(bridges[index].fileno()), str(cut), response.relative_to(ROOT).as_posix(), peer_case,
                            (parent/('peer-error-'+str(index)+'.log')).relative_to(ROOT).as_posix()]
                        child = NATIVE_POPEN(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=writers[index], pass_fds=(bridges[index].fileno(),), cwd=ROOT, start_new_session=True)
                        peers.append(child); bridges[index].close(); writers[index].close()
                        child.stdin.write(prefix+metadata); child.stdin.flush()
                        line = bytearray()
                        while not line.endswith(b'\n'):
                            assert time.monotonic() < cut and len(line) < 4096
                            if select.select([child.stdout], [], [], .02)[0]:
                                part = os.read(child.stdout.fileno(), 1); assert part; line.extend(part)
                        row = json.loads(line); assert row['received'] == 8; peer_rows.append(row)
                        child.stdin.write(b'G'); child.stdin.flush(); child.stdin.close()
                        join_peer(child, cut)
                        assert not child.stdout.read(); child.stdout.close()
                    if terminal_output:
                        while not stop.is_set():
                            assert time.monotonic() < cut+3, ('fixture terminal read', case)
                            if not select.select([node_read], [], [], .02)[0]: continue
                            part = os.read(node_read.fileno(), 65536)
                            if not part: return  # Actual control close, after all publications.
                            terminal.extend(part)
                except BaseException as error:
                    parent_errors.append(error)
                    if source is not None: source._state.stop.set()
            with controlled(root, parent, 'original'):
                initial = _ThreadCustody(target=prepare_parent, args=()); initial.start()
                root.announce_clock(); root.receive_input()
                source = MailboxProfileSources.from_startup(root).prepare_work(); state = source._state
                root.announce_readiness(); root.receive_execution(); _finish_threads(initial)
                assert not parent_errors, parent_errors
                for index in range(count):
                    request = body(original); request['max_output_tokens'] = 200+index
                    state.work.create_file('controlled.request-'+str(index), request_frame(request), maximum=2*1024*1024)
                answer_text = 'x'*65536 if coordinated and case == 'eight' else 'ordered replies consumed'
                for name, data in (('controlled.response', RESPONSE), ('controlled.console', console(events(answer_text)))):
                    state.work.create_file(name, data, maximum=2*1024*1024)
                held = {fd: stamp for fd, stamp in live().items() if fd not in external}
                def launch(argv, **kwargs):
                    assert argv == state.vm.arguments(state.offer.host_control_port)
                    child = NATIVE_POPEN([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(vm_lookup),
                        '-c', GUEST, str(cut), str(count), 'yes' if delayed else 'no',
                        'yes' if case == 'after-join' else 'no'], **kwargs)
                    children.append(child); return child
                def next_or_join(owner, call, job):
                    if case == 'after-join':
                        # Deterministically observe a real exited body before
                        # the candidate consumes the actual native join.
                        assert job._job.exited.wait(4)
                    return native_next(owner, call, job)
                def run():
                    try: results.append(root.run_coordinator() if coordinated else source.run_calls())
                    except BaseException as error: failures.append(error)
                def send(channel, data):
                    if case in ('changed-first', 'changed-first-label') and state.answer is not None and root._publishing is state.answer:
                        count = native_send(channel, data[:7])
                        answer_writes.append(count)
                        if len(answer_writes) == 1:
                            # Mutate the earlier actual request, leaving the
                            # final Call and terminal labels unchanged.
                            first = state.producers[0]._staged._call
                            if case == 'changed-first-label':
                                object.__setattr__(first.data, 'scope_id', 'changed-prior-scope')
                            else:
                                fd = os.open('request.json', os.O_WRONLY, dir_fd=first._staged._work.fd)
                                try: os.write(fd, b' ')
                                finally: os.close(fd)
                        return count
                    return native_send(channel, data)
                parent_task = _ThreadCustody(target=serve, args=()); parent_task.start()
                if case == 'closed': root.start_parent_watch()
                with patch.object(state.vm._qemu, 'query', return_value=VERSION), \
                        patch.object(monitor, 'supported_host', return_value=True), \
                        patch.object(monitor, 'public_api', return_value=object()), \
                        patch.object(monitor, 'OwnedMetrics', FixtureMetric), \
                        patch.object(monitor.subprocess, 'Popen', side_effect=launch), \
                        patch.object(flow, '_next_or_join', side_effect=next_or_join), \
                        patch.object(FixedDataControl, 'send', new=send):
                    with unittest.TestCase().assertRaises(TypeError): source.run_calls(2)
                    runner = _ThreadCustody(target=run, args=()); runner.start()
                    if delayed:
                        marker = ROOT/state.work.relative/'between-marker'
                        until = min(cut, time.monotonic()+8)
                        while not marker.exists() and not failures:
                            assert time.monotonic() < until; time.sleep(.01)
                        assert marker.exists() and not failures, failures
                        owner = source.retained_first_call()
                        assert owner._record.active is runner.thread and not owner.completed and not results
                        assert len(owner.calls) == len(state.producers) == 1
                        assert not source.retained_execution_job().joined
                        for duplicate in (source.run_calls, source.run_first_call):
                            with unittest.TestCase().assertRaises(store.Refused): duplicate()
                        assert not state.stop.is_set()
                        if case == 'cancel-between':
                            with unittest.TestCase().assertRaises(flow.MailboxFirstCallPending) as pending: source.close()
                            assert pending.exception.startup is root and not state.finished and not state.vm._closed
                            assert all((os.fstat(fd).st_dev, os.fstat(fd).st_ino) == stamp[:2] for fd, stamp in held.items())
                            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): root.finish()
                        elif case == 'deadline-between':
                            time.sleep(max(0, cut-time.monotonic())+.01)
                        else:
                            state.work.create_file('release-marker', b'continue', maximum=32)
                    _finish_threads(runner)
                owner = source.retained_first_call(); assert owner.retired and owner._record.active is None
                negative = case in ('cancel-between', 'deadline-between', 'bad-second', 'after-join', 'over-capacity')
                if case in ('changed-first', 'changed-first-label'):
                    assert coordinated and len(failures) == 1 and not results and owner.completed, failures
                    assert answer_writes == [7], answer_writes
                    assert source.private_causes
                elif negative:
                    assert len(failures) == 1 and not results and not owner.completed, failures
                    assert owner.private_causes and source.private_causes[0] is owner.private_causes[0]
                    if case == 'after-join':
                        assert len(owner.calls) == 1 and owner.result is not None
                        assert 'after original VM joined' in str(owner.private_causes[0])
                    if case == 'over-capacity': assert len(owner.calls) == len(state.producers) == 8
                    if case == 'bad-second': assert owner.calls[1].retained_response() is None
                    if case == 'deadline-between': assert len(owner.calls) == len(peers) == 1
                else:
                    assert not failures and len(results) == 1 and owner.completed, failures
                    if coordinated:
                        assert results[0].is_same_coordinator(root.retained_coordinator())
                        assert results[0].completed and results[0].retired and results[0].caller_joined
                    else: assert results[0] is owner.result
                    assert owner.result is source.execution_result
                    assert len(owner.calls) == count and len(state.producers) == count
                assert owner.call is owner.calls[0]
                for index, call in enumerate(owner.calls):
                    assert call.data.sequence == index+1 and call._deadline == cut
                    if call.retained_response() is not None:
                        assert call.retained_response().body_for(call) == RESPONSE
                        call.response_delivery.require_original(call, call.retained_response())
                assert len({call.data.request_sha256 for call in owner.calls}) == len(owner.calls)
                assert source.retained_execution_job().joined and len(children) == 1
                if case == 'closed':
                    source.publish_answer()
                    root.retained_parent_watch().close()
                    source.close()
                    assert state.finished and state.vm._closed
                    with patch.object(io, 'FileIO', side_effect=AssertionError('closed input reopened')), \
                            patch.object(os, 'open', side_effect=AssertionError('closed path reopened')):
                        source.publish_lifecycle()
                    root.finish()
                if terminal_output:
                    # Wait for actual terminal/control EOF before ending its
                    # fixture observer; no stop flag substitutes for receipt.
                    _finish_threads(parent_task)
                # End only the fixture observer after the real flow has returned.
                stop.set()
                _finish_threads(parent_task)
                assert not parent_errors, parent_errors
                if terminal_output:
                    answer = source.retained_answer_publication()
                    life = source.retained_lifecycle_publication()
                    answer_size = answer.bytes_sent if answer is not None else 0
                    snapshot = parse_lifecycle_frame(root.offer.scope_id, bytes(terminal[answer_size:]))
                    assert life.published and life.retired and snapshot == life.snapshot
                    assert snapshot.source_sequence == len(owner.calls) and snapshot.work_stopped
                    assert snapshot.call_flow_completed == owner.completed
                    if negative or case in ('changed-first', 'changed-first-label'):
                        assert not snapshot.answer_published and snapshot.failure_observed
                        if answer is not None: assert not answer.published
                    else:
                        assert answer.published and answer.retired and not snapshot.failure_observed
                        assert snapshot.answer_published
                        assert decode_answer_frames(root.offer.scope_id, len(owner.calls), bytes(terminal[:answer_size])) == {
                            'kind': 'answer', 'body': answer_text.encode()}
                        with unittest.TestCase().assertRaises(ValueError):
                            decode_answer_frames(root.offer.scope_id, 1, bytes(terminal[:answer_size]))
                    if coordinated:
                        actual = root.retained_coordinator()
                        assert actual.retired and actual.caller_joined
                        assert actual.completed == (not negative and case not in ('changed-first', 'changed-first-label'))
                        if not actual.completed: assert actual.private_causes[0] is source.private_causes[0]
                source.close(); root.finish()
                for peer in bridges: peer.close()
                for writer in writers: writer.close()
                assert state.finished and live() == baseline
                for child in children:
                    assert child.returncode is not None and child.stdout.closed and child.stderr.closed
                assert all(child.returncode == 0 for child in peers)
                assert all(not list(lookup.iterdir()) for lookup in [vm_lookup, *lookups])
                return {'case': ('coordinator-' if coordinated else '')+case,
                        'calls': len(owner.calls), 'completed': owner.completed, 'terminal_bytes': len(terminal),
                        'retired': owner.retired, 'vm_children_joined': len(children), 'peers_joined': len(peers),
                        'received_leases': 8*len(peer_rows), 'all_threads_joined': True, 'leftovers': 0,
                        'actual_vm_node_provider_qualified': False}
    finally:
        stop.set()
        if source is not None: source._state.stop.set()
        for task in (runner, parent_task, initial):
            if task is not None: _finish_threads(task)
        if source is not None:
            owner = source.retained_first_call()
            if owner is not None: owner.finish_cleanup()
            source.close()
        if root is not None: root.finish()
        for child in [*peers, *children]:
            if child.returncode is None: owned.kill_and_reap(child)
            for stream in (child.stdin, child.stdout, child.stderr):
                if stream is not None: stream.close()
        os.dup2(saved, 0); os.close(saved)


class OrderedExecutionControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-ordered-execution-lookup-') as lookup:
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+lookup,
                                     __file__, '--child', case], cwd=ROOT, capture_output=True, timeout=45)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr)); self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['leftovers'], 0); self.assertTrue(record['all_threads_joined'])
        print(result.stdout.decode().strip())
    def test_two_original_requests_share_one_actual_vm_job(self): self.child('two')
    def test_all_eight_original_requests_and_no_phantom_ninth_reader(self): self.child('eight')
    def test_early_final_uses_actual_join_with_an_eight_slot_pool(self): self.child('early')
    def test_empty_fifo_during_live_guest_does_not_end_the_flow(self): self.child('delayed')
    def test_cancel_between_calls_retains_the_original_flow_and_vm(self): self.child('cancel-between')
    def test_waiting_for_next_request_never_renews_the_original_cut(self): self.child('deadline-between')
    def test_second_reply_failure_preserves_first_response_and_all_joins(self): self.child('bad-second')
    def test_queued_request_after_actual_vm_join_cannot_dispatch(self): self.child('after-join')
    def test_ninth_request_refuses_without_another_reader_or_source(self): self.child('over-capacity')
    def test_coordinator_two_calls_publish_last_call_terminal_and_join_every_owner(self): self.child('coordinator-two')
    def test_coordinator_eight_calls_publish_full_answer_with_final_sequence(self): self.child('coordinator-eight')
    def test_coordinator_early_final_has_no_phantom_terminal_sequence(self): self.child('coordinator-early')
    def test_coordinator_bad_second_reply_publishes_failed_aggregate_lifecycle(self): self.child('coordinator-bad-second')
    def test_coordinator_checks_earlier_request_between_answer_fragments(self): self.child('coordinator-changed-first')
    def test_coordinator_checks_earlier_typed_labels_between_answer_fragments(self): self.child('coordinator-changed-first-label')
    def test_closed_multi_call_sources_publish_without_reopening_files(self): self.child('closed')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child': print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else: unittest.main()
