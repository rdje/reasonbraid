"""Candidate admission never widens production or strands actual children."""
from pathlib import Path
import os
import subprocess
import sys
import unittest
from unittest import mock
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_host_candidate as candidate


class HostCandidateControls(unittest.TestCase):
    def test_already_admitted_or_foreign_platform_refuses_before_launch(self):
        with mock.patch.object(candidate.monitor.subprocess, "Popen") as launch:
            with mock.patch.object(candidate, "actual_profile", return_value="darwin-27.2.1-arm64"), \
                    mock.patch.object(candidate.monitor, "supported_host", return_value=True):
                with self.assertRaises(candidate.store.Refused):
                    candidate.run()
            with mock.patch.object(candidate.sys, "platform", "linux"):
                with self.assertRaises(candidate.store.Refused):
                    candidate.actual_profile()
            launch.assert_not_called()

    def test_cache_population_or_name_replacement_refuses(self):
        relative = "target/harness-gateway-probes/candidate-controls/" + uuid.uuid4().hex
        with candidate.store.Directory.root() as root, \
                root.walk(relative, create=True, private=True) as work:
            with work.walk("cache", create=True, private=True) as cache:
                candidate.empty(cache, root)
                cache.create_file("unexpected", b"cached bytes")
                with self.assertRaises(candidate.store.Refused):
                    candidate.empty(cache, root)
            with work.walk("original", create=True, private=True) as original:
                os.rename("original", "moved", src_dir_fd=work.fd, dst_dir_fd=work.fd)
                work.walk("original", create=True, private=True).close()
                with self.assertRaises(candidate.store.Refused):
                    candidate.empty(original, root)

    def test_counter_failure_joins_actual_child_and_restores_predicate(self):
        relative = "target/harness-gateway-probes/candidate-controls/" + uuid.uuid4().hex
        children = []
        failure = candidate.store.Refused("counter control failed after launch")
        predicate = candidate.monitor.supported_host_profile
        profiles = candidate.monitor.SUPPORTED_HOST_PROFILES
        with candidate.store.Directory.root() as root, \
                root.walk(relative, create=True, private=True) as work:
            def counter_probe():
                arguments = [sys.executable, "-B", str(candidate.store.ROOT /
                    "scripts/probe_harness_monitored_worker.py"), "--worker", "failed"]
                child = candidate.monitor.subprocess.Popen(arguments,
                    cwd=str(candidate.store.ROOT / work.relative),
                    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                    start_new_session=True,
                    env={"PATH": os.defpath, "LANG": "C", "HOME": str(candidate.store.ROOT / work.relative),
                         "TMPDIR": str(candidate.store.ROOT / work.relative)})
                children.append(child)
                raise failure
            with mock.patch.object(candidate, "actual_profile", return_value="darwin-27.2.1-arm64"), \
                    mock.patch.object(candidate.monitor, "supported_host", return_value=False), \
                    mock.patch.object(candidate.metrics, "probe", side_effect=counter_probe):
                with self.assertRaises(candidate.store.Refused) as caught:
                    candidate.run()
        self.assertIs(caught.exception, failure)
        self.assertEqual(len(children), 1)
        self.assertIsNotNone(children[0].returncode)
        self.assertTrue(children[0].stdout.closed and children[0].stderr.closed)
        self.assertIs(candidate.monitor.supported_host_profile, predicate)
        self.assertEqual(candidate.monitor.SUPPORTED_HOST_PROFILES, profiles)


if __name__ == "__main__":
    unittest.main()
