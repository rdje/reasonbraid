"""Actual typed pipes/readers; no original Node, protected inputs, VM or grant."""
import array
from contextlib import contextmanager
import errno
import json
import os
from pathlib import Path
import resource
import socket
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))

from harness_data_control import FixedDataControl, BOOTSTRAP
from harness_fixture_worker import _read, run_worker
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_source_bridge import prepare_bridge
import harness_private_store as store
from harness_source_fixture_worker import _announce_clock, SOURCE_CLOCK_STARTED
from harness_worker_control import (prepare_channel, write_channel_fd, channel_started,
                                    close_channel, finish_channel)
from harness_worker_parent import ParentWatch


def live():
    result = {}
    for fd in range(256):
        try:
            held = os.fstat(fd)
        except OSError:
            continue
        result[fd] = (held.st_dev, held.st_ino, held.st_mode)
    return result


@contextmanager
def original_control():
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    held = {incoming, node_write, node_read, outgoing}
    saved = os.dup(0)
    for fd in held:
        os.set_blocking(fd, False)
    try:
        os.dup2(bootstrap.fileno(), 0, inheritable=True)
        sender.sendmsg([BOOTSTRAP], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                     array.array('i', [incoming, outgoing]))])
        sender.shutdown(socket.SHUT_WR)
        before = live()
        control = FixedDataControl.from_stdio()
        owned = set(live())-set(before)
        assert len(owned) == 2
        for fd in (incoming, outgoing):
            held.remove(fd)
            os.close(fd)  # Release the original published child-end copies.
        expected = {fd: pin for fd, pin in live().items() if fd not in owned}
        yield control, node_write, node_read, owned
        after = live()
        assert after == expected, (expected, after)
        for fd in owned:
            try: os.fstat(fd)
            except OSError as error: assert error.errno == errno.EBADF
            else: raise AssertionError('typed control import still open')
    finally:
        # A failed case exits its exact isolated process. Do not close guessed
        # imports or retry any possibly reused numeric control descriptor.
        sender.close()
        bootstrap.close()
        for fd in held: os.close(fd)
        os.dup2(saved, 0)
        os.close(saved)


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    with original_control() as (control, node_write, node_read, owned):
        prepare_channel(control)
        started = channel_started(control)
        assert started == control.startup_started <= time.monotonic()
        time.sleep(.02)
        assert channel_started(control) == started  # Consumer entry cannot renew it.
        assert write_channel_fd(control) != control.fileno()
        read_fd = control.fileno()
        read_pin = os.fstat(read_fd)
        if case == 'prepare-clock':
            bridge, peer = socket.socketpair()
            try:
                prepare_bridge(control, bridge)
                try: GuestInputReceiver(control, deadline=time.monotonic()+1)
                except store.Refused as error:
                    assert str(error) == 'dedicated source-rights socket required'
                else: raise AssertionError('data pipe accepted as rights receiver')
                control.check()
                os.write(node_write, b'abc')
                assert _read(control, 3, time.monotonic()+1) == b'abc'
                _announce_clock(control, time.monotonic()+1)
                assert os.read(node_read, len(SOURCE_CLOCK_STARTED)) == SOURCE_CLOCK_STARTED
                finish_channel(control)
                assert os.read(node_read, 1) == b''
            finally:
                bridge.close()
                peer.close()
        elif case == 'prepare-refusal':
            os.write(node_write, b'\x00\x00\x00\x00')
            try: run_worker(control)
            except store.Refused: pass
            else: raise AssertionError('zero-size actual preparation accepted')
            assert os.read(node_read, 1) == b''
        else:
            watcher = (ParentWatch(control, deadline=started+2) if case == 'source-reader'
                       else GuestNoticeParent(control, deadline=started+2))
            try:
                assert watcher.channel is control
                if case == 'source-reader':
                    watcher.arm(deadline=time.monotonic()+1)
                    data = b'actual original reader data'
                    os.write(node_write, len(data).to_bytes(4, 'big')+data)
                    assert watcher.available.wait(1)
                    assert watcher.frame == data and not watcher.cancel.is_set()
                else:
                    os.write(node_write, b'x')
                    assert watcher.cancel.wait(1)
                    assert watcher.reason == 'unexpected_input'
                close_channel(control)
                assert os.read(node_read, 1) == b''
                held = os.fstat(read_fd)
                assert (held.st_dev, held.st_ino) == (read_pin.st_dev, read_pin.st_ino)
            finally:
                watcher.close()  # Actual original join precedes read-FD cleanup.
                finish_channel(control)
        return {'case': case, 'owned': len(owned), 'leftover': 0,
                'startup_origin_retained': True,
                'reader_joined_before_finish': True if case.endswith('reader') else None}


class DataControlConsumerControls(unittest.TestCase):
    def test_actual_pipe_consumers_preserve_roles_clock_reader_and_cleanup(self):
        for case in ('prepare-clock', 'prepare-refusal', 'source-reader', 'guest-reader'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                        cwd=ROOT, capture_output=True, timeout=8)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                value = json.loads(result.stdout)
                print(json.dumps(value, sort_keys=True))
                self.assertEqual(value['owned'], 2)
                self.assertEqual(value['leftover'], 0)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
