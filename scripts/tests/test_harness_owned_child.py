import ctypes
from contextlib import contextmanager
import errno
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import traceback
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
    @contextmanager
    def exit_visibility_transition(self, fresh, *, term_errno=errno.EPERM):
        child, signals, queries, phase = fake_child(), [], [], {"exited": False}
        def sent(pid, number):
            self.assertEqual(pid, child.pid)
            self.assertIsNone(child.returncode, "no signal after reaping")
            signals.append(number)
            if number == signal.SIGKILL:
                phase["exited"] = True
            raise PermissionError(term_errno if number == signal.SIGTERM else errno.EPERM,
                                  "controlled exit visibility transition")
        def query(pid, values, _size):
            self.assertEqual(pid, child.pid)
            self.assertIsNone(child.returncode, "census must retain the original PID")
            count, pids, error = (1, [child.pid, 0], 0) if not queries else fresh
            queries.append((count, pids, error))
            values[0], values[1] = pids
            ctypes.set_errno(error)
            return count
        def wait(*, timeout):
            self.assertLessEqual(timeout, 1, "the original reap budget stays bounded")
            self.assertEqual(signals, [signal.SIGTERM, signal.SIGKILL])
            child.returncode = 0
        child.wait.side_effect = wait
        library = mock.Mock(); library.proc_listpgrppids.side_effect = query
        with mock.patch.object(owned.sys, "platform", "darwin"), \
                mock.patch.object(owned, "exited_unreaped", side_effect=lambda _child: phase["exited"]), \
                mock.patch.object(owned.os, "killpg", side_effect=sent), \
                mock.patch.object(owned.ctypes, "CDLL", return_value=library):
            yield child, signals, queries

    def test_transitional_term_requires_fresh_confirmation_before_reaping(self):
        with self.exit_visibility_transition((1, [987654, 0], 0)) as (child, signals, queries):
            owned.kill_and_reap(child, grace=0)
        self.assertEqual(queries, [(1, [child.pid, 0], 0), (1, [child.pid, 0], 0)])
        self.assertEqual(signals, [signal.SIGTERM, signal.SIGKILL])
        child.wait.assert_called_once()
        self.assertEqual(child.returncode, 0)

    def test_transitional_term_keeps_refusal_without_fresh_exact_census(self):
        for fresh in ((2, [987654, 123], 0), (0, [0, 0], 0),
                      (1, [123, 0], 0), (1, [987654, 0], errno.EPERM), (-1, [0, 0], 0)):
            with self.subTest(fresh=fresh), self.exit_visibility_transition(fresh) as (child, _signals, queries):
                with self.assertRaisesRegex(store.Refused, "signals unconfirmed") as failure:
                    owned.kill_and_reap(child, grace=0)
                self.assertEqual(len(queries), 2)
                self.assertFalse(failure.exception.signal_evidence["term"]["confirmed"])
                self.assertFalse(failure.exception.signal_evidence["term"]["final_confirmation"]["confirmed"])
                child.wait.assert_called_once()
                self.assertEqual(child.returncode, 0)

    def test_real_term_permission_error_is_not_overridden_by_final_kill_proof(self):
        with self.exit_visibility_transition((1, [987654, 0], 0), term_errno=errno.EACCES) as (child, _signals, queries):
            with self.assertRaisesRegex(store.Refused, "signals unconfirmed") as failure:
                owned.kill_and_reap(child, grace=0)
        self.assertEqual(len(queries), 1, "a different TERM error is not this transition")
        self.assertEqual(failure.exception.signal_evidence["term"]["errno"], errno.EACCES)
        child.wait.assert_called_once()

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

    def test_cleanup_refusal_keeps_each_actual_signal_and_census_cause(self):
        child = fake_child()
        def wait(**_kwargs):
            child.returncode = 0
        child.wait.side_effect = wait
        def query(_pid, values, _size):
            values[0], values[1] = child.pid, child.pid + 1
            ctypes.set_errno(0)
            return 2
        library = mock.Mock(); library.proc_listpgrppids.side_effect = query
        with mock.patch.object(owned.sys, "platform", "darwin"), \
                mock.patch.object(owned, "exited_unreaped", return_value=True), \
                mock.patch.object(owned.os, "killpg", side_effect=[
                    PermissionError(errno.EACCES, "TERM refused"),
                    PermissionError(errno.EPERM, "KILL needs census"),
                ]), \
                mock.patch.object(owned.ctypes, "CDLL", return_value=library):
            with self.assertRaisesRegex(store.Refused, "signals unconfirmed") as failure:
                owned.kill_and_reap(child, grace=0)
        evidence = failure.exception.signal_evidence
        self.assertEqual(evidence["term"]["errno"], errno.EACCES)
        self.assertEqual(evidence["kill"]["errno"], errno.EPERM)
        census = evidence["kill"]["census"]
        self.assertTrue(census["leader_exited"])
        self.assertEqual((census["count"], census["errno"], census["pids"]),
                         (2, 0, [child.pid, child.pid + 1]))
        self.assertFalse(evidence["term"]["confirmed"] or evidence["kill"]["confirmed"])
        self.assertEqual(child.returncode, 0)
        child.wait.assert_called_once()
        rendered = "".join(traceback.format_exception(failure.exception))
        self.assertIn('"errno": 13', rendered)
        self.assertIn('"pids": [987654, 987655]', rendered)

    def test_final_eperm_waits_for_exit_visibility_then_exact_census_within_reap_budget(self):
        child, operations, clock = fake_child(), [], [100.0]
        def sent(_pid, number):
            operations.append(number)
            if number == signal.SIGKILL:
                raise PermissionError(errno.EPERM, "exiting owned group")
        def sleep(seconds):
            self.assertIsNone(child.returncode)
            clock[0] += seconds
        def query(pid, values, _size):
            self.assertIsNone(child.returncode)
            self.assertEqual(pid, child.pid)
            operations.append("exact-census")
            values[0], values[1] = pid, 0
            ctypes.set_errno(0)
            return 1
        def wait(*, timeout):
            self.assertGreater(timeout, 0)
            self.assertLess(timeout, 1)
            self.assertAlmostEqual(timeout, 101.0-clock[0])
            operations.append("reap")
            child.returncode = -signal.SIGTERM
        child.wait.side_effect = wait
        library = mock.Mock(); library.proc_listpgrppids.side_effect = query
        with mock.patch.object(owned.sys, "platform", "darwin"), \
                mock.patch.object(owned, "exited_unreaped", side_effect=[False, False, False, True, True]), \
                mock.patch.object(owned.os, "killpg", side_effect=sent), \
                mock.patch.object(owned.ctypes, "CDLL", return_value=library), \
                mock.patch.object(owned.time, "monotonic", side_effect=lambda: clock[0]), \
                mock.patch.object(owned.time, "sleep", side_effect=sleep):
            owned.kill_and_reap(child, grace=0)
        self.assertEqual(operations, [signal.SIGTERM, signal.SIGKILL, "exact-census", "reap"])
        self.assertEqual(child.wait.call_count, 1)

    def test_final_eperm_never_accepts_unseen_exit_or_extra_group_member(self):
        for exits in (False, True):
            child, clock, signals = fake_child(), [100.0], []
            def sent(_pid, number):
                signals.append(number)
                if number == signal.SIGKILL:
                    raise PermissionError(errno.EPERM, "synthetic")
            def wait(*, timeout):
                self.assertGreaterEqual(timeout, 0)
                self.assertLessEqual(timeout, 1)
                if not exits:
                    self.assertEqual(timeout, 0)
                    raise subprocess.TimeoutExpired("owned", timeout)
                child.returncode = -signal.SIGTERM
            child.wait.side_effect = wait
            with self.subTest(exits=exits), \
                    mock.patch.object(owned.sys, "platform", "darwin"), \
                    mock.patch.object(owned, "exited_unreaped", return_value=exits), \
                    mock.patch.object(owned, "only_exited_leader", return_value=False) as census, \
                    mock.patch.object(owned.os, "killpg", side_effect=sent), \
                    mock.patch.object(owned.time, "monotonic", side_effect=lambda: clock[0]), \
                    mock.patch.object(owned.time, "sleep", side_effect=lambda seconds: clock.__setitem__(0, clock[0]+seconds)):
                with self.assertRaisesRegex(store.Refused, "cleanup unconfirmed" if not exits else "signals unconfirmed"):
                    owned.kill_and_reap(child, grace=0)
                self.assertEqual(census.call_count, 1 if exits else 0)
            self.assertEqual(signals, [signal.SIGTERM, signal.SIGKILL])
            self.assertEqual(child.wait.call_count, 1)

    def test_interrupted_reap_cut_capture_still_signals_kill_before_wait(self):
        child, operations = fake_child(), []
        child.wait.side_effect = lambda **_kwargs: operations.append("reap")
        def sent(_pid, number):
            operations.append(number)
        with mock.patch.object(owned, "exited_unreaped", return_value=False), \
                mock.patch.object(owned.os, "killpg", side_effect=sent), \
                mock.patch.object(owned.time, "monotonic", side_effect=[100.0, 100.0, KeyboardInterrupt()]):
            with self.assertRaises(KeyboardInterrupt):
                owned.kill_and_reap(child, grace=0)
        self.assertEqual(operations, [signal.SIGTERM, signal.SIGKILL, "reap"])

    def test_multiple_signal_clock_and_wait_failures_keep_every_original_cause(self):
        for wait_error in (None, OSError('synthetic wait failure'),
                           subprocess.TimeoutExpired('owned synthetic child', 1)):
            child, operations = fake_child(), []
            term_error = KeyboardInterrupt('synthetic TERM interruption')
            clock_error = OSError('synthetic reap-clock failure')
            kill_error = RuntimeError('synthetic KILL interruption')
            def sent(original, number, **_options):
                self.assertIs(original, child)
                self.assertIsNone(child.returncode)
                operations.append(number)
                raise term_error if number == signal.SIGTERM else kill_error
            def waited(*, timeout):
                self.assertEqual(timeout, 1)
                operations.append('reap')
                if wait_error is not None:
                    raise wait_error
                child.returncode = -signal.SIGKILL
            child.wait.side_effect = waited
            with self.subTest(wait=type(wait_error).__name__):
                with mock.patch.object(owned, 'exited_unreaped', return_value=False), \
                        mock.patch.object(owned, 'signal_group', side_effect=sent), \
                        mock.patch.object(owned.time, 'monotonic', side_effect=clock_error):
                    with self.assertRaises(BaseException) as caught:
                        owned.kill_and_reap(child, grace=0)
                expected = (term_error, clock_error, kill_error)
                if wait_error is not None:
                    expected += (wait_error,)
                self.assertIsInstance(caught.exception, BaseExceptionGroup)
                self.assertEqual(caught.exception.exceptions, expected)
                self.assertEqual(operations, [signal.SIGTERM, signal.SIGKILL, 'reap'])
                self.assertEqual(child.wait.call_count, 1)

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
