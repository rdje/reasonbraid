"""Isolated native ownership controls for harness_serial_startup.py, unselected."""
import array
import copy
import errno
import json
import os
from pathlib import Path
import resource
import selectors
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import harness_data_control as control
from harness_guest_reply_pipe import GuestReplyReader
import harness_private_store as store
import harness_serial_startup as module
from harness_worker_control import check_channel, channel_started


def live():
    """Read-only census inside the sole isolated startup actor, never a Node."""
    result = {}
    for name in os.listdir('/dev/fd'):
        fd = int(name)
        try:
            held = os.fstat(fd)
        except OSError as error:
            if error.errno == errno.EBADF:
                continue
            raise
        result[fd] = (held.st_dev, held.st_ino, stat.S_IFMT(held.st_mode), held.st_uid)
    return result


def causes(error):
    if isinstance(error, BaseExceptionGroup):
        return [item for nested in error.exceptions for item in causes(nested)]
    return [error]


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    original_fds = [incoming, node_write, node_read, outgoing]
    capacity = 8 if case == 'eight' else (1 if case == 'valid' else 2)
    bridges, peers, replies, writers = [], [], [], []
    for _ in range(capacity):
        bridge, peer = socket.socketpair()
        bridge.setblocking(False)
        bridges.append(bridge)
        peers.append(peer)
        read, write = os.pipe()
        replies.append(read)
        writers.append(write)
        original_fds.extend((read, write))
    for fd in original_fds:
        os.set_blocking(fd, False)
    owner, failures = None, []
    native_close = os.close
    foreign, close_errors, close_calls = [], [], []
    with tempfile.TemporaryFile(dir=ROOT/'target') as canary:
        try:
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            before = live()
            rights = [incoming, outgoing]
            for bridge, reply in zip(bridges, replies, strict=True):
                rights.extend((bridge.fileno(), reply))
            body = module.BOOTSTRAP+bytes((capacity,))
            if case == 'extra': rights.append(incoming)
            elif case == 'missing': rights = []
            elif case == 'alias': rights[-1] = incoming
            elif case == 'swapped': rights[0], rights[1] = rights[1], rights[0]
            elif case == 'blocking': os.set_blocking(replies[0], True)
            elif case == 'prefix': body = b'!'+body[1:]
            elif case == 'count': body = module.BOOTSTRAP+b'\x09'
            elif case == 'partial': body = body[:1]
            first = body[:1] if case == 'later' else body
            sender.sendmsg([first], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                     array.array('i', rights))] if rights else [])
            if case == 'later':
                sender.sendmsg([body[1:]], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                           array.array('i', [incoming]))])
            sender.shutdown(socket.SHUT_WR)
            prior_mask = signal.pthread_sigmask(signal.SIG_BLOCK, set())
            mark_native = os.set_inheritable
            recv_native = socket.socket.recvmsg
            interruption = KeyboardInterrupt('controlled serial mark interruption')
            def mark(fd, flag):
                mark_native(fd, flag)
                if case == 'mark-error' and fd not in before:
                    raise interruption
            def receive(channel, *args):
                data, ancillary, flags, address = recv_native(channel, *args)
                return data, [] if case == 'unreported' else ancillary, flags, address
            with patch.object(os, 'set_inheritable', side_effect=mark), \
                    patch.object(socket.socket, 'recvmsg', new=receive):
                try:
                    owner = module.SerialStartup.from_stdio()
                except BaseException as error:
                    failures = causes(error)
            assert signal.pthread_sigmask(signal.SIG_BLOCK, set()) == prior_mask
            assert not os.get_inheritable(0)
            adopted = live()
            actual = {fd: pin for fd, pin in adopted.items() if fd not in before}
            assert all(adopted.get(fd) == pin for fd, pin in before.items()), ({fd: (pin, adopted.get(fd)) for fd, pin in before.items() if adopted.get(fd) != pin}, [repr(error) for error in failures])
            positive = case in ('valid', 'eight', 'close-reuse', 'reply-close-error', 'failed-claim')
            if positive:
                assert not failures and owner is not None, failures
                assert len(actual) == 2+2*capacity and owner.capacity == capacity
                assert all(not os.get_inheritable(fd) for fd in actual)
                assert type(owner.control) is control.FixedDataControl
                check_channel(owner.control)
                assert owner.startup_started == channel_started(owner.control)
                for operation in (module.SerialStartup, module.SerialSourceSlot,
                                  module.SerialStartup.from_stdio, control.FixedDataControl.from_stdio,
                                  lambda: copy.copy(owner)):
                    try: operation()
                    except (TypeError, store.Refused): pass
                    else: raise AssertionError('recreated fixed startup ownership')
                for sequence in (0, True, 1.0, capacity+1):
                    try: owner.claim_slot(sequence)
                    except store.Refused: pass
                    else: raise AssertionError('invalid slot claim accepted')
                os.write(node_write, b'control input')
                assert owner.control.recv(13) == b'control input'
                assert owner.control.send(b'control output') == 14
                assert os.read(node_read, 14) == b'control output'
                if case == 'failed-claim':
                    held = owner._slots[0]._reply._fd
                    os.set_inheritable(held, True)
                    try: owner.claim_slot(1)
                    except store.Refused: pass
                    else: raise AssertionError('changed flags accepted')
                    assert not owner._claimed[0] and owner._slots[0]._reply._fd == held
                    os.set_inheritable(held, False)
                slots = []
                for sequence, peer, writer in zip(range(1, capacity+1), peers, writers, strict=True):
                    slot = owner.claim_slot(sequence)
                    slots.append(slot)
                    assert slot.sequence == sequence and type(slot.reply_reader) is GuestReplyReader
                    assert slot is owner._slots[sequence-1]  # Root retains issued owners.
                    assert slot.bridge.send(bytes((sequence,))) == 1
                    assert peer.recv(1) == bytes((sequence,))
                    os.write(writer, bytes((sequence+32,)))
                    assert os.read(slot.reply_reader._fd, 1) == bytes((sequence+32,))
                    try: owner.claim_slot(sequence)
                    except store.Refused: pass
                    else: raise AssertionError('used slot reset')
                # Actual selector borrows remain held while close stops new I/O.
                with selectors.DefaultSelector() as selector:
                    selector.register(owner.control.fileno(), selectors.EVENT_READ)
                    selector.register(slots[0].reply_reader._fd, selectors.EVENT_READ)
                    owner.close()
                    assert os.fstat(owner.control.fileno())
                    slots[0].check()
                    try: owner.claim_slot(1)
                    except store.Refused: pass
                    else: raise AssertionError('stopped startup claimed a slot')
                prior_reply = slots[0].reply_reader._fd
                def close(fd):
                    close_calls.append(fd)
                    native_close(fd)
                    if fd in actual and (case == 'close-reuse' or fd == prior_reply):
                        error = OSError(errno.EIO, 'controlled released serial close failure')
                        close_errors.append(error)
                        os.dup2(canary.fileno(), fd, inheritable=False)
                        foreign.append(fd)  # Exact test-created owners, never guessed.
                        raise error
                injected = case in ('close-reuse', 'reply-close-error')
                with patch.object(os, 'close', side_effect=close if injected else native_close):
                    if case == 'reply-close-error':
                        try: slots[0].reply_reader.close()
                        except OSError as error: assert error is close_errors[0]
                        else: raise AssertionError('controlled reply close did not fail')
                    for _ in range(2):
                        try: owner.finish()
                        except BaseException as error:
                            assert injected
                            assert causes(error) == close_errors
                        else:
                            assert not injected
                if injected:
                    # Control write closed before injection; all remaining imports attempted once.
                    assert len(close_errors) == (len(actual)-1 if case == 'close-reuse' else 1)
                    assert len(close_calls) == len(set(close_calls))
                    for fd in foreign:
                        assert os.fstat(fd).st_ino == os.fstat(canary.fileno()).st_ino
                        native_close(fd)
                    foreign.clear()
            else:
                assert owner is None and failures and not actual, (failures, actual)
                if case == 'mark-error':
                    assert interruption in failures
            after = live()
            assert not {fd: pin for fd, pin in after.items() if fd not in before}
            assert all(after.get(fd) == pin for fd, pin in before.items())
            return {'case': case, 'adopted': len(actual), 'refused': bool(failures),
                    'leftovers': 0, 'signal_mask_restored': True, 'originals_unchanged': True}
        finally:
            for fd in foreign: native_close(fd)
            sender.close()
            bootstrap.close()
            for bridge in bridges: bridge.close()
            for peer in peers: peer.close()
            for fd in original_fds: native_close(fd)
            os.dup2(saved, 0)
            native_close(saved)


class SerialStartupControls(unittest.TestCase):
    def test_fixed_factory_and_original_ownership(self):
        for case in ('valid', 'eight', 'extra', 'missing', 'alias', 'swapped', 'blocking',
                     'prefix', 'count', 'partial', 'later', 'unreported', 'mark-error',
                     'failed-claim', 'close-reuse', 'reply-close-error'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                        cwd=ROOT, capture_output=True, timeout=10)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                print(result.stdout.decode().strip())
                self.assertEqual(json.loads(result.stdout)['leftovers'], 0)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
