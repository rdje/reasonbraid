"""Selected native test only: observe unchanged original guest input checks."""
import json
from pathlib import Path
import runpy
import sys
import time
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_guest_broker_inputs import GuestBrokerInputs
import harness_private_store as store
from harness_runtime_profile import relative_path


def main():
    invocation = sys.argv[2:]
    mains = tuple(str(ROOT/'scripts'/name) for name in (
        'harness_guest_source_broker_worker.py', 'harness_serial_broker_worker.py'))
    if (len(invocation) != 4 or invocation[:3] != ['-I', '-B', '-S']
            or invocation[3] not in mains
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated native guest input observation required')
    script = Path(invocation[3])
    destination = sys.argv[1]
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'execution-input-facts.json':
        raise store.Refused('fixed private native execution input facts required')
    state = {'checks': 0, 'refusals': 0, 'live_refusals': 0,
             'observer_errors': 0, 'main_exit': None}
    native_check = GuestBrokerInputs.check_preparation

    def checked(owner):
        state['checks'] += 1
        try:
            return native_check(owner)
        except store.Refused:
            state['refusals'] += 1
            try:
                if time.monotonic() < owner._deadline and not owner._cancel():
                    state['live_refusals'] += 1
            except BaseException:
                state['observer_errors'] += 1
            raise

    sys.argv = [str(script)]
    try:
        with patch.object(GuestBrokerInputs, 'check_preparation', checked):
            runpy.run_path(str(script), run_name='__main__')
    except SystemExit as error:
        state['main_exit'] = error.code
        raise
    finally:
        # Original main/session/parent cleanup has unwound before bounded data
        # publication. No source bytes, command, key, PID or receipt is emitted.
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file(name, json.dumps(state).encode(), maximum=1024)


if __name__ == '__main__':
    main()
