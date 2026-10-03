"""Guest qualification cannot pass on a dead control or an unsafe asset."""

import copy
import hashlib
import io
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_guest as probe
from project_env import local_directory


def good_report():
    seen = {key: True for key in ("started", "completed", "allowed_input", "state_write",
                                "disk_backed_state", "only_loopback", "only_private_disk",
                                "guest_loopback", "host_path_bound")}
    seen.update({key: False for key in ("host_share", "environment_canary", "host_private_read",
                                       "redirected_read", "host_loopback", "host_gateway")})
    return {"run": {"exit": 0, "timed_out": False, "observations": seen},
            "host_control_living": True, "parent_environment_canary": True,
            "host_requests": ["/positive-before", "/positive-after"],
            "private_canary_unchanged": True}


class GuestProbeControls(unittest.TestCase):
    def test_missing_positives_leaks_and_dead_host_never_qualify(self):
        original = good_report()
        self.assertTrue(probe.qualifies(original))
        for key, value in original["run"]["observations"].items():
            for replacement in (None, not value, int(value)):
                altered = copy.deepcopy(original)
                altered["run"]["observations"][key] = replacement
                with self.subTest(key=key, replacement=replacement):
                    self.assertFalse(probe.qualifies(altered))
        for field in ("host_control_living", "parent_environment_canary", "private_canary_unchanged"):
            altered = copy.deepcopy(original)
            altered[field] = False
            self.assertFalse(probe.qualifies(altered))
        for requests in ([], ["/positive-before"], ["/positive-before", "/", "/positive-after"]):
            altered = copy.deepcopy(original)
            altered["host_requests"] = requests
            self.assertFalse(probe.qualifies(altered))
        for run in (None, [], {"exit": False, "timed_out": False},
                    {**original["run"], "timed_out": True},
                    {**original["run"], "observations": []}):
            self.assertFalse(probe.qualifies({**original, "run": run}))
        with self.assertRaises(ValueError):
            probe.observations(probe.MARKER + "started=true\n" + probe.MARKER + "started=false")
        with self.assertRaises(ValueError):
            probe.observations(probe.MARKER + "started=unknown")

    def test_newc_is_readable_and_guest_archives_never_extract_host_paths(self):
        cpio = shutil.which("cpio")
        if not cpio:
            self.skipTest("optional native cpio format control unavailable; no VM qualification")
        data = probe.newc([("probe", stat.S_IFDIR | 0o700, b""),
                           ("probe/input", stat.S_IFREG | 0o400, b"abc"),
                           ("redirect", stat.S_IFLNK | 0o777, b"probe/input")])
        result = subprocess.run([cpio, "-it"], input=data, capture_output=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(result.stdout.decode().splitlines(), ["probe", "probe/input", "redirect"])
        for name in ("../escape", "/absolute", "safe/../../escape", "nul\0path"):
            with self.assertRaises(ValueError):
                probe.newc([(name, stat.S_IFREG | 0o600, b"no")])
        source = io.BytesIO()
        with tarfile.open(fileobj=source, mode="w:gz") as archive:
            member = tarfile.TarInfo("../escape")
            member.size = 3
            archive.addfile(member, io.BytesIO(b"bad"))
        with self.assertRaises(ValueError):
            probe.tar_entries(source.getvalue())

    def test_asset_digest_and_symlink_refusal_precede_boot(self):
        temporary = local_directory(probe.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=temporary) as name:
            root = Path(name)
            assets = local_directory(root, "target/harness-gateway-probes/assets")
            path = assets / "fixture"
            path.write_bytes(b"verified")
            pin = {"fixture": (8, hashlib.sha256(b"verified").hexdigest())}
            with patch.object(probe, "ROOT", root), patch.object(probe, "ASSETS", pin):
                self.assertEqual(probe.verified_assets(), {"fixture": path})
                path.write_bytes(b"tampered")
                with self.assertRaisesRegex(ValueError, "digest mismatch"):
                    probe.verified_assets()
                path.unlink()
                source = root / "elsewhere"
                source.write_bytes(b"verified")
                path.symlink_to(source)
                with self.assertRaisesRegex(ValueError, "unsafe"):
                    probe.verified_assets()

    def test_timeout_reaps_a_child_that_ignores_termination(self):
        temporary = local_directory(probe.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=temporary) as name:
            work = Path(name)
            code = ("import os,signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                    "print(os.getpid(),flush=True); time.sleep(20)")
            result = probe.bounded_child([sys.executable, "-B", "-c", code],
                                         {"PATH": os.defpath, "TMPDIR": str(work)}, work,
                                         timeout=0.3, term_grace=0.1)
            self.assertTrue(result["timed_out"])
            self.assertEqual(result["exit"], -signal.SIGKILL)
            child_pid = int((work / "stdout").read_text().strip())
            with self.assertRaises(ProcessLookupError):
                os.kill(child_pid, 0)
            report = good_report()
            report["run"].update(result)
            self.assertFalse(probe.qualifies(report))


if __name__ == "__main__":
    unittest.main()
