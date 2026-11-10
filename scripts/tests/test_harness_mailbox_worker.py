"""Fixed mailbox entrypoint in native children; controlled assets, no runtime."""
import json
import os
from pathlib import Path
import runpy
import select
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_worker as worker
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_startup_channel import CLOCK_STARTED
import harness_mailbox_input_wire as wire
from test_harness_mailbox_input import sample, encode
from test_harness_mailbox_startup import frame
from test_harness_mailbox_startup_wire import preparation
from test_harness_mailbox_work import controlled
from test_harness_serial_broker_worker import roles, exact
from test_harness_serial_startup import live

SCRIPT = ROOT / 'scripts/harness_mailbox_worker.py'


def child_main(case, relative):
    parent = (ROOT / relative).resolve(strict=True)
    assert parent.is_relative_to(ROOT) and parent.stat().st_dev == ROOT.stat().st_dev
    observed, close_faults = [], []
    original_factory = MailboxStartup.from_stdio
    original_close = MailboxProfileSources.close
    def factory():
        owner = original_factory()
        observed.append(owner)
        return owner
    def close(owner):
        original_close(owner)
        if case == 'close-error':
            error = OSError('controlled post-close main failure')
            close_faults.append(error)
            raise error
    with controlled(None, parent, 'original'), \
            patch.object(MailboxStartup, 'from_stdio', side_effect=factory), \
            patch.object(MailboxProfileSources, 'close', close):
        if case == 'provider-error':
            path = parent / 'provider.json'
            value = json.loads(path.read_bytes())
            value['model'] = 'wrong-mailbox-model'
            path.write_text(json.dumps(value))
        sys.argv = [str(SCRIPT)]
        before = live()
        try:
            runpy.run_path(str(SCRIPT), run_name='__main__')
        except SystemExit as result:
            status = result.code
        else:
            raise AssertionError('fixed script did not consume its main result')
        assert len(observed) == 1
        startup = observed[0]
        assert live() == before, 'fixed main left descriptors or changed original stdio'
        assert startup._finished and not startup._receiving and not startup._publishing
        assert not any(os.get_inheritable(fd) for fd in (0, 1, 2))
        assert startup._root._claimed == [False]
        state = startup._sources
        assert state is not None and state.finished
        if state.vm is not None:
            assert state.vm._closed and not state.vm._used and state.vm.result is None
        assert len(close_faults) == (1 if case == 'close-error' else 0)
        assert not (parent / 'credentials/unopened.key').exists()
        assert not list((parent / 'provider-attempts').iterdir())
        record = {'case': case, 'status': status, 'ready': startup._ready_sent,
                  'received_bytes': len(startup.input), 'files_closed': state.finished,
                  'source_primary': state.primary is not None,
                  'calls_claimed': 0, 'vm_started': False, 'leftovers': 0,
                  'close_fault_seen': bool(close_faults)}
        (parent / 'main-control.json').write_text(json.dumps(record, sort_keys=True))
        return status


def main_shape():
    code = '''
import os,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_mailbox_worker as worker
from harness_mailbox_startup import MailboxStartup
def observed(startup):
 assert type(startup) is MailboxStartup
 assert startup._clock_sent and not startup._attempted and startup._sources is None
 assert startup._root._claimed==[False] and startup._root._preparation_attempted
 assert not any(os.get_inheritable(fd) for fd in (0,1,2))
 startup._guard()
 assert startup._control.send(b'BOUND')==5
 return 'parent_closed'
worker.run_preparation=observed
raise SystemExit(worker.main())
'''
    with roles() as (bootstrap, incoming, outgoing, _producer, _reply, publish):
        child = subprocess.Popen([sys.executable, '-I', '-B', '-S', '-c', code], cwd=ROOT,
                                 stdin=bootstrap, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            publish()
            bootstrap.close()  # Only the child retains the receiving bootstrap role.
            report = exact(outgoing, len(CLOCK_STARTED) + 5, time.monotonic() + 5)
            assert report == CLOCK_STARTED + b'BOUND'
            assert child.wait(timeout=5) == 0
            assert outgoing.read() == b''
        finally:
            incoming.close()
            child.wait(timeout=6)


def main_case(case):
    with roles() as (bootstrap, incoming, outgoing, _producer, _reply, publish), \
            tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-main-control-') as temporary:
        parent = Path(temporary)
        relative = parent.relative_to(ROOT).as_posix()
        settings = preparation()
        for key, name in (('runtime_profile', 'runtime.json'), ('provider_profile', 'provider.json'),
                          ('artifacts', 'artifacts'), ('certificate', 'certificate.pem')):
            settings[key] = relative + '/' + name
        data = encode(sample()) + b' ' * 10
        assert len(data) == 413136
        raw = frame(settings) + b''.join(wire.input_frames(settings['scope_id'], data))
        child = subprocess.Popen([sys.executable, '-I', '-B', '-S', __file__, '--main', case, relative],
                                 cwd=ROOT, stdin=bootstrap,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            publish()
            bootstrap.close()  # Only the child retains the receiving bootstrap role.
            cut = time.monotonic() + 8
            assert exact(outgoing, len(CLOCK_STARTED), cut) == CLOCK_STARTED
            remaining = memoryview(raw)
            while remaining:
                assert cut > time.monotonic(), 'fixed-main input deadline'
                if not select.select([], [incoming], [], .05)[1]:
                    continue
                try:
                    count = os.write(incoming.fileno(), remaining)
                except BlockingIOError:
                    continue
                assert count > 0
                remaining = remaining[count:]
            if case == 'provider-error':
                assert select.select([outgoing], [], [], max(0, cut - time.monotonic()))[0]
                assert outgoing.read(1) == b'', 'invalid provider emitted Ready'
            else:
                size = int.from_bytes(exact(outgoing, 4, cut), 'big')
                assert 1 <= size <= 4096
                assert json.loads(exact(outgoing, size, cut)) == {
                    'protocol': 5, 'kind': 'guest_mailbox_ready', 'scope_id': settings['scope_id']}
                if case == 'extra':
                    assert incoming.write(b'x') == 1
            incoming.close()
            expected = 0 if case == 'valid' else 1
            assert child.wait(timeout=6) == expected
            assert outgoing.read() == b''
            record = json.loads((parent / 'main-control.json').read_bytes())
            assert record == {'case': case, 'status': expected, 'ready': case != 'provider-error',
                'received_bytes': 413136, 'files_closed': True, 'source_primary': case == 'provider-error',
                'calls_claimed': 0, 'vm_started': False, 'leftovers': 0,
                'close_fault_seen': case == 'close-error'}
            return record
        finally:
            incoming.close()
            child.wait(timeout=8)


class MailboxFixedWorkerControls(unittest.TestCase):
    def test_actual_fixed_main_bootstrap_clock_and_stdio_before_post_entry_seam(self):
        main_shape()

    def test_actual_entrypoint_complete_preparation_and_failures_consume_native_cleanup(self):
        for case in ('valid', 'provider-error', 'extra', 'close-error'):
            with self.subTest(case=case):
                print(json.dumps(main_case(case), sort_keys=True))

    def test_fixed_flags_arguments_and_wrong_stdio_refuse_without_output(self):
        for flags, args, expected in ((['-B'], [], 2), (['-I', '-B', '-S'], ['foreign'], 2),
                                      (['-I', '-B', '-S'], [], 1)):
            result = subprocess.run([sys.executable, *flags, str(SCRIPT), *args], cwd=ROOT,
                                    input=b'not bootstrap', capture_output=True, timeout=5)
            self.assertEqual(result.returncode, expected)
            self.assertEqual((result.stdout, result.stderr), (b'', b''))

    def test_unexpected_inherited_descriptor_is_refused_without_touching_its_owner(self):
        with tempfile.TemporaryFile(dir=ROOT / 'target') as canary:
            canary.write(b'original inherited canary')
            canary.flush()
            pin = os.fstat(canary.fileno())
            result = subprocess.run([sys.executable, '-I', '-B', '-S', str(SCRIPT)], cwd=ROOT,
                                    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                    pass_fds=(canary.fileno(),), timeout=5)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(os.fstat(canary.fileno()).st_ino, pin.st_ino)
            canary.seek(0)
            self.assertEqual(canary.read(), b'original inherited canary')


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--main':
        raise SystemExit(child_main(sys.argv[2], sys.argv[3]))
    else:
        unittest.main()
