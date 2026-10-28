"""Selected native test only: original fixed broker with labeled cleanup faults.

Run the unchanged main/stdio through installed isolated Python. No production
selector, work grant or receipt is created. Observations cannot interrupt the
original reaper: assertions belong to Rust after actual owner consumption.
"""
import json
import os
from pathlib import Path
import runpy
import signal
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
DESTINATION = sys.argv[1] if len(sys.argv) > 1 else ''
sys.path.insert(0, str(ROOT/'scripts'))

from harness_guest_broker_execution import GuestBrokerExecution
import harness_guest_vm as vm
import harness_monitored_worker as monitor
import harness_owned_child as owned
import harness_private_store as store
import harness_runtime_dependencies as runtime
import harness_guest_reply_pipe as reply_pipe
from harness_runtime_profile import relative_path


def record_error(error, message=None):
    """First sanitized driver/main failure only; close every observer descriptor."""
    try:
        destination = DESTINATION
        relative_path(destination)
        parent, _, _ = destination.rpartition('/')
        frames, traceback = [], error.__traceback__ if error is not None else None
        while traceback is not None:
            code = traceback.tb_frame.f_code
            frames.append([Path(code.co_filename).name, code.co_name, traceback.tb_lineno])
            traceback = traceback.tb_next
        facts = {'error_type': type(error).__name__, 'message': message,
                 'frames': frames, 'argv_length': len(sys.argv),
                 'original_path_matches': bool(sys.argv) and sys.argv[-1] == str(ROOT/'scripts/harness_guest_source_broker_worker.py')}
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file('driver-error.json', json.dumps(facts).encode(), maximum=8192)
    except BaseException:
        pass  # diagnostic failure cannot replace original refusal/cleanup


def main():
    script = ROOT/'scripts/harness_guest_source_broker_worker.py'
    if (sys.argv[2:] != ['-I', '-B', '-S', str(script)]
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated native fault invocation required')
    destination = DESTINATION
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'pending-facts.json':
        raise store.Refused('fixed private native facts name required')

    first = store.Refused('injected native pre-signal group/wait uncertainty')
    second = KeyboardInterrupt('injected native cleanup recovery interruption')
    state = {'execution': None, 'child': None, 'calls': 0, 'pins': None,
             'events': [], 'held': [], 'joined_before_retry': False,
             'images_after_wait': False, 'outer_after_images': False,
             'observer_errors': [], 'real_cleanup_confirmed': False,
             'real_cleanup_errors': []}
    native_cleanup, native_signal = owned.kill_and_reap, owned.signal_group
    native_run, native_exit = GuestBrokerExecution.run, vm.Images.__exit__
    native_report = reply_pipe.report_private_error

    def report(message):
        record_error(sys.exception(), message)
        return native_report(message)

    def held_pins():
        try:
            execution = state['execution']
            inputs, guest = execution._inputs, execution._inputs._guest
            images, call = guest._images, execution.turn.exchange.call
            if (inputs._closed or images.closed or call._closed
                    or call._inputs is not inputs or guest._qemu.fd < 0):
                return None
            fds = [inputs._profile.fd, inputs._certificate.fd,
                   guest._work.fd, guest._qemu.fd, *guest._fifos.values(),
                   images.disk_fd, images.disk_read_fd,
                   *(source.fd for source in images.held.values()),
                   call._staged._body.fd, call._certificate.fd]
            pins = []
            for fd in fds:
                held = os.fstat(fd)
                pins.append((fd, held.st_dev, held.st_ino, held.st_mode))
            return pins
        except BaseException as error:
            state['observer_errors'].append({'kind': 'held_pins', 'type': type(error).__name__})
            return None  # record observer failure, never strand actual cleanup

    def signal_group(child, number, **options):
        if child is state['child']:
            state['events'].append({'kind': 'signal', 'number': int(number),
                                    'unreaped': child.returncode is None})
        return native_signal(child, number, **options)

    def cleanup(child, **options):
        arguments = child.args
        target = (isinstance(arguments, list) and arguments
                  and Path(arguments[0]).name == 'qemu-system-aarch64'
                  and '-machine' in arguments and 'virt' in arguments)
        if not target:
            return native_cleanup(child, **options)
        if state['child'] is None:
            state['child'] = child
            wait = child.wait
            def waited(*args, **kwargs):
                state['events'].append({'kind': 'wait', 'unreaped': child.returncode is None})
                result = wait(*args, **kwargs)
                state['events'].append({'kind': 'wait_consumed', 'reaped': child.returncode is not None})
                return result
            child.wait = waited
        state['calls'] += 1
        pins = held_pins()
        if state['calls'] == 1:
            state['pins'] = pins
        state['held'].append(pins is not None and pins == state['pins'])
        if state['calls'] == 1:
            state['events'].append({'kind': 'injected_refusal', 'unreaped': child.returncode is None})
            raise first
        if state['calls'] == 2:
            execution = state['execution']
            state['joined_before_retry'] = not execution.turn._thread.is_alive()
            state['events'].append({'kind': 'injected_interrupt', 'unreaped': child.returncode is None})
            raise second
        try:
            result = native_cleanup(child, **options)
        except BaseException as error:
            state['real_cleanup_errors'].append(type(error).__name__)
            raise
        state['real_cleanup_confirmed'] = True
        return result

    def images_exit(images, kind, error, traceback):
        try:
            return native_exit(images, kind, error, traceback)
        finally:
            child, execution = state['child'], state['execution']
            if child is not None:
                state['images_after_wait'] = (
                    child.returncode is not None and images.closed
                    and images.disk_fd == images.disk_read_fd == -1
                    and all(source.fd == -1 for source in images.held.values()))
                try:
                    inputs, call = execution._inputs, execution.turn.exchange.call
                    state['outer_after_images'] = (
                        not inputs._closed and not call._closed
                        and all(os.fstat(fd).st_ino > 0 for fd in (
                            inputs._profile.fd, inputs._certificate.fd,
                            call._staged._body.fd, call._certificate.fd)))
                except BaseException as error:
                    state['observer_errors'].append({'kind': 'outer_after_images', 'type': type(error).__name__})

    def causes(errors):
        pending, seen = list(errors), set()
        while pending:
            error = pending.pop()
            if id(error) in seen:
                continue
            seen.add(id(error))
            yield error
            if isinstance(error, BaseExceptionGroup):
                pending.extend(error.exceptions)
            if isinstance(error, (monitor.CleanupPending, runtime.PublicCommandCleanupPending)):
                pending.extend(error.errors)
            pending.extend(item for item in (error.__cause__, error.__context__) if item is not None)

    def run(execution):
        state['execution'] = execution
        try:
            return native_run(execution)
        finally:
            child, pending = state['child'], execution.vm_error
            retained = list(causes(execution.errors))
            facts = {
                'faults_injected': True, 'cleanup_calls': state['calls'],
                'held_across_faults': state['held'],
                'joined_before_retry': state['joined_before_retry'],
                'images_after_wait': state['images_after_wait'],
                'outer_after_images': state['outer_after_images'],
                'first_cause_retained': any(item is first for item in retained),
                'second_cause_retained': any(item is second for item in retained),
                'original_pending_child': isinstance(pending, monitor.CleanupPending) and pending.child is child,
                'pending_receipt_unknown': isinstance(pending, monitor.CleanupPending)
                    and pending.receipt['outcome'] == 'cleanup_unknown',
                'result_absent': execution.result is None,
                'original_child_reaped': child is not None and child.returncode is not None,
                'real_cleanup_confirmed': state['real_cleanup_confirmed'],
                'real_cleanup_errors': state['real_cleanup_errors'],
                'observer_errors': state['observer_errors'],
                'signal_order': [event['number'] for event in state['events']
                                 if event['kind'] == 'signal'] == [int(signal.SIGTERM), int(signal.SIGKILL)],
                'events': state['events'],
            }
            # Fresh test-owned directory, one bounded file, no raw errors/output/
            # command/credential/usage. This data grants no cleanup authority.
            with store.Directory.root() as root, root.walk(parent, private=True) as directory:
                directory.create_file(name, json.dumps(facts).encode(), maximum=8192)

    sys.argv = [str(script)]
    with patch.object(owned, 'kill_and_reap', cleanup), \
            patch.object(runtime, 'kill_and_reap', cleanup), \
            patch.object(owned, 'signal_group', signal_group), \
            patch.object(vm.Images, '__exit__', images_exit), \
            patch.object(reply_pipe, 'report_private_error', report), \
            patch.object(GuestBrokerExecution, 'run', run):
        runpy.run_path(str(script), run_name='__main__')


if __name__ == '__main__':
    try:
        main()
    except BaseException as error:
        if not isinstance(error, SystemExit) or error.code:
            record_error(error)
        raise
