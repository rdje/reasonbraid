"""Actual harness_startup_rights.py disposition; no Node, runtime, key or VM proof."""
import json
import errno
import os
from pathlib import Path
from contextlib import ExitStack
import resource
import stat
import subprocess
import sys
import time
import unittest
from unittest.mock import patch
import socket

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]

import harness_guest_input_capsule as receiver_module
import harness_private_store as store
from test_harness_guest_input_capsule import sources, pair, send, observe_rights


def live():
    result = {}
    for fd in range(256):
        try:
            held = os.fstat(fd)
        except OSError:
            continue
        result[fd] = ((held.st_dev, held.st_ino, stat.S_IFMT(held.st_mode)),
                      os.get_inheritable(fd))
    return result


def observations():
    # A separate exact child owns this limit and all transferred resources.
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    rows = []
    for case in ('valid', 'extra', 'truncated', 'later', 'pressure', 'after-error'):
        for response in (False, True):
            resource.setrlimit(resource.RLIMIT_NOFILE, (64 if case == 'pressure' else 256, 256))
            with sources() as (_, fds, pins), pair() as (sender, channel):
                receiver = receiver_module.GuestInputReceiver(channel, deadline=time.monotonic()+2)
                encoded = receiver_module.encode_capsule('native_scope', 1, pins)
                before = live()
                expected = {before[fd][0] for fd in fds}
                if case == 'extra':
                    rights = (*fds, fds[0])
                elif case in ('truncated', 'pressure', 'after-error'):
                    rights = fds*8
                else:
                    rights = fds
                if case == 'pressure':
                    pass  # Publish at the actual native receive boundary below.
                elif case == 'later':
                    send(sender, encoded[:1], rights)
                    send(sender, encoded[1:], fds*8)
                else:
                    send(sender, encoded, rights)
                after_send = live()
                capsule = None
                refused = False
                receive_error = None
                peak = []
                def observed(result):
                    peak.append(len(live()))
                    return result
                with ExitStack() as scheduling:
                    if case == 'pressure':
                        native_receive = socket.socket.recvmsg
                        published = []
                        def receive_at_capacity(sock, *args, **kwargs):
                            if not published:
                                available = 64-len(live())
                                assert available > len(receiver_module.ROLES)
                                actual_rights = tuple(fds[index % len(fds)] for index in range(available))
                                send(sender, encoded, actual_rights)
                                published.append(True)
                            return native_receive(sock, *args, **kwargs)
                        # Schedule the real message immediately before recvmsg,
                        # after any receiver-owned directory/spare descriptors.
                        # No framing, rights result, grant or deadline is forged.
                        scheduling.enter_context(patch.object(socket.socket, 'recvmsg', receive_at_capacity))
                        scheduling.enter_context(patch.object(receiver_module.GuestInputReceiver, '_wait',
                            lambda owner, selector: receiver_module.guard(owner._cut, None)))
                    elif case == 'after-error':
                        native_receive = socket.socket.recvmsg
                        def error_after_receive(sock, *args, **kwargs):
                            native_receive(sock, *args, **kwargs)
                            peak.append(len(live()))
                            raise OSError(errno.EIO, 'controlled error after actual receive')
                        scheduling.enter_context(patch.object(socket.socket, 'recvmsg', error_after_receive))
                    reported, inheritance = scheduling.enter_context(observe_rights(observed))
                    try:
                        capsule = (receiver.receive_for_response if response else receiver.receive)()
                    except (store.Refused, OSError) as error:
                        refused = True
                        receive_error = {'type': type(error).__name__, 'errno': getattr(error, 'errno', None)}
                adopted = live()
                if capsule is not None:
                    capsule.check()
                    capsule.close()
                after = live()
                imported = {fd: value for fd, value in adopted.items() if fd not in before}
                leftovers = {fd: value for fd, value in after.items() if fd not in before}
                # Original source handles stay held throughout this comparison.
                if any(value[0] not in expected for value in imported.values()):
                    raise AssertionError('new descriptor has no original source identity')
                if any(after.get(fd) != value for fd, value in before.items()):
                    raise AssertionError('an original held descriptor changed')
                row = {'case': case, 'response': response, 'refused': refused,
                       'new_before_receive': len(set(after_send)-set(before)),
                       'reported': len(reported), 'reported_initially_inheritable': sum(inheritance),
                       'live_after_receive': len(imported), 'leftover_after_close': len(leftovers),
                       'live_inheritable_after_receive': sum(value[1] for value in imported.values()),
                       'hidden_leftover': len(set(leftovers)-set(reported)),
                       'leftover_inheritable': sum(value[1] for value in leftovers.values()),
                       'peak_descriptors': max(peak),
                       'fd_limit': resource.getrlimit(resource.RLIMIT_NOFILE)[0],
                       'receive_error': receive_error}
                # Drain only exact known duplicates in this isolated quiescent
                # test. This is not a concurrent production FD-closing sweep.
                for fd in leftovers:
                    os.close(fd)
                remaining = live()
                row['test_drained'] = all(fd not in remaining for fd in leftovers)
                rows.append(row)
            resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    return {'platform': sys.platform, 'python': sys.version.split()[0],
            'os_release': os.uname().release, 'machine': os.uname().machine, 'rows': rows}


class NativeSourceCapsuleControls(unittest.TestCase):
    def test_actual_receiver_accounts_for_all_imported_rights_and_preserves_originals(self):
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child'],
                                cwd=ROOT, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        value = json.loads(result.stdout)
        print(json.dumps(value, sort_keys=True))
        for row in value['rows']:
            with self.subTest(case=row['case'], response=row['response']):
                self.assertEqual(row['new_before_receive'], 0)
                self.assertEqual(row['refused'], row['case'] != 'valid')
                if row['case'] == 'valid':
                    self.assertEqual(row['live_after_receive'], len(receiver_module.ROLES))
                    self.assertEqual(row['live_inheritable_after_receive'], 0)
                self.assertTrue(row['test_drained'])
                if row['case'] == 'pressure' and value['platform'] == 'darwin':
                    self.assertEqual(row['peak_descriptors'], row['fd_limit'])
                if row['case'] == 'after-error':
                    self.assertEqual(row['receive_error'], {'type':'OSError', 'errno':errno.EIO})
                self.assertEqual(row['leftover_after_close'], 0, row)


if __name__ == '__main__':
    if sys.argv[1:] == ['--child']:
        print(json.dumps(observations(), sort_keys=True))
    else:
        unittest.main()
