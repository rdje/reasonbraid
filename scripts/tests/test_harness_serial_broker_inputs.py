"""Actual startup and protected inputs; no VM/provider/key/query qualification.

Subjects: harness_guest_broker_inputs.py, harness_serial_startup.py,
harness_serial_broker.py. Each case gets one isolated quiescent startup actor.
"""
import array
from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
from harness_guest_broker_inputs import GuestBrokerInputs
import harness_private_store as store
from harness_serial_startup import SerialStartup, BOOTSTRAP
from test_harness_guest_broker_inputs import sources


@contextmanager
def native_startup():
    """Own original fixture ends; yield the actual product factory result."""
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    original_fds = [incoming, node_write, node_read, outgoing]
    bridges, peers, rights = [], [], [incoming, outgoing]
    owner = None
    try:
        for _ in range(2):
            bridge, peer = socket.socketpair()
            bridge.setblocking(False)
            bridges.append(bridge)
            peers.append(peer)
            reply, writer = os.pipe()
            original_fds.extend((reply, writer))
            rights.extend((bridge.fileno(), reply))
        for fd in original_fds: os.set_blocking(fd, False)
        os.dup2(bootstrap.fileno(), 0, inheritable=True)
        sender.sendmsg([BOOTSTRAP+b'\x02'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                            array.array('i', rights))])
        sender.shutdown(socket.SHUT_WR)
        owner = SerialStartup.from_stdio()
        yield owner
    finally:
        if owner is not None: owner.finish()
        sender.close()
        bootstrap.close()
        for bridge in bridges: bridge.close()
        for peer in peers: peer.close()
        for fd in original_fds: os.close(fd)
        os.dup2(saved, 0)
        os.close(saved)


def run_case(case):
    with native_startup() as startup, sources() as (value, work, profile, attempts):
        value.update(protocol=3, kind='prepare_guest_serial_broker')
        # A short contained wire lifetime exposes attempted local reanchoring.
        value['lifetime_ms'] = value['provider']['lifetime_ms'] = 1000
        deadline = startup.startup_started+1
        cancel = threading.Event()
        if case in ('malformed', 'malformed-close-error'): value['command'] = 'foreign'
        elif case == 'expired': deadline = time.monotonic()-1
        elif case == 'renewed': deadline = startup.startup_started+1.1
        elif case == 'cancelled': cancel.set()
        payload = json.dumps(value).encode()
        actual = [startup.control.fileno(), startup.control.write_fileno()]
        for slot in startup._slots: actual.extend((slot.bridge.fileno(), slot.reply_reader._fd))
        pins = {fd: (os.fstat(fd).st_dev, os.fstat(fd).st_ino) for fd in actual}
        opened = []
        native_open = os.open
        def opening(name, *args, **kwargs):
            if name == 'api-key.json': opened.append(name)
            return native_open(name, *args, **kwargs)
        with patch.object(os, 'open', side_effect=opening):
            if case in ('valid', 'duplicate', 'stopped'):
                owner = GuestBrokerInputs.from_serial_startup(payload, startup,
                    deadline=deadline, cancel=cancel.is_set)
                try:
                    assert owner._serial_startup is startup
                    assert owner._control_channel is startup.control
                    assert owner._reply_reader is None and startup._claimed == [False, False]
                    assert owner._deadline == deadline and owner._cancel.__self__ is cancel
                    assert owner.profile.relative == profile.relative
                    assert owner.guest.receipt()['vm_starts'] == 0
                    assert owner.guest.receipt()['provider_requests'] == 0
                    assert len(os.listdir(attempts.fd)) == 1
                    protected = [owner.profile.fd, owner.certificate.fd, owner.reader._fd,
                                 owner.guest._work.fd, *owner.guest._fifos.values()]
                    if case == 'duplicate':
                        assert_refused(lambda: GuestBrokerInputs.from_serial_startup(
                            payload, startup, deadline=deadline, cancel=cancel.is_set))
                        assert len(os.listdir(attempts.fd)) == 1
                    elif case == 'stopped':
                        startup.close()
                    if case != 'valid':
                        assert_refused(owner.check_preparation)
                        owner.check()  # Original input metadata still inspectable.
                    else:
                        owner.check_preparation()
                    owner.close()
                    for fd in protected:
                        try: os.fstat(fd)
                        except OSError: pass
                        else: raise AssertionError('protected input remained open')
                finally:
                    owner.close()
            else:
                if case == 'malformed-close-error':
                    cleanup = KeyboardInterrupt('controlled outer close interruption')
                    native_stop = SerialStartup.close
                    def stop(original):
                        assert original is startup
                        native_stop(original)
                        raise cleanup
                    with patch.object(SerialStartup, 'close', new=stop):
                        try:
                            GuestBrokerInputs.from_serial_startup(payload, startup,
                                deadline=deadline, cancel=cancel.is_set)
                        except BaseExceptionGroup as error:
                            assert len(error.exceptions) == 2
                            assert type(error.exceptions[0]) is store.Refused
                            assert error.exceptions[1] is cleanup
                        else: raise AssertionError('simultaneous causes lost')
                else:
                    assert_refused(lambda: GuestBrokerInputs.from_serial_startup(
                        payload, startup, deadline=deadline, cancel=cancel.is_set))
                assert os.listdir(attempts.fd) == []
                assert startup._stopped and startup._preparation_attempted
                assert_refused(lambda: GuestBrokerInputs.from_serial_startup(
                    payload, startup, deadline=startup.startup_started+1, cancel=lambda: False))
            assert not opened
        # Input closure/failure never drains root's borrowed read/slot owners.
        for fd, pin in pins.items():
            if startup._stopped and fd == actual[1]:
                continue  # close() explicitly claims the control write direction.
            assert (os.fstat(fd).st_dev, os.fstat(fd).st_ino) == pin
        assert startup._claimed == [False, False]
        startup.finish()
        for fd in actual:
            try: os.fstat(fd)
            except OSError: pass
            else: raise AssertionError('root import remained open after joined finish')
        return {'case':case,'slots_claimed':0,'vm_starts':0,'provider_requests':0,
                'key_opens':0,'original_startup_retained_until_finish':True}


def assert_refused(operation):
    try: operation()
    except store.Refused: return
    raise AssertionError('expected fixed serial preparation refusal')


class SerialBrokerInputControls(unittest.TestCase):
    def test_actual_startup_bound_input_lifetime_attempt_and_cleanup(self):
        for case in ('valid','duplicate','stopped','malformed','malformed-close-error',
                     'expired','renewed','cancelled'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable,'-I','-B','-S',__file__,'--child',case],
                                        cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())
                self.assertEqual(json.loads(result.stdout)['slots_claimed'],0)

    def test_foreign_startup_refuses_without_borrowing_or_closing_it(self):
        class Foreign:
            def close(self): raise AssertionError('unknown owner closed')
        with self.assertRaises(store.Refused):
            GuestBrokerInputs.from_serial_startup(b'{}',Foreign(),deadline=time.monotonic()+1,
                                                cancel=lambda:False)


if __name__ == '__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
