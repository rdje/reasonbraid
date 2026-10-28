"""Actual fixed mains/bootstrap; post-entry flows simulated, no Node/VM/provider."""
from contextlib import contextmanager, ExitStack
import array
import json
import os
import select
import time
from pathlib import Path
import socket
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_source_broker_worker as worker
from test_harness_guest_broker_inputs import sources
from test_harness_guest_input_capsule import pair
import harness_private_store as store
from harness_data_control import BOOTSTRAP

ROOT = Path(__file__).resolve().parents[2]

@contextmanager
def reply_pipe():
    reader,writer = os.pipe()
    with os.fdopen(reader,'rb',buffering=0) as read,os.fdopen(writer,'wb',buffering=0) as write:
        yield read,write


@contextmanager
def fixed_control_main(command, *, reply_reader=False):
    """Actual fixed slots/bootstrap; no injected factory, inventory or FD roles.

    Keep the original half-closed bootstrap peer through the exact child wait.
    The caller may replace only the post-entry flow to observe the binding.
    """
    with ExitStack() as held:
        bootstrap, stdin = held.enter_context(pair())
        bridge, peer = held.enter_context(pair())
        incoming, node_write = os.pipe()
        incoming = held.enter_context(os.fdopen(incoming, 'rb', buffering=0))
        node_write = held.enter_context(os.fdopen(node_write, 'wb', buffering=0))
        node_read, outgoing = os.pipe()
        node_read = held.enter_context(os.fdopen(node_read, 'rb', buffering=0))
        outgoing = held.enter_context(os.fdopen(outgoing, 'wb', buffering=0))
        reply_read, reply_write = held.enter_context(reply_pipe())
        os.set_blocking(incoming.fileno(), False)
        os.set_blocking(outgoing.fileno(), False)
        child = subprocess.Popen(command, cwd=ROOT, stdin=stdin, stdout=bridge,
                                 stderr=reply_read if reply_reader else reply_write)
        stdin.close(); bridge.close()
        (reply_read if reply_reader else reply_write).close()
        try:
            count = bootstrap.sendmsg([BOOTSTRAP], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                array.array('i', [incoming.fileno(), outgoing.fileno()]))])
            assert count == len(BOOTSTRAP)
            bootstrap.shutdown(socket.SHUT_WR)
            incoming.close(); outgoing.close()
            if reply_reader:
                # Original broker start must precede the parent's preparation
                # duration calculation. Observe only its fixed data preface.
                deadline = time.monotonic()+3
                data = bytearray()
                while len(data) < len(worker.GUEST_CLOCK_STARTED):
                    remaining = deadline-time.monotonic()
                    assert remaining > 0 and select.select([node_read], [], [], remaining)[0]
                    part = node_read.read(len(worker.GUEST_CLOCK_STARTED)-len(data))
                    assert part, 'guest clock preface closed'
                    data.extend(part)
                assert bytes(data) == worker.GUEST_CLOCK_STARTED
            yield child, node_write, node_read, peer, (reply_write if reply_reader else reply_read)
        finally:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=3)


def observe_fixed_main(test, module, flow, *, reply_reader):
    # The stub begins only after the real main has adopted its exact typed pipe
    # control and reply role. It grants no readiness, protected inputs or work.
    for failure in (False, True):
        code = f"""
import os,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import {module} as worker
from harness_data_control import FixedDataControl
from harness_worker_control import write_channel_fd

def observed(control,*args,**kwargs):
    assert type(control) is FixedDataControl
    control.check()
    reply=kwargs[{'reply_reader' if reply_reader else 'reply_writer'!r}]
    reply.check()
    bridge=kwargs['source_bridge'] if {reply_reader!r} else args[0]
    assert bridge.fileno()==1
    assert os.write(write_channel_fd(control),b'role-bound')==10
    if {failure!r}: raise RuntimeError('controlled post-entry refusal')
    return 'parent_closed'
worker.{flow}=observed
raise SystemExit(worker.main())
"""
        with test.subTest(failure=failure), fixed_control_main(
                [sys.executable, '-I', '-B', '-S', '-c', code], reply_reader=reply_reader) as roles:
            child, _, output, peer, reply = roles
            test.assertEqual(child.wait(timeout=3), 1 if failure else 0)
            test.assertEqual(output.read(), b'role-bound')
            test.assertEqual(peer.recv(1), b'')
            if not reply_reader:
                test.assertEqual(reply.read(), b'fixed private source producer refused\n' if failure else b'')


class GuestSourceBrokerWorkerControls(unittest.TestCase):
    def test_fixed_CLI_flags_pipe_extra_args_and_original_family_only(self):
        script = Path(worker.__file__).resolve()
        for flags, args, status in ((['-I', '-B', '-S'], [], 1), (['-B'], [], 2),
                                     (['-I', '-B', '-S'], ['foreign'], 2)):
            result = subprocess.run([sys.executable, *flags, str(script), *args],
                input=b'not sockets', stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=3)
            self.assertEqual(result.returncode, status)
            self.assertEqual(result.stdout, b'')
            self.assertNotIn(b'Traceback', result.stderr)
        with sources() as (value, work, _, _):
            value['provider']['profile'] = work.relative+'/missing-source-provider.json'
            self.assertFalse((store.ROOT/value['provider']['profile']).exists())
            legacy = {key: item for key, item in value.items() if key != 'provider'}
            legacy.update(protocol=1, kind='prepare_guest')
            for message in (value, legacy):
                with fixed_control_main([sys.executable, '-I', '-B', '-S', str(script)],
                                        reply_reader=True) as roles:
                    child, incoming, outgoing, peer, _ = roles
                    payload = json.dumps(message).encode()
                    frame = len(payload).to_bytes(4, 'big')+payload
                    self.assertEqual(incoming.write(frame), len(frame))
                    self.assertEqual(child.wait(timeout=3), 1)
                    self.assertEqual(outgoing.read(), b'')
                    self.assertEqual(peer.recv(1), b'')  # no source bytes/rights

    def test_actual_control_alias_refuses_without_exit_time_stdout_error(self):
        script = Path(worker.__file__).resolve()
        with pair() as (shared, parent),reply_pipe() as (read_reply,write_reply):
            parent.settimeout(3)
            child = subprocess.Popen([sys.executable, '-I', '-B', '-S', str(script)],
                stdin=shared, stdout=shared, stderr=read_reply)
            shared.close();read_reply.close()
            try:
                _, diagnostic = child.communicate(timeout=3)
                self.assertEqual(child.returncode, 1)  # not stdout finalization exit120
                self.assertIsNone(diagnostic)
                self.assertEqual(parent.recv(1), b'')
            finally:
                if child.poll() is None: child.kill(); child.communicate()

    def test_main_binds_actual_pipe_roles_on_success_and_error(self):
        observe_fixed_main(self, 'harness_guest_source_broker_worker', 'run_execution',
                           reply_reader=True)


if __name__ == '__main__':
    unittest.main()
