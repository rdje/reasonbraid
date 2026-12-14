"""Subjects: run_local_server.py."""

import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest


ROOT = Path(__file__).resolve().parents[2]
GUARD = ROOT / "deploy" / "run_local_server.py"
SERVER = """
import json, os, signal, subprocess, sys
from pathlib import Path

sidecar = subprocess.Popen([sys.executable, '-c', 'import signal; signal.pause()'])
path = Path(sys.argv[1])
pending = path.with_suffix('.pending')
pending.write_text(json.dumps([os.getpid(), sidecar.pid]))
pending.replace(path)
signal.pause()
"""


class LocalServerLifetimeTest(unittest.TestCase):
    def test_exact_server_group_stops_at_each_lifetime_boundary(self):
        target = ROOT / "target"
        target.mkdir(exist_ok=True)
        for boundary, status in (("server_exit", 128 + signal.SIGKILL), ("owner_exit", 0), ("reload", 0)):
            with self.subTest(boundary=boundary), tempfile.TemporaryDirectory(dir=target, prefix="local-lifetime-") as temp:
                self.exercise(Path(temp), boundary, status)

    def exercise(self, directory, boundary, expected_status):
        endpoint = directory / "owner"
        os.mkfifo(endpoint, 0o600)
        writer = os.open(endpoint, os.O_RDWR | os.O_NONBLOCK)
        registration = directory / "processes.json"
        independent = subprocess.Popen([sys.executable, "-c", "import signal; signal.pause()"],
                                       start_new_session=True)

        def launch():
            return subprocess.Popen([sys.executable, "-B", GUARD, endpoint, sys.executable, "-c", SERVER, registration],
                                    cwd=ROOT, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)

        def children(process):
            deadline = time.monotonic() + 5
            while not registration.is_file() and time.monotonic() < deadline and process.poll() is None:
                time.sleep(0.02)
            self.assertTrue(registration.is_file(), "The server did not register its group.")
            server, sidecar = json.loads(registration.read_text())
            self.assertEqual(os.getpgid(server), server)
            self.assertEqual(os.getpgid(sidecar), server)
            return server

        guardians = []
        try:
            guardian = launch()
            guardians.append(guardian)
            server = children(guardian)
            if boundary == "server_exit":
                os.kill(server, signal.SIGKILL)
            elif boundary == "owner_exit":
                os.close(writer)
                writer = None
            else:
                guardian.terminate()
            self.assertEqual(guardian.wait(timeout=12), expected_status, guardian.stderr.read())
            with self.assertRaises(ProcessLookupError):
                os.killpg(server, 0)
            self.assertIsNone(independent.poll())

            if boundary == "reload":
                registration.unlink()
                replacement = launch()
                guardians.append(replacement)
                successor = children(replacement)
                self.assertNotEqual(server, successor)
                self.assertIsNone(replacement.poll())
                replacement.terminate()
                self.assertEqual(replacement.wait(timeout=12), 0, replacement.stderr.read())
                with self.assertRaises(ProcessLookupError):
                    os.killpg(successor, 0)
        finally:
            if writer is not None:
                os.close(writer)
            independent.terminate()
            independent.wait(timeout=5)
            for guardian in guardians:
                if guardian.poll() is None:
                    guardian.terminate()
                    guardian.wait(timeout=12)
                guardian.stderr.close()
