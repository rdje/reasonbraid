"""Subjects: run_local_host_services.py."""

import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest


ROOT = Path(__file__).resolve().parents[2]
SERVICES = ("pressure", "dispatcher", "watcher", "fleet")
HOST_PROGRAM = """
import json, os, signal, sys
from pathlib import Path

if sys.argv[1] == 'local-services':
    print(json.dumps(['pressure', 'dispatcher', 'watcher', 'fleet']))
else:
    name = sys.argv[1].removeprefix('run-')
    path = Path(__file__).with_name(name)
    pending = path.with_suffix('.pending')
    pending.write_text(str(os.getpid()))
    pending.replace(path)
    signal.pause()
"""
LAUNCH = """
import sys
sys.path.insert(0, 'deploy')
from run_local_host_services import observe_owner, run_host_services
with observe_owner(sys.argv[2]) as stopped:
    sys.exit(run_host_services(sys.argv[1], stopped))
"""


class LocalHostServicesTest(unittest.TestCase):
    def test_owner_exit_reaps_every_configured_host_service(self):
        self.exercise(departure="owner")

    def test_service_exit_reaps_its_siblings(self):
        self.exercise(departure="dispatcher")

    def exercise(self, *, departure):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target, prefix="host-lifetime-") as temporary:
            work = Path(temporary)
            executable = work / "host"
            executable.write_text(f"#!{sys.executable}\n{HOST_PROGRAM}")
            executable.chmod(0o700)
            endpoint = work / "owner"
            os.mkfifo(endpoint, 0o600)
            writer = os.open(endpoint, os.O_RDWR | os.O_NONBLOCK)
            controller = subprocess.Popen([sys.executable, "-B", "-c", LAUNCH, executable, endpoint], cwd=ROOT,
                                          stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            try:
                markers = [work / name for name in SERVICES]
                deadline = time.monotonic() + 5
                while not all(marker.is_file() for marker in markers) and time.monotonic() < deadline:
                    if controller.poll() is not None:
                        break
                    time.sleep(0.02)
                pids = [int(marker.read_text()) for marker in markers]
                for pid in pids:
                    self.assertEqual(os.getpgid(pid), pid)
                if departure == "owner":
                    os.close(writer)
                    writer = None
                    expected = 0
                else:
                    os.kill(pids[SERVICES.index(departure)], signal.SIGTERM)
                    expected = 1
                self.assertEqual(controller.wait(timeout=12), expected, controller.stderr.read())
                for pid in pids:
                    with self.assertRaises(ProcessLookupError):
                        os.killpg(pid, 0)
            finally:
                if writer is not None:
                    os.close(writer)
                if controller.poll() is None:
                    controller.send_signal(signal.SIGTERM)
                    controller.wait(timeout=12)
                controller.stderr.close()
