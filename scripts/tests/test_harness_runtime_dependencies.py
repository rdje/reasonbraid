"""Native bounded public-command lifecycle and truthful runtime dependency checks."""

from contextlib import contextmanager, nullcontext
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_runtime_dependencies as runtime
from project_env import local_directory


@contextmanager
def fixture():
    parent = local_directory(store.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=parent) as temporary:
        path = Path(temporary)
        with store.Directory.root(path) as root:
            with root.walk("home", create=True, private=True) as work:
                yield path, work


def command(code):
    return [sys.executable, "-B", "-c", code]


class RuntimeDependencyControls(unittest.TestCase):
    def test_bounded_output_is_captured_with_private_home_and_clean_environment(self):
        with fixture() as (_, work), mock.patch.dict(os.environ, {"RB_PARENT_CANARY": "synthetic"}):
            code = ("import os,json; print(json.dumps({'keys':sorted(os.environ),"
                    "'home':os.environ['HOME']==os.getcwd(),"
                    "'tmp':os.environ['TMPDIR']==os.getcwd()}))")
            real_launch, environments = subprocess.Popen, []

            def observed_launch(*args, **kwargs):
                environments.append(kwargs["env"])
                return real_launch(*args, **kwargs)

            with mock.patch.object(runtime.subprocess, "Popen", side_effect=observed_launch):
                stdout, stderr = runtime.bounded_command(command(code), work,
                                                         deadline=time.monotonic() + 3)
            result = json.loads(stdout)
            self.assertEqual(sorted(environments[0]), ["HOME", "LANG", "PATH", "TMPDIR"])
            # Python locale coercion/macOS may add their own derived keys after
            # launch. This is different from inheriting the parent's environment.
            self.assertLessEqual(set(result["keys"]),
                                 {"HOME", "LANG", "PATH", "TMPDIR", "LC_CTYPE", "__CF_USER_TEXT_ENCODING"})
            self.assertNotIn("RB_PARENT_CANARY", result["keys"])
            self.assertTrue(result["home"])
            self.assertTrue(result["tmp"])
            self.assertEqual(stderr, b"")

    def test_preexpired_precancelled_and_unbounded_arguments_start_no_child(self):
        with fixture() as (_, work), mock.patch.object(runtime.subprocess, "Popen") as launch:
            cancelled = threading.Event(); cancelled.set()
            cases = [(time.monotonic() - 1, None), (float("inf"), None), (True, None),
                     (time.monotonic() + 1, cancelled), (time.monotonic() + 1, True)]
            for deadline, cancel in cases:
                with self.assertRaises(store.Refused):
                    runtime.bounded_command(command("print('no')"), work,
                                            deadline=deadline, cancel=cancel)
            for maximum in (True, 0, runtime.MAX_OUTPUT + 1):
                with self.assertRaises(store.Refused):
                    runtime.bounded_command(command("print('no')"), work,
                                            deadline=time.monotonic() + 1, maximum=maximum)
            launch.assert_not_called()

    def test_combined_pipe_limit_nonzero_and_launch_error_refuse(self):
        with fixture() as (_, work):
            for code in ("import os; os.write(1,b'x'*80); os.write(2,b'y'*80)",
                         "raise SystemExit(9)"):
                with self.assertRaises(store.Refused):
                    runtime.bounded_command(command(code), work,
                                            deadline=time.monotonic() + 3, maximum=128)
            with mock.patch.object(runtime.subprocess, "Popen", side_effect=OSError("private diagnostic")):
                with self.assertRaisesRegex(store.Refused, "public command unavailable"):
                    runtime.bounded_command(command("print('no')"), work,
                                            deadline=time.monotonic() + 1)

    def test_timeout_and_midflight_cancel_kill_and_reap_term_ignoring_child(self):
        with fixture() as (path, work):
            real_launch = subprocess.Popen
            children = []
            ready_action = lambda: None

            def launched(*args, **kwargs):
                child = real_launch(*args, **kwargs)
                children.append(child)
                try:
                    # Test-only fixture handshake. Observing a launch is not
                    # proof that the child's signal handler has run. Consume
                    # its atomic marker before the product receives this child.
                    self.assertTrue(select.select([child.stdout], [], [], 3)[0],
                                    "TERM-ignoring fixture did not become ready")
                    self.assertEqual(os.read(child.stdout.fileno(), 5), b"READY")
                    ready_action()
                    return child
                except BaseException:
                    # The launcher still owns a child it has not returned.
                    # Preserve the same held-PID group cleanup contract.
                    try:
                        runtime.kill_and_reap(child)
                    finally:
                        child.stdout.close()
                        child.stderr.close()
                    raise

            code = ("import os,signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                    "os.write(1,b'READY'); time.sleep(30)")
            with mock.patch.object(runtime.subprocess, "Popen", side_effect=launched):
                with self.assertRaisesRegex(store.Refused, "deadline"):
                    runtime.bounded_command(command(code), work,
                                            deadline=time.monotonic() + 0.15)
                cancel = threading.Event()
                timer = threading.Timer(0.1, cancel.set)
                ready_action = timer.start
                try:
                    with self.assertRaisesRegex(store.Refused, "cancelled"):
                        runtime.bounded_command(command(code), work,
                                                deadline=time.monotonic() + 3, cancel=cancel)
                finally:
                    timer.cancel()
                    if timer.ident is not None:
                        timer.join()
            self.assertEqual(len(children), 2)
            for child in children:
                self.assertEqual(child.returncode, -signal.SIGKILL)
                with self.assertRaises(ProcessLookupError):
                    os.kill(child.pid, 0)
            self.assertEqual(list((path / "home").iterdir()), [])

    def test_term_ignoring_control_waits_for_readiness_after_slow_start(self):
        original = command

        def delayed(code):
            return original("import time; time.sleep(0.4); " + code)

        with mock.patch(f"{__name__}.command", side_effect=delayed):
            self.test_timeout_and_midflight_cancel_kill_and_reap_term_ignoring_child()

    def test_term_ignoring_fixture_readiness_failure_reaps_unreturned_child(self):
        original, real_cleanup, cleaned = command, runtime.kill_and_reap, []

        def wrong_marker(_code):
            return original("import time; print('WRONG',flush=True); time.sleep(30)")

        def cleanup(child):
            try:
                return real_cleanup(child)
            finally:
                cleaned.append(child)

        for mode in ("wrong_marker", "readiness_deadline"):
            observation = (mock.patch.object(select, "select", return_value=([], [], []))
                           if mode == "readiness_deadline" else nullcontext())
            with self.subTest(mode=mode), observation, \
                    mock.patch(f"{__name__}.command", side_effect=wrong_marker), \
                    mock.patch.object(runtime, "kill_and_reap", side_effect=cleanup):
                with self.assertRaises(AssertionError):
                    self.test_timeout_and_midflight_cancel_kill_and_reap_term_ignoring_child()
            self.assertEqual(len(cleaned), 1)
            child = cleaned.pop()
            self.assertIsNotNone(child.returncode)
            self.assertTrue(child.stdout.closed and child.stderr.closed)

    def test_exited_leader_leaves_no_term_ignoring_child_holding_pipe(self):
        with fixture() as (path, work):
            code = ("import os,signal,time; pid=os.fork(); "
                    "signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                    "open('child-pid','w').write(str(os.getpid())) if pid==0 else None; "
                    "time.sleep(30) if pid==0 else None")
            with self.assertRaisesRegex(store.Refused, "deadline"):
                runtime.bounded_command(command(code), work,
                                        deadline=time.monotonic() + 0.3)
            pid = int((path / "home/child-pid").read_text())
            until = time.monotonic() + 2
            while True:
                try:
                    os.kill(pid, 0)
                except ProcessLookupError:
                    break
                if time.monotonic() >= until:
                    self.fail("owned descendant was not gone after group cleanup")
                time.sleep(0.01)

    def test_missing_unfixed_or_changed_executable_refuses(self):
        with mock.patch.object(runtime.shutil, "which", return_value=None):
            with self.assertRaises(store.Refused):
                runtime.Executable("qemu-system-aarch64")
        with self.assertRaises(store.Refused):
            runtime.Executable("unfixed")
        # Use the installed public interpreter as a metadata fixture only.
        with mock.patch.object(runtime.shutil, "which", return_value=sys.executable):
            with runtime.Executable("qemu-system-aarch64") as executable:
                executable.check()
                with mock.patch.object(runtime.os, "stat", side_effect=FileNotFoundError):
                    with self.assertRaises(OSError):
                        executable.check()
                fd = executable.fd
            with self.assertRaises(OSError):
                os.fstat(fd)

    def test_provider_curl_is_a_distinct_held_role_and_os_lookup_stays_fixed(self):
        for role,lookup_path in (("curl",os.defpath),("provider-curl",None)):
            with mock.patch.object(runtime.shutil,"which",return_value=sys.executable) as lookup:
                with runtime.Executable(role) as executable:
                    lookup.assert_called_once_with("curl",path=lookup_path)
                    executable.check();fd=executable.fd
                    with mock.patch.object(runtime.os,"stat",side_effect=FileNotFoundError):
                        with self.assertRaises(OSError):executable.check()
                with self.assertRaises(OSError):os.fstat(fd)
        self.assertEqual(runtime.CURL_VERSION,"8.7.1")
        self.assertEqual(runtime.PROVIDER_CURL_VERSION,"8.22.0")
        with mock.patch.object(runtime.shutil,"which",return_value=None):
            with self.assertRaises(store.Refused):runtime.Executable("provider-curl")

    def test_unconfirmed_cleanup_never_qualifies_and_closes_pipes(self):
        with fixture() as (_, work):
            children, real_launch = [], subprocess.Popen

            def launched(*args, **kwargs):
                child = real_launch(*args, **kwargs)
                children.append(child)
                return child

            # Perform real cleanup first; inject uncertainty at its report
            # boundary, never bypass reaping the fixture child.
            real_cleanup = runtime.kill_and_reap

            def uncertain(child):
                real_cleanup(child)
                raise store.Refused("public command cleanup unconfirmed")
            with mock.patch.object(runtime.subprocess, "Popen", side_effect=launched), \
                    mock.patch.object(runtime, "kill_and_reap", side_effect=uncertain):
                with self.assertRaisesRegex(store.Refused, "cleanup unconfirmed"):
                    runtime.bounded_command(command("print('public')"), work,
                                            deadline=time.monotonic() + 3)
            self.assertEqual(children[0].returncode, 0)
            self.assertTrue(children[0].stdout.closed)
            self.assertTrue(children[0].stderr.closed)

    def test_fixed_versions_and_capabilities_are_required_without_workload(self):
        values = {"--version": b"QEMU emulator version 11.1.1\n",
                  "curl": b"curl 8.7.1 trusted-os-test\n", "-accel": b"Accelerators:\nhvf\ntcg\n",
                  "-chardev": b"Available:\npipe\n", "-machine": b"secure virtualization"}
        with fixture() as (_, attempts):
            profile = mock.Mock()
            profile.attempts = attempts
            profile.receipt.return_value = {"profile": "fixed-test-profile"}

            class PublicFixture:
                def __init__(self, name):
                    self.name = name
                def __enter__(self):
                    return self
                def __exit__(self, *args):
                    pass
                def query(self, args, *_args, **_kwargs):
                    if self.name == "curl":
                        return values["curl"]
                    if "-chardev" in args:
                        if args != ["-no-user-config", "-machine", "virt", "-chardev", "help"]:
                            raise store.Refused("explicit ARM machine required")
                        return values["-chardev"]
                    return values[args[1]]

            with mock.patch.object(runtime, "Executable", PublicFixture), \
                    mock.patch.object(runtime.subprocess, "Popen") as launch:
                result = runtime.qualify(profile, deadline=time.monotonic() + 1)
                self.assertFalse(result["launch_qualified"])
                self.assertEqual(result["public_queries"], 5)
                for key, bad in (("--version", b""), ("--version", b"QEMU emulator version 11.2.0\n"),
                                 ("curl", b"curl 9.0.0 other\n"), ("-accel", b"tcg\n"),
                                 ("-chardev", b"socket\n"), ("-machine", b"secure")):
                    previous = values[key]; values[key] = bad
                    try:
                        with self.assertRaises(store.Refused):
                            runtime.qualify(profile, deadline=time.monotonic() + 1)
                    finally:
                        values[key] = previous
                launch.assert_not_called()


if __name__ == "__main__":
    unittest.main()
