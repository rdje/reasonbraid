import ctypes
import errno
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_owned_child as owned
import harness_private_store as store
from project_env import local_directory


def fake_child():
    child = mock.Mock(spec=owned.ChildProcess)
    child.pid, child.returncode = 987654, None
    return child


class OwnedChildControls(unittest.TestCase):
    def test_signals_precede_the_only_reaping_and_reaped_input_never_signals(self):
        child, operations = fake_child(), []
        def wait(**_kwargs):
            operations.append("reap"); child.returncode = 0; return 0
        child.wait.side_effect = wait
        def sent(pid, sig):
            self.assertIsNone(child.returncode)
            self.assertEqual(pid, child.pid)
            operations.append(sig)
        result = mock.Mock(si_pid=child.pid)
        with mock.patch.object(owned.os, "waitid", return_value=result) as observe, \
                mock.patch.object(owned.os, "killpg", side_effect=sent):
            owned.kill_and_reap(child, grace=0)
        self.assertEqual(operations, [signal.SIGTERM, signal.SIGKILL, "reap"])
        self.assertEqual(observe.call_args.args,
                         (os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT))
        with mock.patch.object(owned.os, "killpg") as send:
            with self.assertRaises(store.Refused):
                owned.kill_and_reap(child, grace=0)
            send.assert_not_called()

    def test_missing_or_changed_ownership_never_signals(self):
        child = fake_child()
        for result in (mock.Mock(si_pid=1), mock.Mock(si_pid=True)):
            with mock.patch.object(owned.os, "waitid", return_value=result), \
                    mock.patch.object(owned.os, "killpg") as send:
                with self.assertRaises(store.Refused):
                    owned.kill_and_reap(child, grace=0)
                send.assert_not_called()
        with mock.patch.object(owned.os, "waitid", side_effect=ChildProcessError), \
                mock.patch.object(owned.os, "killpg") as send:
            with self.assertRaises(store.Refused):
                owned.kill_and_reap(child, grace=0)
            send.assert_not_called()
        for grace in (True, -1, 4, float("nan"), float("inf")):
            with mock.patch.object(owned.os, "killpg") as send:
                with self.assertRaises(store.Refused):
                    owned.kill_and_reap(child, grace=grace)
                send.assert_not_called()
        with mock.patch.object(owned.signal, "getsignal", return_value=signal.SIG_IGN):
            with self.assertRaises(store.Refused):
                owned.available()

    def test_signal_error_is_unknown_and_direct_result_still_consumed(self):
        child = fake_child(); operations = []
        child.wait.side_effect = lambda **_kwargs: operations.append("reap")
        with mock.patch.object(owned, "exited_unreaped", return_value=True), \
                mock.patch.object(owned, "only_exited_leader", return_value=False), \
                mock.patch.object(owned.os, "killpg", side_effect=PermissionError(errno.EPERM, "synthetic")):
            with self.assertRaisesRegex(store.Refused, "signals unconfirmed"):
                owned.kill_and_reap(child, grace=0)
        self.assertEqual(operations, ["reap"])
        child.wait.side_effect = subprocess.TimeoutExpired("trusted", 1)
        with mock.patch.object(owned, "exited_unreaped", return_value=True), \
                mock.patch.object(owned.os, "killpg"):
            with self.assertRaisesRegex(store.Refused, "cleanup unconfirmed"):
                owned.kill_and_reap(child, grace=0)

    def test_darwin_eperm_requires_exact_held_exited_leader_census(self):
        child = fake_child()
        for count, values, error, expected in (
                (1, [child.pid, 0], 0, True), (2, [child.pid, 123], 0, False),
                (0, [0, 0], 0, False), (1, [child.pid, 0], errno.EPERM, False),
                (1, [123, 0], 0, False), (-1, [0, 0], 0, False)):
            def query(pid, buffer, size):
                self.assertEqual(pid, child.pid); self.assertEqual(size, 8)
                buffer[0], buffer[1] = values
                ctypes.set_errno(error)
                return count
            library = mock.Mock(); library.proc_listpgrppids.side_effect = query
            with mock.patch.object(owned.sys, "platform", "darwin"), \
                    mock.patch.object(owned, "exited_unreaped", return_value=True), \
                    mock.patch.object(owned.ctypes, "CDLL", return_value=library):
                self.assertEqual(owned.only_exited_leader(child), expected)
        with mock.patch.object(owned.sys, "platform", "darwin"), \
                mock.patch.object(owned, "exited_unreaped", return_value=False), \
                mock.patch.object(owned.ctypes, "CDLL") as load:
            self.assertFalse(owned.only_exited_leader(child)); load.assert_not_called()
        with mock.patch.object(owned.sys, "platform", "darwin"), \
                mock.patch.object(owned, "exited_unreaped", return_value=True), \
                mock.patch.object(owned.ctypes, "CDLL", side_effect=OSError):
            self.assertFalse(owned.only_exited_leader(child))

    def test_actual_extra_group_member_prevents_zombie_only_exception(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            code = ("import os,signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                    "pid=os.fork(); print(pid,flush=True) if pid else None; "
                    "time.sleep(1) if pid==0 else None")
            child = subprocess.Popen([sys.executable, "-B", "-c", code], cwd=temporary,
                                     env={"PATH": os.defpath, "LANG": "C", "HOME": temporary, "TMPDIR": temporary},
                                     stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL, start_new_session=True)
            try:
                descendant = int(child.stdout.readline(64))
                until = time.monotonic() + 3
                while not owned.exited_unreaped(child):
                    if time.monotonic() >= until:
                        self.fail("trusted leader did not exit")
                    time.sleep(0.01)
                self.assertFalse(owned.only_exited_leader(child))
                if sys.platform == "darwin":
                    library = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
                    query = library.proc_listpgrppids
                    query.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_int]
                    query.restype = ctypes.c_int
                    values = (ctypes.c_int * 2)(); ctypes.set_errno(0)
                    self.assertEqual(query(child.pid, values, ctypes.sizeof(values)), 2)
                    self.assertEqual(ctypes.get_errno(), 0)
                    self.assertEqual(set(values), {child.pid, descendant})
            finally:
                try:
                    if child.returncode is None:
                        owned.kill_and_reap(child, grace=0)
                finally:
                    child.stdout.close()
            until = time.monotonic() + 2
            while True:
                try:
                    os.kill(descendant, 0)
                except ProcessLookupError:
                    break
                if time.monotonic() >= until:
                    self.fail("owned finite descendant remained after cleanup")
                time.sleep(0.01)

    def test_actual_completed_child_keeps_pid_reserved_until_final_signal(self):
        parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            child = subprocess.Popen([sys.executable, "-B", "-c", "pass"], cwd=temporary,
                                     env={"PATH": os.defpath, "LANG": "C", "HOME": temporary, "TMPDIR": temporary},
                                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                     stderr=subprocess.DEVNULL, start_new_session=True)
            real_send, seen = owned.os.killpg, []
            def sent(pid, sig):
                self.assertIsNone(child.returncode)
                seen.append(sig)
                return real_send(pid, sig)
            try:
                until = time.monotonic() + 3
                while not owned.exited_unreaped(child):
                    if time.monotonic() >= until:
                        self.fail("trusted finite child did not exit")
                    time.sleep(0.01)
                self.assertIsNone(child.returncode)
                with mock.patch.object(owned.os, "killpg", side_effect=sent):
                    owned.kill_and_reap(child, grace=0)
                self.assertEqual(seen, [signal.SIGTERM, signal.SIGKILL])
                self.assertEqual(child.returncode, 0)
                with self.assertRaises(ChildProcessError):
                    os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
            finally:
                if child.returncode is None:
                    owned.kill_and_reap(child, grace=0)


if __name__ == "__main__":
    unittest.main()
