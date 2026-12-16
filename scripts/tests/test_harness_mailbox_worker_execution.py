"""Actual fixed main execution/cleanup with native diagnostic guest and source peer."""
from contextlib import ExitStack, contextmanager
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import select
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_mailbox_coordinator as coordinator
from harness_data_control import FixedDataControl
from harness_mailbox_answer_wire import decode_answer_frames
from harness_mailbox_execute_wire import execution_frame
from harness_mailbox_lifecycle_wire import parse_lifecycle_frame
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_parent import MailboxParentWatch
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_mailbox_input_wire as wire
import harness_monitored_worker as monitor
import harness_owned_child as owned
from harness_private_store import Refused
from project_env import local_directory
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
from test_harness_serial_broker_worker import roles, exact
from test_harness_serial_startup import live

SCRIPT = ROOT/'scripts/harness_mailbox_worker.py'
PENDING = frozenset(('caller-unknown', 'parent-unknown', 'vm-unknown', 'caller-join', 'parent-join', 'observe-interrupt'))
INVALID = frozenset(('scope', 'digest', 'legacy', 'partial', 'expired'))


@contextmanager
def retained_control():
    """Preserve unexpected native evidence; remove only a successful own fixture."""
    parent = Path(tempfile.mkdtemp(dir=ROOT/'target', prefix='mailbox-main-execution-'))
    try:
        yield parent
    except BaseException:
        print('retained fixed-main control: '+parent.relative_to(ROOT).as_posix(), flush=True)
        for name in ('main-failures.log', 'worker-error.log', 'peer-error.log'):
            path = parent/name
            if path.exists(): print(name+':\n'+path.read_text(), flush=True)
        raise
    else:
        shutil.rmtree(parent)


def child_main(case, relative):
    parent = (ROOT/relative).resolve(strict=True)
    assert parent.is_relative_to(ROOT) and parent.stat().st_dev == ROOT.stat().st_dev
    roots, children, launchers, pending_checks, joins, sleeps, main_failures = [], [], [], [], [], [], []
    native_factory, native_prepare = MailboxStartup.from_stdio, MailboxProfileSources.prepare_work
    native_start, native_join, native_sleep = threading.Thread.start, threading.Thread.join, time.sleep
    native_cleanup, native_send = coordinator.MailboxCoordinator.finish_cleanup, FixedDataControl.send
    first = KeyboardInterrupt('controlled fixed main join interruption') if case in ('caller-join', 'parent-join') \
        else OSError('controlled fixed main native failure')
    observer_error = KeyboardInterrupt('controlled main cleanup observation interruption')
    main_thread = threading.current_thread()
    vm_lookup = parent/'vm-lookup'; vm_lookup.mkdir(mode=0o700)
    before = None

    def factory():
        nonlocal before
        # The fixed main has checked actual inherited stdio before this factory.
        prepare_native_image_baseline()
        before = live()
        root = native_factory(); roots.append(root); return root

    def wait_release():
        end = time.monotonic()+8
        while not (parent/'release').exists():
            assert time.monotonic() < end, 'original diagnostic acknowledgement not released'
            native_sleep(.005)

    unknown = {'caller-unknown': 'mailbox-original-caller', 'parent-unknown': 'mailbox-original-parent',
               'vm-unknown': 'mailbox-original-vm', 'observe-interrupt': 'mailbox-original-caller'}.get(case)
    def starting(thread):
        if thread.name == unknown:
            def later(): wait_release(); native_start(thread)
            launcher = threading.Thread(target=later, name='diagnostic-start-acknowledgement')
            launchers.append(launcher); native_start(launcher); raise first
        return native_start(thread)

    join_name = {'caller-join': 'mailbox-original-caller', 'parent-join': 'mailbox-original-parent'}.get(case)
    def joining(thread, *args, **kwargs):
        if thread.name == join_name and not joins:
            joins.append(thread); native_join(thread, *args, **kwargs); raise first
        return native_join(thread, *args, **kwargs)

    def cleanup(owner):
        if case in PENDING and not pending_checks:
            root = roots[0]; state = root._sources
            assert owner._startup is root and not owner.retired and not state.finished and not root._finished
            assert not state.vm._closed and root._root._control is root._control
            root._root.check(); root._control.check()
            assert owner.private_causes[0] is state.primary is first
            if case != 'parent-join': assert state.lifecycle is None
            else: assert state.lifecycle.published and not root._parent.retired
            # Actual native scope ownership is observed before acknowledgement.
            pending_checks.append(True)
            pending_path = parent/'pending.pending'
            pending_path.write_text(json.dumps({'scopes_held': True,
                'lifecycle_attempted': state.lifecycle is not None, 'caller_joined': owner.caller_joined}))
            os.replace(pending_path, parent/'pending.json')
            if case in ('caller-join', 'parent-join'): wait_release()
        return native_cleanup(owner)

    def sleeping(seconds):
        if case == 'observe-interrupt' and threading.current_thread() is main_thread and seconds == .02 and not sleeps:
            sleeps.append(True); (parent/'observation-interrupted').write_text('actual sleep interruption\n')
            raise observer_error
        return native_sleep(seconds)

    def launch(argv, **kwargs):
        root = roots[0]; state = root._sources
        assert argv == state.vm.arguments(state.offer.host_control_port)
        child = NATIVE_POPEN([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(vm_lookup),
                             '-c', GUEST, str(root.deadline)], **kwargs)
        children.append(child); return child

    def sending(channel, data):
        state = roots[0]._sources
        if (case == 'answer-error' and state is not None and state.answer is not None
                and roots[0]._publishing is state.answer): raise first
        return native_send(channel, data)

    with controlled(None, parent, 'original'), ExitStack() as patches:
        if case == 'query-error':
            # A diagnostic property must not turn arbitrary text into capture DATA.
            patches.enter_context(patch.object(MailboxParentWatch, 'reason',
                new=property(lambda _owner: 'private-parent-reason-canary')))
        def prepare(source):
            result = native_prepare(source)
            for name, data in (('controlled.request', request_frame(body(source._startup.input))),
                               ('controlled.response', RESPONSE),
                               ('controlled.console', console(events('fixed main original answer')))):
                source._state.work.create_file(name, data, maximum=2*1024*1024)
            patches.enter_context(patch.object(source._state.vm._qemu, 'query', return_value=VERSION,
                side_effect=first if case == 'query-error' else None))
            return result
        for context in (
                patch.object(MailboxStartup, 'from_stdio', side_effect=factory),
                patch.object(MailboxProfileSources, 'prepare_work', new=prepare),
                patch.object(threading.Thread, 'start', new=starting),
                patch.object(threading.Thread, 'join', new=joining),
                patch.object(coordinator.MailboxCoordinator, 'finish_cleanup', new=cleanup),
                patch.object(time, 'sleep', new=sleeping),
                patch.object(monitor, 'supported_host', return_value=True),
                patch.object(monitor, 'public_api', return_value=object()),
                patch.object(monitor, 'OwnedMetrics', FixtureMetric),
                patch.object(monitor.subprocess, 'Popen', side_effect=launch),
                patch.object(FixedDataControl, 'send', new=sending)):
            patches.enter_context(context)
        sys.argv = [str(SCRIPT)]
        previous = sys.gettrace()
        def trace(frame, event, _arg):
            if event == 'return' and frame.f_code.co_filename == str(SCRIPT) and frame.f_code.co_name == 'main':
                failures = frame.f_locals.get('failures', ())
                main_failures.extend(failures)
                if failures:
                    (parent/'main-failures.log').write_text(''.join(''.join(traceback.format_exception(error)) for error in failures))
            return trace
        try:
            sys.settrace(trace)
            try: runpy.run_path(str(SCRIPT), run_name='__main__')
            except SystemExit as outcome: status = outcome.code
            else: raise AssertionError('fixed main result not consumed')
        finally: sys.settrace(previous)
        for launcher in launchers:
            native_join(launcher); assert not launcher.is_alive()
        root = roots[0]; state = root._sources; owner = root.retained_coordinator()
        if case == 'query-error':
            assert root.retained_parent_watch() is not None
        assert root._finished and root._root._finished and state.finished and state.vm._closed
        assert not root._receiving and not root._publishing and live() == before
        assert len(threading.enumerate()) == 1 and not any(os.get_inheritable(fd) for fd in (0, 1, 2))
        assert all(child.returncode is not None and child.stdout.closed and child.stderr.closed for child in children)
        assert list(vm_lookup.iterdir()) == [] and not (parent/'credentials/unopened.key').exists()
        if case in INVALID:
            assert owner is None and state.first_call is None and not state.execution_attempted and not children
            if case == 'expired':
                assert root._ready_sent and root.execution_data is None
                assert time.monotonic() >= root.deadline
                assert main_failures and isinstance(main_failures[0], Refused)
                assert str(main_failures[0]) in (
                    'original mailbox startup cut expired', 'profile preparation expired or invalid')
        else:
            assert owner.retired and owner._record.active is None
            if owner._record.native_attempted: assert owner.caller_joined
            if root._parent is not None and root._parent.native_attempted: assert root._parent.joined
            if state.execution_job is not None and state.execution_job.native_attempted: assert state.execution_job.joined
            if case not in ('normal', 'parent-stop'): assert owner.private_causes[0] is first
            if case == 'parent-stop':
                assert len(children) == 1 and root._parent.reason == 'parent_closed'
                assert owner.private_causes[0] is state.primary is root.retained_profile_sources().private_causes[0]
            if case in PENDING:
                assert len(pending_checks) == 1
                assert sum(isinstance(error, coordinator.MailboxCoordinatorPending) for error in main_failures) == 1
            if case == 'observe-interrupt':
                assert sleeps and sum(error is observer_error for error in main_failures) == 1
        record = {'case': case, 'status': status, 'full_input_bytes': len(root.input), 'leftovers': 0,
            'coordinator_retired': owner.retired if owner is not None else None,
            'coordinator_completed': owner.completed if owner is not None else False,
            'native_children_joined': len(children), 'all_threads_joined': True,
            'actual_fixed_main_executed': True, 'actual_vm_qualified': False, 'public_node_activated': False}
        (parent/'worker-result.json').write_text(json.dumps(record, sort_keys=True))
        return status


def run_main(case):
    with roles() as (bootstrap, incoming, outgoing, peer, reply_writer, publish), retained_control() as parent, \
            tempfile.TemporaryDirectory(dir=local_directory(ROOT, 'target/mailbox-workers'),
                                        prefix='worker-') as work_name:
        work = Path(work_name)
        relative = parent.relative_to(ROOT).as_posix()
        lookup = parent/'worker-lookup'; lookup.mkdir(mode=0o700)
        peer_lookup = parent/'peer-lookup'; peer_lookup.mkdir(mode=0o700)
        settings = preparation()
        if case != 'expired':
            settings['startup_lifetime_ms'] = 20000
        for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                          ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
            settings[key] = relative+'/'+name
        data = encode(sample())+b' '*10
        prepared = frame(settings)+b''.join(wire.input_frames(settings['scope_id'], data))
        response = parent/'peer.response'; response.write_bytes(RESPONSE); response.chmod(0o600)
        child = peer_child = None
        received, peer_records = bytearray(), []
        cut = time.monotonic()+25

        def write(value):
            while value:
                assert time.monotonic() < cut
                if not select.select([], [incoming], [], .02)[1]: continue
                try: count = os.write(incoming.fileno(), value[:65536])
                except (BlockingIOError, InterruptedError): continue
                assert count > 0; value = value[count:]

        def wait_file(path):
            while not path.exists():
                assert child.poll() is None, (child.returncode, (parent/'worker-error.log').read_text() if (parent/'worker-error.log').exists() else '')
                assert time.monotonic() < cut
                time.sleep(.005)

        try:
            child = NATIVE_POPEN([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(lookup),
                __file__, '--worker', case, relative], cwd=work, stdin=bootstrap,
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            publish(); bootstrap.close()
            assert exact(outgoing, len(CLOCK_STARTED), cut) == CLOCK_STARTED
            write(prepared)
            size = int.from_bytes(exact(outgoing, 4, cut), 'big')
            assert json.loads(exact(outgoing, size, cut)) == {'protocol': 5, 'kind': 'guest_mailbox_ready',
                                                           'scope_id': settings['scope_id']}
            execute = {'protocol': 5, 'kind': 'guest_mailbox_execute', 'scope_id': settings['scope_id'],
                       'input_sha256': hashlib.sha256(data).hexdigest()}
            if case == 'scope': execute['scope_id'] = 'foreign'
            if case == 'digest': execute['input_sha256'] = '0'*64
            if case == 'legacy': execute['protocol'] = 3
            if case == 'expired': pass
            elif case == 'partial': write(execution_frame(execute)[:7]); incoming.close()
            else: write(frame(execute))
            if case in PENDING and case not in ('caller-join', 'parent-join'):
                wait_file(parent/'pending.json')
                pending = json.loads((parent/'pending.json').read_text())
                assert pending['scopes_held'] and not pending['lifecycle_attempted']
                assert child.poll() is None and not select.select([outgoing], [], [], .03)[0]
                if case == 'observe-interrupt':
                    wait_file(parent/'observation-interrupted'); assert child.poll() is None
                (parent/'release').write_text('acknowledge actual original native start\n')
            terminal_frames = []
            while True:
                if case in ('caller-join', 'parent-join') and not (parent/'release').exists() \
                        and (parent/'pending.json').exists():
                    pending = json.loads((parent/'pending.json').read_text())
                    assert pending['scopes_held'] and pending['lifecycle_attempted'] == (case == 'parent-join')
                    assert child.poll() is None
                    (parent/'release').write_text('consume original native join\n')
                if not select.select([outgoing], [], [], .02)[0]:
                    assert time.monotonic() < cut; continue
                prefix = os.read(outgoing.fileno(), 4)
                if not prefix: break
                if len(prefix) < 4: prefix += exact(outgoing, 4-len(prefix), cut)
                size = int.from_bytes(prefix, 'big'); assert 1 <= size <= 65536
                payload = exact(outgoing, size, cut); row = json.loads(payload)
                if row['kind'] != 'guest_mailbox_call':
                    terminal_frames.append((row['kind'], prefix+payload)); received.extend(prefix+payload); continue
                if case == 'parent-stop':
                    incoming.close()  # Actual original control EOF while the guest awaits its reply.
                    continue
                peer_child = NATIVE_POPEN([sys.executable, '-I', '-B', '-S', '-X', 'pycache_prefix='+str(peer_lookup),
                    str(ROOT/'scripts/tests/test_harness_mailbox_first_call.py'), '--peer', str(peer.fileno()), str(cut),
                    response.relative_to(ROOT).as_posix(), 'normal', (parent/'peer-error.log').relative_to(ROOT).as_posix()],
                    cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=reply_writer,
                    pass_fds=(peer.fileno(),), start_new_session=True)
                peer.close(); reply_writer.close()
                peer_child.stdin.write(prefix+payload); peer_child.stdin.flush()
                line = bytearray()
                while not line.endswith(b'\n'):
                    assert len(line) < 4096 and time.monotonic() < cut
                    if select.select([peer_child.stdout], [], [], .02)[0]:
                        piece = os.read(peer_child.stdout.fileno(), 1); assert piece; line.extend(piece)
                row = json.loads(line); assert row['received'] == 8; peer_records.append(row)
                peer_child.stdin.write(b'G'); peer_child.stdin.flush(); peer_child.stdin.close()
                join_peer(peer_child, cut); assert not peer_child.stdout.read(); peer_child.stdout.close()
            expected = 0 if case == 'normal' else 1
            actual = child.wait(timeout=5)
            error = (parent/'worker-error.log').read_text() if (parent/'worker-error.log').exists() else ''
            assert actual == expected and not error, (actual, error)
            result = json.loads((parent/'worker-result.json').read_text())
            assert result['status'] == expected and result['leftovers'] == 0 and result['all_threads_joined']
            diagnostic = work/'mailbox-failure.json'
            if expected == 0:
                assert not diagnostic.exists()
            else:
                raw = diagnostic.read_bytes()
                assert len(raw) <= 16384 and all(value not in raw for value in (
                    b'controlled fixed main', b'private-parent-reason-canary', str(ROOT).encode()))
                failure = json.loads(raw)
                assert failure['parent_reason'] in (None, 'stopped', 'deadline', 'unexpected_input', 'parent_closed', 'reader_error')
                if case == 'parent-stop':
                    assert failure['parent_reason'] == 'parent_closed'
                if case == 'query-error':
                    assert failure['parent_reason'] is None
            assert result['full_input_bytes'] == len(data) == 413136
            if case in INVALID: assert not received and not peer_records
            else:
                life_kind, life_bytes = terminal_frames[-1]
                assert life_kind == 'guest_mailbox_lifecycle'
                life = parse_lifecycle_frame(settings['scope_id'], life_bytes)
                if case in ('normal', 'parent-join'):
                    answer = b''.join(value for _kind, value in terminal_frames[:-1])
                    assert decode_answer_frames(settings['scope_id'], 1, answer) == {
                        'kind': 'answer', 'body': b'fixed main original answer'}
                    assert life.answer_published and life.call_flow_completed and not life.failure_observed
                else: assert not life.answer_published and life.failure_observed
                assert result['coordinator_retired'] and result['coordinator_completed'] == (case == 'normal')
            assert list(lookup.iterdir()) == list(peer_lookup.iterdir()) == []
            assert not (parent/'credentials/unopened.key').exists()
            print(json.dumps(result, sort_keys=True))
        finally:
            (parent/'release').write_text('release fixture acknowledgement during cleanup\n')
            incoming.close()
            if peer_child is not None:
                if peer_child.returncode is None: owned.kill_and_reap(peer_child)
                for stream in (peer_child.stdin, peer_child.stdout):
                    if stream is not None: stream.close()
            if child is not None:
                try: child.wait(timeout=8)
                except subprocess.TimeoutExpired: owned.kill_and_reap(child)


class MailboxWorkerExecutionControls(unittest.TestCase):
    def test_actual_fixed_main_original_call_reply_answer_lifecycle_and_joined_close(self): run_main('normal')
    def test_fixed_main_refuses_foreign_scope_before_runtime(self): run_main('scope')
    def test_fixed_main_refuses_wrong_input_digest_before_runtime(self): run_main('digest')
    def test_fixed_main_refuses_legacy_execute_before_runtime(self): run_main('legacy')
    def test_fixed_main_refuses_partial_execute_before_runtime(self): run_main('partial')
    def test_fixed_main_preserves_original_cut_before_runtime(self): run_main('expired')
    def test_fixed_main_unknown_caller_start_keeps_process_and_scopes_alive(self): run_main('caller-unknown')
    def test_fixed_main_unknown_parent_start_keeps_lifecycle_unclaimed(self): run_main('parent-unknown')
    def test_fixed_main_unknown_vm_start_keeps_lifecycle_unclaimed(self): run_main('vm-unknown')
    def test_fixed_main_interrupted_caller_join_is_consumed_before_lifecycle(self): run_main('caller-join')
    def test_fixed_main_interrupted_parent_join_resumes_without_resend(self): run_main('parent-join')
    def test_fixed_main_cleanup_observation_interrupt_cannot_release_unknown_scopes(self): run_main('observe-interrupt')
    def test_fixed_main_actual_query_failure_stays_failed_and_joins(self): run_main('query-error')
    def test_fixed_main_answer_failure_still_consumes_lifecycle_and_cleanup(self): run_main('answer-error')
    def test_fixed_main_parent_eof_stops_and_reaps_actual_waiting_guest(self): run_main('parent-stop')


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--worker':
        case, relative = sys.argv[2:]
        try: raise SystemExit(child_main(case, relative))
        except SystemExit: raise
        except BaseException:
            (ROOT/relative/'worker-error.log').write_text(traceback.format_exc()); raise
    else: unittest.main()
