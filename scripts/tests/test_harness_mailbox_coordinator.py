"""Native fixed coordinator custody; diagnostic guest and quiescent source peer."""
import copy
from contextlib import ExitStack
import gc
import hashlib
import json
import os
from pathlib import Path
import pickle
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
import harness_mailbox_coordinator as module
import harness_mailbox_first_call as first_call
import harness_mailbox_lifecycle_publish as lifecycle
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
from test_harness_mailbox_first_call import GUEST, RESPONSE, NATIVE_POPEN, join_peer
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_producer_execution import VERSION
from test_harness_mailbox_provider import body, frame as request_frame
from test_harness_mailbox_source_channel import prepare_native_image_baseline
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_monitored_worker import FixtureMetric
from test_harness_serial_broker_worker import roles
from test_harness_serial_startup import live


def run_coordinator(case):
    prepare_native_image_baseline()
    saved = os.dup(0)
    root = source = parent_task = launcher = tester = None
    peer_child = None
    children, peer_records, terminal, parent_errors = [], [], bytearray(), []
    failures, results, active_errors, joins, sends, source_closes, control_closes = [], [], [], [], [], [], []
    stop, prepared, release, gate = (threading.Event() for _ in range(4))
    first = KeyboardInterrupt('controlled original coordinator join interruption') \
        if case in ('caller-join', 'parent-join', 'vm-join', 'lifecycle-loan') \
        else OSError('controlled original coordinator failure')
    late = OSError('controlled later original lifecycle write failure')
    native_start, native_join, native_thread = threading.Thread.start, threading.Thread.join, threading.Thread
    native_send, native_prepare = FixedDataControl.send, module._prepared_vm
    native_first_prepare = first_call._prepared_vm
    try:
        with roles() as (bootstrap, node_write, node_read, peer, reply_writer, publish), \
                tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-coordinator-') as temporary:
            parent = Path(temporary)
            os.dup2(bootstrap.fileno(), 0, inheritable=True); publish()
            baseline = {fd: pin for fd, pin in live().items()
                        if fd not in (peer.fileno(), reply_writer.fileno())}
            parent_write_fd = node_write.fileno()
            root = MailboxStartup.from_stdio()
            settings = preparation(); settings['startup_lifetime_ms'] = 2000 if case == 'expired' else 20000
            relative = parent.relative_to(ROOT).as_posix()
            for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                              ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
                settings[key] = relative+'/'+name
            original = encode(sample())+b' '*10
            incoming = frame(settings)+b''.join(input_wire.input_frames(settings['scope_id'], original))
            cut = root.startup_started+settings['startup_lifetime_ms']/1000
            lookup = parent/'peer-lookup'; lookup.mkdir(mode=0o700)
            vm_lookup = parent/'vm-lookup'; vm_lookup.mkdir(mode=0o700)
            response = parent/'peer.response'; response.write_bytes(RESPONSE); response.chmod(0o600)

            def read(size):
                data = bytearray()
                while len(data) < size and not stop.is_set():
                    # Fixture observation outlives the product cut long enough
                    # to consume its refusal/close; it grants no product work.
                    assert time.monotonic() < cut+3, ('parent read cut', case, bytes(data))
                    if not select.select([node_read], [], [], .02)[0]: continue
                    part = os.read(node_read.fileno(), size-len(data))
                    if not part: break
                    data.extend(part)
                return bytes(data)

            def write(data):
                while data:
                    assert time.monotonic() < cut
                    if not select.select([], [node_write], [], .02)[1]: continue
                    try: count = os.write(node_write.fileno(), data[:65536])
                    except (BlockingIOError, InterruptedError): continue
                    assert count > 0; data = data[count:]

            def parent_io():
                nonlocal peer_child
                try:
                    assert read(len(CLOCK_STARTED)) == CLOCK_STARTED
                    write(incoming)
                    size = int.from_bytes(read(4), 'big')
                    assert json.loads(read(size)) == {'protocol': 5, 'kind': 'guest_mailbox_ready',
                                                     'scope_id': settings['scope_id']}
                    if case != 'missing':
                        write(execution_frame({'protocol': 5, 'kind': 'guest_mailbox_execute',
                            'scope_id': settings['scope_id'], 'input_sha256': hashlib.sha256(original).hexdigest()}))
                    if case == 'eof': node_write.close()
                    if case == 'extra': write(b'!')
                    prepared.set()
                    while not stop.is_set():
                        prefix = read(4)
                        if len(prefix) < 4:
                            terminal.extend(prefix); return
                        size = int.from_bytes(prefix, 'big'); assert 0 < size <= 65536
                        payload = read(size)
                        if len(payload) < size:
                            terminal.extend(prefix+payload); return
                        row = json.loads(payload)
                        if row['kind'] != 'guest_mailbox_call':
                            terminal.extend(prefix+payload); continue
                        command = [sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(lookup),
                            str(ROOT/'scripts/tests/test_harness_mailbox_first_call.py'), '--peer',
                            str(peer.fileno()), str(cut), response.relative_to(ROOT).as_posix(), 'normal',
                            (parent/'peer-error.log').relative_to(ROOT).as_posix()]
                        peer_child = NATIVE_POPEN(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=reply_writer, pass_fds=(peer.fileno(),), cwd=ROOT, start_new_session=True)
                        peer.close(); reply_writer.close()
                        peer_child.stdin.write(prefix+payload); peer_child.stdin.flush()
                        line = bytearray()
                        while not line.endswith(b'\n'):
                            assert time.monotonic() < cut and len(line) < 4096
                            if select.select([peer_child.stdout], [], [], .02)[0]:
                                part = os.read(peer_child.stdout.fileno(), 1); assert part; line.extend(part)
                        record = json.loads(line); assert record['received'] == 8; peer_records.append(record)
                        peer_child.stdin.write(b'G'); peer_child.stdin.flush(); peer_child.stdin.close()
                        join_peer(peer_child, cut)
                        assert not peer_child.stdout.read(); peer_child.stdout.close()
                except BaseException as error:
                    parent_errors.append(error); prepared.set()

            with controlled(root, parent, 'original'):
                parent_task = _ThreadCustody(target=parent_io, args=()); parent_task.start()
                root.announce_clock(); root.receive_input()
                source = MailboxProfileSources.from_startup(root).prepare_work(); state = source._state
                root.announce_readiness()
                if case != 'missing': root.receive_execution()
                assert prepared.wait(4) and not parent_errors, parent_errors
                for name, data in (('controlled.request', request_frame(body(original))),
                                   ('controlled.response', RESPONSE),
                                   ('controlled.console', console(events('coordinator original answer')))):
                    state.work.create_file(name, data, maximum=2*1024*1024)
                held = {fd: pin for fd, pin in live().items() if fd not in baseline
                        and fd not in (peer.fileno(), reply_writer.fileno())}

                def held_files():
                    assert not state.finished and not state.vm._closed and not root._finished
                    for fd, pin in held.items():
                        row = os.fstat(fd); assert (row.st_dev, row.st_ino) == pin[:2]

                def construct(*args, **kwargs):
                    if case == 'constructor' and kwargs.get('name') == 'mailbox-original-caller':
                        assert root.retained_coordinator() is not None
                        raise first
                    return native_thread(*args, **kwargs)

                unknown = {'caller-unknown': 'mailbox-original-caller', 'parent-unknown': 'mailbox-original-parent',
                           'vm-unknown': 'mailbox-original-vm'}.get(case)
                def starting(thread):
                    nonlocal launcher
                    if thread.name == unknown:
                        def later():
                            assert release.wait(4); native_start(thread)
                        launcher = _ThreadCustody(target=later, args=()); launcher.attempted = True
                        native_start(launcher.thread); raise first
                    return native_start(thread)

                join_target = {'caller-join': 'mailbox-original-caller', 'parent-join': 'mailbox-original-parent',
                               'vm-join': 'mailbox-original-vm'}.get(case)
                def joining(thread, *args, **kwargs):
                    if thread.name == join_target and not joins:
                        joins.append(thread)
                        native_join(thread, *args, **kwargs)  # Exit/previous native wait cannot substitute acknowledgement.
                        raise first
                    return native_join(thread, *args, **kwargs)

                checks = []
                def prepare(actual):
                    result = native_prepare(actual); checks.append(True)
                    if case in ('eof', 'extra') and len(checks) == 2:
                        assert root._parent.exited.wait(3)
                    return result

                def first_prepare(actual):
                    if case in ('duplicate', 'close-active'):
                        gate.set(); assert release.wait(4)
                    return native_first_prepare(actual)

                def active():
                    try:
                        assert gate.wait(4)
                        owner = root.retained_coordinator(); assert owner is not None and not owner.retired
                        before = source.private_causes
                        for invalid in (root.run_coordinator, source.run_first_call, source.prepare_producer_inputs,
                                        source.prepare_execution_job, source.execute, source.publish_answer,
                                        source.publish_lifecycle, root.start_parent_watch):
                            with unittest.TestCase().assertRaises(store.Refused): invalid()
                        assert source.private_causes == before and not state.stop.is_set()
                        if case == 'close-active':
                            with unittest.TestCase().assertRaises(module.MailboxCoordinatorPending) as got: source.close()
                            assert got.exception.startup is root and got.exception.owner.is_same_coordinator(owner)
                            with unittest.TestCase().assertRaises(module.MailboxCoordinatorPending): got.exception.finish_cleanup()
                            with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): root.finish()
                            held_files(); assert state.lifecycle is None
                    except BaseException as error: active_errors.append(error)
                    finally: release.set()

                def launch(argv, **kwargs):
                    assert argv == state.vm.arguments(state.offer.host_control_port)
                    child = NATIVE_POPEN([sys.executable, '-I', '-B', '-S', '-X',
                        'pycache_prefix='+str(vm_lookup), '-c', GUEST, str(cut)], **kwargs)
                    children.append(child); return child

                def send(channel, data):
                    assert channel is root._control
                    if state.lifecycle is not None and root._publishing is state.lifecycle:
                        sends.append(bytes(data))
                        if case in ('lifecycle-error', 'query-and-send') and len(sends) == 2: raise late
                        return native_send(channel, data[:7] if case in ('lifecycle-error', 'query-and-send') else data)
                    if state.answer is not None and root._publishing is state.answer and case == 'answer-error': raise first
                    return native_send(channel, data)

                native_stack_close, native_control_finish = state.stack.close, FixedDataControl.finish
                def source_close():
                    source_closes.append(True); native_stack_close()
                    if case in ('source-close-error', 'two-close-errors'): raise first

                def control_finish(channel):
                    if channel is root._control: control_closes.append(True)
                    native_control_finish(channel)
                    if channel is root._control and case == 'two-close-errors': raise late

                traced = []
                target = next(n for n, line in enumerate(Path(lifecycle.__file__).read_text().splitlines(), 1)
                              if line == '        with root._lock:')
                def trace(frame, event, _arg):
                    if (case == 'lifecycle-loan' and frame.f_code is lifecycle._release.__code__
                            and event == 'line' and frame.f_lineno == target and not traced):
                        traced.append(first); raise first
                    return trace

                if case == 'expired': time.sleep(max(0, cut-time.monotonic())+.01)
                if case == 'preclaimed': source.prepare_producer_inputs()
                previous = sys.gettrace()
                try:
                    with ExitStack() as patches:
                        for context in (
                                patch.object(threading, 'Thread', new=construct),
                                patch.object(native_thread, 'start', new=starting),
                                patch.object(native_thread, 'join', new=joining),
                                patch.object(module, '_prepared_vm', side_effect=prepare),
                                patch.object(first_call, '_prepared_vm', side_effect=first_prepare),
                                patch.object(monitor, 'supported_host', return_value=True),
                                patch.object(monitor, 'public_api', return_value=object()),
                                patch.object(monitor, 'OwnedMetrics', FixtureMetric),
                                patch.object(monitor.subprocess, 'Popen', side_effect=launch),
                                patch.object(FixedDataControl, 'send', new=send),
                                patch.object(state.stack, 'close', side_effect=source_close),
                                patch.object(FixedDataControl, 'finish', new=control_finish)):
                            patches.enter_context(context)
                        query = patches.enter_context(patch.object(state.vm._qemu, 'query',
                            side_effect=first if case in ('query-error', 'query-and-send') else None, return_value=VERSION))
                        for invalid in (module.MailboxCoordinator, lambda: root.run_coordinator({'copied': 'input'})):
                            with unittest.TestCase().assertRaises(TypeError): invalid()
                        if case in ('duplicate', 'close-active'):
                            tester = _ThreadCustody(target=active, args=()); tester.start()
                        if case == 'lifecycle-loan': sys.settrace(trace)
                        try: results.append(root.run_coordinator())
                        except BaseException as error: failures.append(error)
                        sys.settrace(previous)
                        if tester is not None: _finish_threads(tester)
                        assert not active_errors, active_errors
                        owner = root.retained_coordinator()
                        if case == 'preclaimed':
                            assert owner is None and len(failures) == 1 and isinstance(failures[0], store.Refused)
                            assert not state.stop.is_set() and state.first_call is None and root._parent is None
                            source.close(); root.finish()
                        else:
                            assert owner is not None and owner._record.active is None
                            if case in ('caller-unknown', 'parent-unknown', 'vm-unknown', 'caller-join', 'parent-join'):
                                assert len(failures) == 1 and isinstance(failures[0], module.MailboxCoordinatorPending), failures
                                assert failures[0].owner.is_same_coordinator(owner)
                                assert not owner.retired and owner.private_causes[0] is first
                                held_files()
                                if case != 'parent-join': assert state.lifecycle is None and not terminal
                                with unittest.TestCase().assertRaises(module.MailboxCoordinatorPending): source.close()
                                with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): root.finish()
                                if launcher is not None:
                                    with unittest.TestCase().assertRaises(module.MailboxCoordinatorPending): failures[0].finish_cleanup()
                                    assert state.lifecycle is None
                                    release.set(); _finish_threads(launcher)
                                answer_before = state.answer
                                with unittest.TestCase().assertRaises(BaseException) as got: failures[0].finish_cleanup()
                                assert owner.retired and (got.exception is first or isinstance(got.exception, BaseExceptionGroup))
                                assert state.answer is answer_before  # Cleanup never starts/repeats an answer.
                            assert owner.retired and state.finished and root._finished and root._root._finished
                            assert owner._record.caller_retired
                            if owner._record.native_attempted: assert owner.caller_joined
                            if root._parent is not None:
                                assert root._parent.retired and root._receiving is False
                                if root._parent.native_attempted: assert root._parent.joined
                            if state.execution_job is not None:
                                assert state.execution_job.retired
                                if state.execution_job.native_attempted: assert state.execution_job.joined
                            if case in ('normal', 'duplicate'):
                                assert len(results) == 1 and results[0].is_same_coordinator(owner) and not failures
                                assert owner.completed and owner.result is source.execution_result
                                assert query.call_count == len(children) == len(peer_records) == 1
                            else:
                                assert failures and not results and not owner.completed, (failures, results)
                                if case in ('constructor', 'caller-unknown', 'parent-unknown', 'vm-unknown', 'caller-join',
                                            'parent-join', 'vm-join', 'answer-error', 'query-error', 'query-and-send', 'lifecycle-loan',
                                            'source-close-error', 'two-close-errors'):
                                    assert owner.private_causes[0] is source.private_causes[0] is first, owner.private_causes
                            if case in ('query-and-send', 'two-close-errors'):
                                assert owner.private_causes[-1] is late
                                assert sum(error is first for error in owner.private_causes) == 1
                                assert sum(error is late for error in owner.private_causes) == 1
                            if case in ('missing', 'expired', 'constructor', 'caller-unknown', 'parent-unknown',
                                        'vm-unknown', 'query-error', 'query-and-send', 'close-active', 'eof', 'extra'):
                                assert not children
                            record, causes = owner._record, owner.private_causes
                            for copier in (copy.copy, copy.deepcopy, pickle.dumps):
                                with unittest.TestCase().assertRaises(TypeError): copier(owner)
                            del owner; gc.collect(); owner = root.retained_coordinator()
                            assert owner._record is record and owner.private_causes == causes
                            with unittest.TestCase().assertRaises(store.Refused): root.run_coordinator()
                            with patch.object(FixedDataControl, 'send', side_effect=AssertionError('cleanup resent DATA')), \
                                    patch.object(native_thread, 'start', side_effect=AssertionError('cleanup restarted native work')):
                                try: owner.finish_cleanup()
                                except BaseException as error: assert owner.private_causes and (error is causes[0] or isinstance(error, BaseExceptionGroup))
                            assert owner.private_causes == causes and owner.retired
                            assert len(source_closes) == len(control_closes) == 1
                finally:
                    sys.settrace(previous); release.set()
                _finish_threads(parent_task); assert not parent_errors, parent_errors
                if node_write.closed: baseline.pop(parent_write_fd)
                peer.close(); reply_writer.close()
                assert state.finished and live() == baseline, (live(), baseline)
                assert list(lookup.iterdir()) == list(vm_lookup.iterdir()) == []
                assert not (parent/'credentials/unopened.key').exists()
                if case in ('normal', 'duplicate', 'parent-join', 'lifecycle-loan', 'source-close-error', 'two-close-errors'):
                    answer = source.retained_answer_publication(); life = source.retained_lifecycle_publication()
                    size = answer.bytes_sent
                    assert decode_answer_frames(root.offer.scope_id, 1, bytes(terminal[:size])) == {
                        'kind': 'answer', 'body': b'coordinator original answer'}
                    snapshot = parse_lifecycle_frame(root.offer.scope_id, bytes(terminal[size:]))
                    assert snapshot == life.snapshot and snapshot.answer_published and snapshot.call_flow_completed
                    assert snapshot.work_stopped and not snapshot.failure_observed
                if case in ('caller-unknown', 'parent-unknown', 'vm-unknown', 'caller-join', 'vm-join',
                            'constructor', 'query-error', 'close-active', 'answer-error', 'eof', 'extra'):
                    life = source.retained_lifecycle_publication()
                    snapshot = parse_lifecycle_frame(root.offer.scope_id, bytes(terminal))
                    assert life.published and snapshot == life.snapshot and not snapshot.answer_published
                if case in ('lifecycle-error', 'query-and-send'):
                    life = source.retained_lifecycle_publication()
                    assert not life.published and life.bytes_sent == 7
                    assert terminal.endswith(sends[0][:7])
                if case in ('missing', 'expired', 'preclaimed'): assert not terminal
                assert all(child.returncode is not None and child.stdout.closed and child.stderr.closed for child in children)
                if peer_child is not None: assert peer_child.returncode == 0 and peer_child.stdout.closed
                return {'case': case, 'completed': owner.completed if owner is not None else False,
                    'retired': owner.retired if owner is not None else True,
                    'caller_joined': owner.caller_joined if owner is not None else False,
                    'native_children_joined': len(children), 'peers_joined': len(peer_records),
                    'terminal_bytes': len(terminal), 'full_input_bytes': len(original), 'all_threads_joined': True,
                    'leftovers': 0, 'actual_vm_qualified': False, 'node_qualified': False, 'default_worker_activated': False}
    finally:
        release.set(); stop.set()
        for task in (launcher, tester, parent_task):
            if task is not None: _finish_threads(task)
        if root is not None:
            owner = root.retained_coordinator()
            if owner is not None:
                try: owner.finish_cleanup()
                except BaseException:
                    if not owner.retired: raise
            elif source is not None: source.close(); root.finish()
        if peer_child is not None:
            if peer_child.returncode is None: owned.kill_and_reap(peer_child)
            for stream in (peer_child.stdin, peer_child.stdout):
                if stream is not None: stream.close()
        for child in children:
            if child.returncode is None: owned.kill_and_reap(child)
            child.stdout.close(); child.stderr.close()
        os.dup2(saved, 0); os.close(saved)


class MailboxCoordinatorControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target', prefix='mailbox-coordinator-lookup-') as lookup:
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+lookup,
                                     __file__, '--child', case], cwd=ROOT, capture_output=True, timeout=35)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr)); self.assertEqual(result.stderr, b'')
        row = json.loads(result.stdout); self.assertTrue(row['retired'] and row['all_threads_joined'])
        self.assertEqual(row['leftovers'], 0); self.assertEqual(row['full_input_bytes'], 413136)
        self.assertFalse(row['actual_vm_qualified'] or row['node_qualified'] or row['default_worker_activated'])
        print(result.stdout.decode().strip())

    def test_original_complete_call_answer_lifecycle_and_all_joins(self): self.child('normal')
    def test_active_duplicate_cannot_steal_component_factories(self): self.child('duplicate')
    def test_active_close_keeps_original_files_and_control(self): self.child('close-active')
    def test_missing_received_execute_starts_no_work(self): self.child('missing')
    def test_expired_original_cut_is_never_renewed(self): self.child('expired')
    def test_preclaimed_components_are_not_adopted_or_canceled(self): self.child('preclaimed')
    def test_parent_eof_stops_original_work_before_caller(self): self.child('eof')
    def test_extra_original_parent_byte_stays_first(self): self.child('extra')
    def test_caller_constructor_failure_is_proved_no_attempt(self): self.child('constructor')
    def test_unknown_caller_start_preserves_all_custody_until_ack(self): self.child('caller-unknown')
    def test_unknown_parent_start_preserves_lifecycle_attempt(self): self.child('parent-unknown')
    def test_unknown_vm_start_preserves_lifecycle_attempt(self): self.child('vm-unknown')
    def test_interrupted_actual_caller_join_retains_before_lifecycle(self): self.child('caller-join')
    def test_interrupted_parent_join_retains_after_once_lifecycle(self): self.child('parent-join')
    def test_vm_join_failure_keeps_late_result_and_failed_flow(self): self.child('vm-join')
    def test_actual_query_failure_has_no_invented_capture(self): self.child('query-error')
    def test_answer_failure_still_reports_original_lifecycle(self): self.child('answer-error')
    def test_partial_lifecycle_failure_is_not_retried(self): self.child('lifecycle-error')
    def test_query_failure_stays_first_before_partial_lifecycle_error(self): self.child('query-and-send')
    def test_interrupted_lifecycle_loan_release_never_resends(self): self.child('lifecycle-loan')
    def test_consumed_source_close_error_remains_failed_without_retry(self): self.child('source-close-error')
    def test_consumed_source_and_control_close_errors_stay_distinct_once(self): self.child('two-close-errors')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child': print(json.dumps(run_coordinator(sys.argv[2]), sort_keys=True))
    else: unittest.main()
