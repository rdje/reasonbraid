"""Selected native test only: count original source preparation entries.

Run the unchanged fixed main with its original argv/stdio and public runtimes.
No production selector or constructor result is supplied by this observer.
"""
import json
from pathlib import Path
import runpy
import sys
import time
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import harness_private_store as store
import harness_worker_session as session
from harness_runtime_profile import relative_path


def main():
    script = ROOT/'scripts/harness_source_fixture_worker.py'
    if (len(sys.argv) != 6 or sys.argv[2:] != ['-I', '-B', '-S', str(script)]
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated native input observation required')
    destination = sys.argv[1]
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'input-facts.json':
        raise store.Refused('fixed private native input facts required')
    state = {'python_entries': 0, 'transport_entries': 0,
             'credential_entries': 0, 'credential_reads': 0, 'main_exit': None,
             'session_refusals': 0, 'live_session_refusals': 0, 'observer_errors': 0}

    def counted(kind, original):
        def initialize(owner, *args, **kwargs):
            state[kind] += 1
            try:
                return original(owner, *args, **kwargs)
            finally:
                if kind == 'credential_entries':
                    try:
                        state['credential_reads'] += owner.reads
                    except BaseException:
                        state['observer_errors'] += 1
        return initialize

    native_check = session.FixtureWorkerSession.check

    def checked(owner):
        try:
            return native_check(owner)
        except store.Refused:
            state['session_refusals'] += 1
            try:
                if (time.monotonic() < owner.deadline
                        and (owner.cancel is None or not owner.cancel.is_set())):
                    state['live_session_refusals'] += 1
            except BaseException:
                state['observer_errors'] += 1
            raise

    sys.argv = [str(script)]
    try:
        with patch.object(session.WorkerPythonRuntime, '__init__',
                          counted('python_entries', session.WorkerPythonRuntime.__init__)), \
                patch.object(session.transport.FixtureRuntime, '__init__',
                             counted('transport_entries', session.transport.FixtureRuntime.__init__)), \
                patch.object(session.CredentialLease, '__init__',
                             counted('credential_entries', session.CredentialLease.__init__)), \
                patch.object(session.FixtureWorkerSession, 'check', checked):
            runpy.run_path(str(script), run_name='__main__')
    except SystemExit as error:
        state['main_exit'] = error.code
        raise
    finally:
        # Main has unwound its actual source/session/control cleanup. Bounded
        # observations contain no command, source bytes, key or usage authority.
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file(name, json.dumps(state).encode(), maximum=1024)


if __name__ == '__main__':
    main()
