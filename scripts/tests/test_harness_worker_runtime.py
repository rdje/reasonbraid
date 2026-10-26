"""One actual installed public query plus synthetic compatibility refusals."""
import json
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_runtime_dependencies as dependencies
import harness_worker_runtime as worker
from test_harness_runtime_dependencies import fixture


def valid():
    return {'implementation': 'cpython', 'version': [3, 11, 0], 'isolated': True,
            'no_site': True, 'ignore_environment': True, 'no_bytecode': True}


class PublicInterpreter:
    raw = json.dumps(valid()).encode()
    after_query = None
    instances = []

    def __init__(self, name):
        self.name = name; self.closed = False; self.changed = False; self.calls = []
        self.path = Path('fixed-public-python')
        self.instances.append(self)
    def query(self, args, work, **kwargs):
        self.calls.append((args, work, kwargs))
        if self.after_query is not None:
            self.after_query()
        return self.raw
    def check(self):
        if self.closed or self.changed:
            raise store.Refused('changed synthetic public interpreter')
    def close(self): self.closed = True


class WorkerRuntimeControls(unittest.TestCase):
    def test_actual_current_interpreter_query_is_isolated_local_and_consumed(self):
        children = []; real = dependencies.subprocess.Popen
        def launched(args, **kwargs):
            self.assertEqual(args[1:5], ['-I', '-B', '-S', '-c'])
            self.assertEqual(args[5], worker.PROBE)
            self.assertEqual(set(kwargs['env']), {'PATH', 'LANG', 'HOME', 'TMPDIR'})
            self.assertEqual(kwargs['env']['HOME'], str(kwargs['cwd']))
            child = real(args, **kwargs); children.append(child); return child
        with fixture() as (root, work), patch.object(dependencies.subprocess, 'Popen', side_effect=launched):
            with worker.WorkerPythonRuntime(work, deadline=time.monotonic() + 5) as runtime:
                self.assertEqual(runtime.path, Path(sys.executable).resolve())
                self.assertEqual(runtime.version, tuple(sys.version_info[:3]))
                self.assertFalse(runtime.receipt()['launch_qualified'])
                self.assertEqual(runtime.receipt()['worker_starts'], 0)
                self.assertNotIn(str(runtime.path), repr(runtime))
            with self.assertRaises(store.Refused): runtime.check()
            self.assertEqual(list((root / 'home').iterdir()), [])
        self.assertEqual(len(children), 1)
        self.assertEqual(children[0].returncode, 0)
        self.assertTrue(children[0].stdout.closed and children[0].stderr.closed)

    def test_foreign_old_malformed_duplicate_or_nonisolated_metadata_closes_without_retry(self):
        cases = [b'not JSON', b'x' * 1025, b'{"implementation":"cpython","implementation":"cpython"}']
        for field, value in [('implementation', 'pypy'), ('version', [3, 10, 9]), ('version', [3, 11, True]),
                             ('version', [4, 0, 0]), ('no_site', False), ('isolated', 1), ('extra', True)]:
            result = valid(); result[field] = value; cases.append(json.dumps(result).encode())
        for raw in cases:
            with self.subTest(raw=raw[:32]), fixture() as (_, work), patch.object(worker, 'Executable', PublicInterpreter), \
                    patch.object(PublicInterpreter, 'raw', raw):
                with self.assertRaisesRegex(store.Refused, '^protected worker interpreter refused$'):
                    worker.WorkerPythonRuntime(work, deadline=time.monotonic() + 1)
                actual = PublicInterpreter.instances[-1]
                self.assertTrue(actual.closed)
                self.assertEqual(len(actual.calls), 1)

    def test_cancelled_expired_nonfinite_or_far_deadline_opens_no_runtime(self):
        cancelled = threading.Event(); cancelled.set()
        cases = [(time.monotonic() - 1, None), (True, None), (float('inf'), None),
                 (time.monotonic() + 20, None), (time.monotonic() + 1, cancelled)]
        for deadline, cancel in cases:
            with self.subTest(deadline=deadline), fixture() as (_, work), patch.object(worker, 'Executable') as executable:
                with self.assertRaises(store.Refused):
                    worker.WorkerPythonRuntime(work, deadline=deadline, cancel=cancel)
                executable.assert_not_called()

    def test_cancellation_or_runtime_change_during_query_refuses_and_closes(self):
        for change in ('cancel', 'runtime'):
            with fixture() as (_, work), patch.object(worker, 'Executable', PublicInterpreter):
                cancel = threading.Event()
                def altered():
                    if change == 'cancel': cancel.set()
                    else: PublicInterpreter.instances[-1].changed = True
                with patch.object(PublicInterpreter, 'after_query', staticmethod(altered)):
                    with self.assertRaises(store.Refused):
                        worker.WorkerPythonRuntime(work, deadline=time.monotonic() + 1, cancel=cancel)
                self.assertTrue(PublicInterpreter.instances[-1].closed)
