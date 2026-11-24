"""Fixed native test: retain actual grant bytes, never fabricate data or time."""
import json
from pathlib import Path
import runpy
import sys
import time
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_control_reader import ControlReader
from harness_guest_session import GuestSession
from harness_guest_broker_execution import GuestBrokerExecution
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_serial_parent import SerialGuestParent
import harness_guest_vm as vm
import harness_private_store as store
from harness_runtime_profile import relative_path


def main():
    script = ROOT/'scripts/harness_serial_broker_worker.py'
    if (len(sys.argv) != 7 or sys.argv[2] not in (
            'pass', 'hold', 'preparation-pass', 'preparation-delay')
            or sys.argv[3:] != ['-I', '-B', '-S', str(script)]
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated serial frame observation required')
    destination, mode = sys.argv[1:3]
    relative_path(destination)
    parent_path, _, name = destination.rpartition('/')
    if not parent_path or name != 'frame-facts.json':
        raise store.Refused('fixed private frame facts required')
    state = {'parent': None, 'data_seen': False, 'held': b'', 'window': None,
             'root_remaining': None, 'cut_is_root': None, 'vm_entries': 0,
             'observer_errors': 0, 'main_exit': None, 'root_guard_refusals': [],
             'preparation_started': None, 'preparation_finished': None,
             'delay_started': None, 'delay_finished': None,
             'disk_verified_bytes': 0, 'disk_verify_seconds': None}
    native_init, native_receive = SerialGuestParent.__init__, ControlReader.receive
    native_vm = GuestBrokerExecution._execute_vm
    native_check = GuestBrokerInputs.check_preparation
    native_guest, native_verify = GuestSession.__init__, vm.verify_fd

    def prepare(owner, *args, **options):
        if hasattr(owner, '_stack'):
            return native_guest(owner, *args, **options)
        state['preparation_started'] = time.monotonic()
        result = native_guest(owner, *args, **options)
        state['preparation_finished'] = time.monotonic()
        if mode == 'preparation-delay':
            # Fixed labeled preparation latency, after real held disk pinning.
            # Original Node/root clocks and all checks remain untouched.
            state['delay_started'] = time.monotonic()
            time.sleep(5.1)
            state['delay_finished'] = time.monotonic()
        return result

    def verify(*args, **options):
        started = time.monotonic()
        result = native_verify(*args, **options)
        if state['preparation_finished'] is None:
            state['disk_verified_bytes'] += result['bytes']
            state['disk_verify_seconds'] = time.monotonic()-started
        return result

    def initialize(owner, *args, **options):
        native_init(owner, *args, **options)
        state['parent'] = owner

    def receive(reader, *args, **options):
        data = native_receive(reader, *args, **options)
        parent = state['parent']
        if (parent is not None and reader is parent._reader and data
                and not state['data_seen'] and parent._execution_inputs is not None
                and not parent._execution_received):
            state['data_seen'] = True
            started = time.monotonic()
            state['window'] = options['deadline']-started
            state['root_remaining'] = parent.deadline-started
            state['cut_is_root'] = options['deadline'] == parent.deadline
            if mode == 'hold':
                if len(data) <= 1:
                    state['observer_errors'] += 1  # Invalid fault, never claim it passed.
                else:
                    state['held'] = data[1:]
                    return data[:1]  # Original first byte; no grant/result is manufactured.
        return data

    def check(owner):
        try:
            return native_check(owner)
        except store.Refused as error:
            parent = state['parent']
            if (parent is not None and owner is parent._execution_inputs
                    and state['data_seen'] and time.monotonic() >= parent.deadline
                    and not state['root_guard_refusals']):
                frames, current = [], error.__traceback__
                while current is not None:
                    code = current.tb_frame.f_code
                    frames.append([Path(code.co_filename).name, code.co_name, current.tb_lineno])
                    current = current.tb_next
                state['root_guard_refusals'].append(frames)
            raise

    def execute(owner, *args, **options):
        state['vm_entries'] += 1
        return native_vm(owner, *args, **options)

    sys.argv = [str(script)]
    try:
        with patch.object(GuestBrokerInputs, 'check_preparation', check), \
                patch.object(GuestSession, '__init__', prepare), \
                patch.object(vm, 'verify_fd', verify), \
                patch.object(SerialGuestParent, '__init__', initialize), \
                patch.object(ControlReader, 'receive', receive), \
                patch.object(GuestBrokerExecution, '_execute_vm', execute):
            runpy.run_path(str(script), run_name='__main__')
    except SystemExit as error:
        state['main_exit'] = error.code
        raise
    finally:
        parent = state['parent']
        startup = None if parent is None else parent._startup
        facts = {key: state[key] for key in (
            'data_seen', 'window', 'root_remaining', 'cut_is_root',
            'vm_entries', 'observer_errors', 'main_exit', 'root_guard_refusals',
            'preparation_started', 'preparation_finished', 'delay_started',
            'delay_finished', 'disk_verified_bytes', 'disk_verify_seconds')}
        facts.update(mode=mode, held_bytes=len(state['held']),
            reason=None if parent is None else parent.reason,
            execution_received=parent is not None and parent._execution_received,
            execution_taken=parent is not None and parent._execution_taken,
            reader_joined=parent is not None and parent.reader_closed,
            slots_claimed=None if startup is None else startup._claimed,
            startup_finished=startup is not None and startup._finished,
            slots_closed=startup is not None and all(
                slot._closed and slot._bridge is None and slot._reply._fd == -1
                for slot in startup._slots))
        # Data only, after original main/root cleanup. No held bytes or credentials.
        with store.Directory.root() as root, root.walk(parent_path, private=True) as directory:
            directory.create_file(name, json.dumps(facts).encode(), maximum=2048)


if __name__ == '__main__':
    main()
