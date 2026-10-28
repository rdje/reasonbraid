"""Actual fixed pipe entry/guest readers; protected runtime/Node evidence absent."""
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]
import harness_managed_fixture_worker
import harness_managed_guest_worker
import harness_managed_guest_broker_worker
from test_harness_guest_source_broker_worker import fixed_control_main
from test_harness_guest_worker import offer

MAINS = (
    (harness_managed_fixture_worker, b'RB-SOURCE-CLOCK-1\n', b'fixture'),
    (harness_managed_guest_worker, b'RB-GUEST-CLOCK-1\n', b'guest preparation'),
    (harness_managed_guest_broker_worker, b'RB-GUEST-CLOCK-1\n', b'guest broker'),
)


def read_pipe(pipe, size):
    data = bytearray()
    cut = time.monotonic()+3
    while len(data) < size:
        remaining = cut-time.monotonic()
        assert remaining > 0 and select.select([pipe], [], [], remaining)[0]
        part = pipe.read(size-len(data))
        assert part, 'original pipe closed before fixed data'
        data.extend(part)
    return bytes(data)


def failed_join():
    # Each isolated case adopts slot0 once. All FD inventory occurs inside the
    # existing quiescent factory fixture, never during a live reader borrow.
    from unittest.mock import patch
    import harness_guest_worker as worker
    import harness_private_store as store
    from harness_worker_control import finish_channel
    from test_harness_data_control_consumers import original_control
    watchers = []
    original = worker.ParentWatch
    cause = RuntimeError('controlled unconfirmed reader join')
    preparation = store.Refused('controlled preparation')
    def watch(*args, **kwargs):
        result = original(*args, **kwargs)
        watchers.append(result)
        return result
    with original_control() as (control, _, _, _):
        read_fd = control.fileno()
        with patch.object(worker, 'read_offer', return_value=worker.parse_offer(
                json.dumps(offer(lifetime_ms=2000)).encode())), \
                patch.object(worker, 'GuestSession', side_effect=preparation), \
                patch.object(worker, 'ParentWatch', side_effect=watch), \
                patch.object(original, 'close', side_effect=cause):
            try:
                worker.run_preparation(control)
            except BaseExceptionGroup as error:
                assert error.exceptions == (preparation, cause)
            else:
                raise AssertionError('unconfirmed join returned normally')
        assert len(watchers) == 1 and watchers[0]._thread.is_alive()
        assert control.fileno() == read_fd
        os.fstat(read_fd)  # Exact held borrow only, no concurrent census.
        watchers[0].close()  # Actual original join, then finish is safe.
        assert not watchers[0]._thread.is_alive()
        finish_channel(control)
    print('both original errors retained; unconfirmed join retained read custody; original join consumed before finish')


class ManagedWorkerControls(unittest.TestCase):
    def test_fixed_CLI_requires_isolation_no_arguments_and_original_socket_bootstrap(self):
        for module, _, _ in MAINS:
            for flags, extra, status in ((['-I', '-B', '-S'], [], 1),
                                         (['-B'], [], 2),
                                         (['-I', '-B', '-S'], ['foreign'], 2)):
                with self.subTest(main=module.__name__, flags=flags, extra=extra):
                    result = subprocess.run([sys.executable, *flags, module.__file__, *extra],
                        cwd=ROOT, input=b'not a socket', capture_output=True, timeout=4)
                    self.assertEqual(result.returncode, status)
                    self.assertEqual(result.stdout, b'')
                    self.assertNotIn(b'Traceback', result.stderr)

    def test_all_actual_mains_preface_then_refuse_bad_frame_and_close_owned_pipes(self):
        for module, preface, label in MAINS:
            with self.subTest(main=module.__name__), fixed_control_main(
                    [sys.executable, '-I', '-B', '-S', module.__file__]) as roles:
                child, incoming, outgoing, peer, diagnostic = roles
                self.assertEqual(read_pipe(outgoing, len(preface)), preface)
                self.assertEqual(incoming.write(b'\0\0\0\0'), 4)
                self.assertEqual(child.wait(timeout=3), 1)
                self.assertEqual(outgoing.read(), b'')
                self.assertEqual(peer.recv(1), b'')
                self.assertEqual(diagnostic.read(), b'fixed managed '+label+b' refused\n')

    def test_typed_guest_ready_and_parent_EOF_keep_factory_cut_and_join_before_finish(self):
        # Only protected-session contents are simulated. The actual fixed main,
        # stdio factory, pipe directions, preparation/ready framing, original
        # parent reader, EOF cancellation and exact subprocess wait run unchanged.
        code = r'''
import sys,threading
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_managed_guest_worker as entry
import harness_guest_worker as worker
controls=[]
factory=entry.guest_control

def control():
    original=factory();controls.append(original);return original
entry.guest_control=control
class Session:
    def __init__(self,*args,**kwargs):
        assert kwargs['deadline']==controls[0].startup_started+2
        self.cancel=kwargs['cancel']
    def __enter__(self): return self
    def check(self): pass
    def __exit__(self,*args): assert self.cancel()
worker.GuestSession=Session
status=entry.main()
assert status==0 and controls[0]._fds==[]
assert not any(t.name=='reasonbraid-fixture-parent' for t in threading.enumerate())
raise SystemExit(status)
'''
        with fixed_control_main([sys.executable, '-I', '-B', '-S', '-c', code]) as roles:
            child, incoming, outgoing, _, diagnostic = roles
            self.assertEqual(read_pipe(outgoing, len(b'RB-GUEST-CLOCK-1\n')), b'RB-GUEST-CLOCK-1\n')
            time.sleep(.05)  # Detect a later preparation-entry clock origin.
            payload = json.dumps(offer(lifetime_ms=2000)).encode()
            incoming.write(len(payload).to_bytes(4, 'big')+payload)
            ready = json.loads(read_pipe(outgoing, int.from_bytes(read_pipe(outgoing, 4), 'big')))
            self.assertEqual(ready, {'protocol': 1, 'kind': 'guest_ready', 'scope_id': 'original-scope'})
            incoming.close()
            self.assertEqual(child.wait(timeout=3), 0)
            self.assertEqual(outgoing.read(), b'')
            self.assertEqual(diagnostic.read(), b'')

    def test_unconfirmed_reader_join_retains_exact_read_custody(self):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--failed-join'],
                                cwd=ROOT, capture_output=True, timeout=4)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        print(result.stdout.decode().strip())


if __name__ == '__main__':
    if sys.argv[1:] == ['--failed-join']:
        failed_join()
    else:
        unittest.main()
