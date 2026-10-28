"""Fixed stdio execution; controlled entry inventory/Node/body/VM, no admission proof."""

import array
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import time
import traceback
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_guest_broker_worker as broker
import harness_guest_broker_execution as execution_flow
import harness_guest_source_broker_worker as entry
import harness_guest_session as session
from harness_guest_input_capsule import GuestInputReceiver
from harness_data_control import BOOTSTRAP
from harness_inference_broker import response_frame
import harness_private_store as store
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import sources
from test_harness_guest_broker_response import BODY, wire
from test_harness_guest_execution import report
from test_harness_provider_credentials import frame


def packet(fd, value):
    payload = json.dumps(value).encode()
    data = len(payload).to_bytes(4, 'big')+payload
    assert os.write(fd, data) == len(data)


def exact(fd, size, *, deadline):
    data = bytearray()
    while len(data) < size:
        remaining = deadline-time.monotonic()
        if remaining <= 0 or not select.select([fd], [], [], remaining)[0]:
            raise AssertionError('test pipe deadline')
        part = os.read(fd, size-len(data))
        if not part:
            raise AssertionError('test pipe closed before result')
        data.extend(part)
    return bytes(data)


def receive(fd, *, timeout=8):
    deadline = time.monotonic()+timeout
    size = int.from_bytes(exact(fd, 4, deadline=deadline), 'big')
    return json.loads(exact(fd, size, deadline=deadline))


def child(mode, status_fd):
    with sources() as (value, _, _, _):
        configure(value)
        value['lifetime_ms'] = 500 if mode == 'deadline' else 4000
        value['provider']['lifetime_ms'] = 250 if mode == 'deadline' else 2000
        packet(status_fd, {'phase': 'configuration', 'value': value})
        created, executions, producers = [], [], []
        original_inputs, original_execution = broker.GuestBrokerInputs, broker.GuestBrokerExecution
        original_announce = broker._announce
        original_publish = original_execution.publish_observation
        original_check = original_inputs.check_preparation
        announced_ready, check_interrupted = [False], [False]

        def inputs(*args, **options):
            owner = original_inputs(*args, **options)
            created.append(owner)
            return owner

        def execution(*args, **options):
            owner = original_execution(*args, **options)
            executions.append(owner)
            return owner

        def announced(channel, prepared, deadline):
            original_announce(channel, prepared, deadline)
            announced_ready[0] = True
            if mode == 'immediate-grant':
                assert executions[0]._parent.execution_available.wait(2), 'ready published before execution slot armed'

        def checked(owner):
            if mode == 'cancel-check' and announced_ready[0] and not check_interrupted[0]:
                check_interrupted[0] = True
                packet(status_fd, {'phase': 'preparation-check'})
                assert executions[0]._parent.cancel.wait(2)
            return original_check(owner)

        def publish(owner):
            assert owner._inputs._closed and owner._inputs._guest._closed
            assert owner._turn._closed and not owner._turn._thread.is_alive()
            if mode == 'late-observation':
                clock = SimpleNamespace(monotonic=lambda: owner._inputs._deadline+1)
                with patch.object(execution_flow, 'time', clock):
                    return original_publish(owner)
            return original_publish(owner)

        def producer(qemu, images, work, port, **options):
            owner = created[0]
            guest = owner._guest
            producers.append(True)
            assert (qemu, images, work) == (guest._qemu, guest._images, guest._work)
            assert port == owner.offer.guest.port and options['deadline'] == owner._deadline
            send(owner, frame(owner._profile))
            expected, body = response_frame(200, BODY), bytearray()
            while len(body) < len(expected) and time.monotonic() < owner._deadline:
                try:
                    part = os.read(guest._fifos['inference.in'], len(expected)-len(body))
                except BlockingIOError:
                    time.sleep(0.01)
                else:
                    body.extend(part)
            assert body == expected
            observed = report(guest)
            if mode == 'cancel-vm':
                packet(status_fd, {'phase': 'vm-active'})
                while not options['cancel'].is_set() and time.monotonic() < owner._deadline:
                    time.sleep(0.01)
                assert options['cancel'].is_set()
                observed['child'].update(outcome='cancelled', child_exit=-15)
            return b'{"provider_usage":999}', b'', observed

        with patch.object(broker, 'GuestBrokerInputs', side_effect=inputs), \
                patch.object(entry, 'require_fixed_stdio'), \
                patch.object(broker, 'GuestBrokerExecution', side_effect=execution), \
                patch.object(broker, '_announce', side_effect=announced), \
                patch.object(original_inputs, 'check_preparation', checked), \
                patch.object(original_execution, 'publish_observation', publish), \
                patch.object(session.vm, 'run', side_effect=producer), \
                patch.object(entry.sys, 'argv', ['fixed-source-broker']):
            # This post-entry flow pre-opens fixture owners and inherits a test
            # status FD. Native Node/isolated controls qualify the real inventory;
            # preserve actual isolated flags, physical roles and execution here.
            status = entry.main()
        if executions and executions[0]._observation_attempted:
            try:
                executions[0].publish_observation()
            except store.Refused:
                pass
            else:
                raise AssertionError('original observation send repeated')
        assert all(owner._closed and owner._guest._closed for owner in created)
        assert all(not owner.turn._thread.is_alive() for owner in executions)
        assert all(owner.turn._closed for owner in executions)
        result = executions[0].result if executions else None
        if result is not None:
            assert result.data()['provider_usage'] is None
            assert result.data()['outer_outcome'] is None
        packet(status_fd, {'phase': 'done', 'status': status, 'vm_calls': len(producers),
            'broker_started': bool(executions and executions[0].turn._thread.ident is not None),
            'observed': result is not None})


class GuestSourceExecutionControls(unittest.TestCase):
    def run_child(self, mode):
        control, peer = socket.socketpair()
        publisher, source = socket.socketpair()
        input_read, control_write = os.pipe()
        control_read, output_write = os.pipe()
        os.set_blocking(input_read, False)
        os.set_blocking(output_write, False)
        reply_read, reply_write = os.pipe()
        status_read, status_write = os.pipe()
        process = None
        peer.settimeout(4)
        try:
            process = subprocess.Popen([sys.executable, '-I', '-B', '-S', __file__,
                '--child', mode, str(status_write)], cwd=ROOT, stdin=control,
                stdout=publisher, stderr=reply_read, pass_fds=(status_write,))
            control.close(); publisher.close()
            os.close(reply_read); reply_read = -1
            os.close(status_write); status_write = -1
            configuration = receive(status_read)
            self.assertEqual(configuration['phase'], 'configuration')
            value = configuration['value']
            # Retain the original bootstrap peer, but use only real directional
            # pipes after its one startup rights publication and write EOF.
            count = peer.sendmsg([BOOTSTRAP], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                array.array('i', [input_read, output_write]))])
            self.assertEqual(count, len(BOOTSTRAP))
            peer.shutdown(socket.SHUT_WR)
            os.close(input_read); input_read = -1
            os.close(output_write); output_write = -1
            self.assertEqual(exact(control_read, len(entry.GUEST_CLOCK_STARTED),
                                   deadline=time.monotonic()+4), entry.GUEST_CLOCK_STARTED)
            packet(control_write, value)
            ready = receive(control_read, timeout=4)
            self.assertEqual(ready, {'protocol': 2, 'kind': 'guest_broker_ready',
                                     'scope_id': value['scope_id']})
            if mode == 'no-grant':
                os.close(control_write); control_write = -1
            elif mode == 'cancel-check':
                self.assertEqual(receive(status_read), {'phase':'preparation-check'})
                os.close(control_write); control_write = -1
            elif mode != 'deadline':
                scope = 'foreign-scope' if mode == 'wrong-grant' else value['scope_id']
                grant = json.dumps({'protocol': 2, 'kind': 'execute_guest', 'scope_id': scope}).encode()
                frame_bytes = len(grant).to_bytes(4, 'big')+grant
                self.assertEqual(os.write(control_write, frame_bytes), len(frame_bytes))
                if mode != 'wrong-grant':
                    offered = receive(control_read, timeout=4)
                    self.assertEqual(offered['kind'], 'guest_call')
                    with GuestInputReceiver(source, deadline=time.monotonic()+5).receive() as capsule:
                        capsule.check()
                        self.assertEqual(capsule.scope_id, offered['scope_id'])
                        self.assertEqual(capsule.sequence, offered['sequence'])
                    response = wire()
                    self.assertEqual(os.write(reply_write, response), len(response))
                    os.close(reply_write); reply_write = -1
                    if mode == 'cancel-vm':
                        self.assertEqual(receive(status_read), {'phase': 'vm-active'})
                        os.close(control_write); control_write = -1
                    elif mode == 'late-observation':
                        self.assertTrue(select.select([control_read], [], [], 4)[0])
                        self.assertEqual(os.read(control_read, 1), b'')
                    else:
                        observed = receive(control_read, timeout=4)
                        self.assertEqual(observed, {
                            'protocol':2, 'kind':'guest_execution_observed',
                            'scope_id':value['scope_id'], 'sequence':1,
                            'child_outcome':'completed', 'child_exit':0,
                            'direct_child_reaped':True, 'group_signals_confirmed':True,
                            'output_complete':True, 'input_reverified':True,
                            'original_deadline_applied':True,
                            'stdout_bytes':len(b'{"provider_usage":999}'), 'stderr_bytes':0,
                            'broker_response_delivered':True, 'provider_usage':None,
                            'outer_outcome':None, 'launch_qualified':False})
            result = receive(status_read)
            self.assertEqual(result['phase'], 'done', result)
            process.communicate(timeout=5)
            self.assertEqual(process.returncode, 0)
            return result
        finally:
            for endpoint in (control, peer, publisher, source):
                endpoint.close()
            for fd in (input_read, control_write, control_read, output_write,
                       reply_read, reply_write, status_read, status_write):
                if fd >= 0:
                    os.close(fd)
            if process is not None:
                if process.poll() is None:
                    process.kill()
                process.communicate()

    def test_actual_fixed_main_grant_call_rights_reply_and_joined_vm(self):
        result = self.run_child('normal')
        self.assertEqual(result, {'phase':'done','status':0,'vm_calls':1,
                                  'broker_started':True,'observed':True})

    def test_matching_grant_arriving_before_announce_returns_uses_original_armed_slot(self):
        self.assertEqual(self.run_child('immediate-grant')['vm_calls'], 1)

    def test_no_grant_parent_loss_and_expiry_start_no_vm_or_broker(self):
        for mode in ('no-grant', 'deadline', 'wrong-grant'):
            with self.subTest(mode=mode):
                result = self.run_child(mode)
                self.assertEqual(result['vm_calls'], 0)
                self.assertFalse(result['broker_started'])
                self.assertEqual(result['status'], 0 if mode == 'no-grant' else 1)

    def test_original_parent_loss_reaches_active_vm_and_joins_before_inputs_close(self):
        result = self.run_child('cancel-vm')
        self.assertEqual(result['vm_calls'], 1)
        self.assertTrue(result['observed'])

    def test_late_observation_refuses_without_new_cut_after_original_cleanup(self):
        result = self.run_child('late-observation')
        self.assertEqual(result, {'phase':'done','status':1,'vm_calls':1,
                                  'broker_started':True,'observed':True})

    def test_original_parent_close_during_pregrant_check_is_normal_stop(self):
        result = self.run_child('cancel-check')
        self.assertEqual(result, {'phase':'done','status':0,'vm_calls':0,
                                  'broker_started':False,'observed':False})


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--child':
        status_fd = int(sys.argv[3])
        try:
            child(sys.argv[2], status_fd)
        except BaseException:
            packet(status_fd, {'phase': 'error', 'traceback': traceback.format_exc()})
        finally:
            os.close(status_fd)
    else:
        unittest.main()
