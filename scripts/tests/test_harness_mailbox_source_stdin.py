"""Actual native custody for harness_mailbox_source_stdin.py; no TLS/Node grant."""
import errno
import json
import os
from pathlib import Path
import resource
import signal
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
import harness_mailbox_source_stdin as stdin
from harness_mailbox_source_startup import MailboxSourceCleanupPending
import harness_monitored_worker as monitor
import harness_runtime_dependencies as dependencies
import harness_private_store as store
from test_harness_mailbox_input_match import bound
from test_harness_mailbox_request_inputs import KEY
from test_harness_mailbox_source_channel import boot, refused
from test_harness_mailbox_source_credential import begin, arguments

CONSUMER = '''import json,os,re,sys,time
data=sys.stdin.buffer.read()
extra=[]
for fd in range(3,256):
 try: os.fstat(fd)
 except OSError: continue
 extra.append(fd)
secret=data.split(b'Bearer ',1)[1][:-2].decode('ascii')
time.sleep(.08)
print(json.dumps({'header_valid':re.fullmatch(rb'header = "Authorization: Bearer [A-Za-z0-9_.+=/-]{8,512}"\\n',data) is not None,'input_bytes':len(data),'secret_in_env':secret in str(os.environ),'extra_fds':extra}))
'''


def limits(root):
    return monitor.Limits(2, 128*1024*1024, min(root.deadline, time.monotonic()+5), output_bytes=1024)


def run(source, work, root, *, code=CONSUMER):
    return monitor._run([sys.executable, '-I', '-B', '-S', '-c', code], work, limits(root),
        strength='monitored', accounting_scope='trusted-direct-process', cancel=root._cancel,
        _stdin_source=source)


def native_job(root, source, work, children, *, pending=False):
    entered, release, done = threading.Event(), threading.Event(), threading.Event()
    results, failures = [], []
    native_launch = monitor.subprocess.Popen
    native_reap = dependencies.kill_and_reap
    def launch(args, **kwargs):
        assert KEY not in str(args)+str(kwargs.get('env'))
        assert kwargs['stdin'] == source._fd and kwargs['pass_fds'] == ()
        child = native_launch(args, **kwargs); children.append(child)
        if not pending: entered.set()
        return child
    def reaping(child):
        entered.set(); assert release.wait(3)
        native_reap(child)
    def invoke():
        try:
            with stdin._native_use(source):
                results.append(run(source, work, root,
                    code=CONSUMER if pending else 'import time;time.sleep(30)'))
        except BaseException as error: failures.append(error)
        finally: done.set()
    patches = [patch.object(monitor.subprocess, 'Popen', side_effect=launch)]
    if pending:
        patches.extend([patch.object(monitor.owned, 'kill_and_reap',
                            side_effect=store.Refused('controlled unconfirmed native cleanup')),
                        patch.object(dependencies, 'kill_and_reap', side_effect=reaping)])
    from contextlib import ExitStack
    with ExitStack() as stack:
        for context in patches: stack.enter_context(context)
        worker = threading.Thread(target=invoke)
        worker.start()
        try:
            assert entered.wait(3)
            assert root._native_active is not None and not done.is_set()
            held = (source._fd, root._header, root._control.fileno())
            try: root.finish()
            except MailboxSourceCleanupPending as owner:
                assert owner.owner is root
                if pending: assert owner.causes[0] is root._native_pending
            else: raise AssertionError('live native scope lost original stdin/material')
            assert root._cancel.is_set() and not root._finished
            assert all(os.fstat(fd) for fd in held)
            assert source._credential._value is not None
        finally:
            release.set(); worker.join(5)
    assert not worker.is_alive() and done.is_set()
    assert root._native_active is None
    assert len(children) == 1 and children[0].returncode is not None
    assert children[0].stdout.closed and children[0].stderr.closed
    if pending:
        assert len(failures) == 1 and not results
        assert isinstance(root._failure, monitor.CleanupPending)
        assert root._failure.child is children[0]
    else:
        assert not failures and results[0][2]['outcome'] == 'cancelled'
    assert os.fstat(source._fd)  # Scope return alone does not close root custody.


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    key = b'K'*512 if case == 'maximum' else KEY.encode()
    payload = stdin.PREFIX+key+stdin.SUFFIX
    children, source, root, expected_error = [], None, None, None
    try:
        with boot(header_bytes=payload) as (root, node_read, node_write, _, _), \
                bound() as (capsule, inputs, relative):
            begin(root, node_read, node_write, inputs, relative)
            credential = root.prepare_credential(capsule, **arguments(inputs))
            if case in ('fill-error', 'mask-error'):
                native_mask = signal.pthread_sigmask
                before = native_mask(signal.SIG_BLOCK, set())
                def masking(how, values):
                    result = native_mask(how, values)
                    if how == signal.SIG_SETMASK: raise KeyboardInterrupt('controlled restored pipe mask')
                    return result
                try:
                    with patch.object(stdin.os, 'write', side_effect=BlockingIOError) if case == 'fill-error' \
                            else patch.object(stdin.signal, 'pthread_sigmask', side_effect=masking):
                        stdin._prepare(credential)
                except (BlockingIOError, KeyboardInterrupt): pass
                else: raise AssertionError('controlled pipe preparation unexpectedly completed')
                source = root._stdin_state
                assert source is not None and not source._complete
                assert source._fd >= 0 and source._writer >= 0
                assert native_mask(signal.SIG_BLOCK, set()) == before
                refused(lambda: stdin._prepare(credential))
            else:
                source = stdin._prepare(credential)
                source.check()
                refused(lambda: stdin._prepare(credential))
                credential.check()
                work = inputs['work']
                if case in ('cancel', 'pending'):
                    native_job(root, source, work, children, pending=case == 'pending')
                elif case in ('close-error', 'close-reuse'):
                    with tempfile.TemporaryFile(dir=ROOT/'target') as canary:
                        native_close, borrowed_fd, foreign = os.close, source._fd, []
                        expected_error = OSError(errno.EIO, 'controlled released stdin close')
                        def close(fd):
                            native_close(fd)
                            if fd == borrowed_fd:
                                if case == 'close-reuse':
                                    os.dup2(canary.fileno(), fd, inheritable=False); foreign.append(fd)
                                raise expected_error
                        try:
                            with patch.object(stdin.os, 'close', side_effect=close):
                                for _ in range(2):
                                    try: root.finish()
                                    except OSError as error: assert error is expected_error
                                    else: raise AssertionError('lost native close error')
                                if foreign:
                                    assert os.path.samestat(os.fstat(foreign[0]), os.fstat(canary.fileno()))
                        finally:
                            for fd in foreign: native_close(fd)
                else:
                    native_launch = monitor.subprocess.Popen
                    def launch(args, **kwargs):
                        assert KEY not in str(args)+str(kwargs['env'])
                        assert kwargs['stdin'] == source._fd and kwargs['pass_fds'] == ()
                        child = native_launch(args, **kwargs); children.append(child); return child
                    if case == 'scope-required':
                        with patch.object(monitor.subprocess, 'Popen') as launch_call:
                            refused(lambda: run(source, work, root)); launch_call.assert_not_called()
                    elif case == 'bad-bindings':
                        with stdin._native_use(source), patch.object(monitor.subprocess, 'Popen') as launch_call:
                            for cancel, deadline, asset in ((None, root.deadline, None),
                                    (threading.Event(), root.deadline, None),
                                    (root._cancel, root.deadline+.1, None), (root._cancel, root.deadline, object())):
                                refused(lambda: monitor._checked_stdin_fd(source, deadline, cancel, asset))
                            errors = []
                            def other_thread():
                                try: monitor._checked_stdin_fd(source, root.deadline, root._cancel, None)
                                except store.Refused: errors.append(True)
                            other = threading.Thread(target=other_thread); other.start(); other.join(2)
                            assert not other.is_alive() and errors == [True]
                            launch_call.assert_not_called()
                    elif case == 'launch-error':
                        with patch.object(monitor.subprocess, 'Popen', side_effect=OSError('controlled launch')):
                            refused(lambda: invoke(source, work, root))
                        assert root._failure is not None and root._native_active is None
                    else:
                        with patch.object(monitor.subprocess, 'Popen', side_effect=launch):
                            out, err, row = invoke(source, work, root)
                        data = json.loads(out)
                        assert data == {'header_valid':True, 'input_bytes':len(payload),
                                        'secret_in_env':False, 'extra_fds':[]}, data
                        assert not err and row['outcome'] == 'completed' and row['child_exit'] == 0
                        assert all(row[name] for name in ('direct_child_reaped', 'group_signals_confirmed',
                                                         'output_complete', 'final_cpu_observed'))
                        assert all(child.returncode == 0 and child.stdout.closed and child.stderr.closed for child in children)
                        credential.check(); source.check()  # Native custody held no current-check mutex.
                    if case != 'scope-required':
                        refused(lambda: invoke(source, work, root))
            held = [fd for fd in (source._fd, source._writer) if fd >= 0]
            if expected_error is None:
                root.finish()
                assert source._closed and source._credential._value is None
                for fd in held:
                    try: os.fstat(fd)
                    except OSError as error: assert error.errno == errno.EBADF
                    else: raise AssertionError('stdin FD survived original cleanup')
    except OSError as error:
        assert expected_error is error and root._finished
    return {'case':case, 'children':len(children), 'all_children_reaped':all(c.returncode is not None for c in children),
            'root_finished':root._finished, 'stdin_closed':source._closed, 'provider_calls':0}


def invoke(source, work, root):
    with stdin._native_use(source):
        return run(source, work, root)


class MailboxSourceStdinControls(unittest.TestCase):
    @unittest.skipUnless(monitor.supported_host(), 'native stdin use requires a qualified monitored worker host')
    def test_actual_private_stdin_native_scope_cancel_and_joined_cleanup(self):
        self.check_cases(('positive', 'maximum', 'scope-required', 'launch-error', 'cancel', 'pending'))

    def test_private_stdin_binding_preparation_and_close_refusals(self):
        self.check_cases(('bad-bindings', 'fill-error', 'mask-error', 'close-error', 'close-reuse'))

    def check_cases(self, cases):
        for case in cases:
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-native-stdin-cache-', dir=ROOT/'target') as cache:
                result = subprocess.run([sys.executable, '-X', 'pycache_prefix='+cache,
                    '-I', '-B', '-S', __file__, '--child', case], cwd=ROOT,
                    capture_output=True, timeout=18)
                self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
                value = json.loads(result.stdout); print(json.dumps(value, sort_keys=True))
                self.assertTrue(value['all_children_reaped'] and value['root_finished'] and value['stdin_closed'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
