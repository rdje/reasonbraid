"""Channel qualification requires a named device and the attributed byte exchange."""

from contextlib import contextmanager
import copy
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_guest_channel as probe
from project_env import local_directory


@contextmanager
def exchange_fixture():
    temporary = local_directory(probe.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=temporary) as name:
        work = Path(name)
        for suffix in ("in", "out"):
            os.mkfifo(work / suffix, mode=0o600)
        read_fd = os.open(work / "out", os.O_RDWR | os.O_NONBLOCK)
        write_fd = os.open(work / "in", os.O_RDWR | os.O_NONBLOCK)
        stop = threading.Event()
        receipt = {}
        thread = threading.Thread(target=probe.exchange,
                                  args=(read_fd, write_fd, stop, receipt, time.monotonic() + 0.5))
        thread.start()
        try:
            yield read_fd, write_fd, stop, receipt, thread
        finally:
            stop.set()
            thread.join(timeout=2)
            os.close(read_fd)
            os.close(write_fd)
            if thread.is_alive():
                raise AssertionError("channel control left a live thread")


class GuestChannelControls(unittest.TestCase):
    def test_fragmented_positive_exchange_uses_both_actual_fifos(self):
        with exchange_fixture() as (read_fd, write_fd, _, receipt, thread):
            os.write(read_fd, probe.PING[:7])
            time.sleep(0.02)
            os.write(read_fd, probe.PING[7:])
            thread.join(timeout=2)
            self.assertFalse(thread.is_alive())
            self.assertEqual(receipt, {"request_matches": True, "reply_written": True})
            self.assertEqual(os.read(write_fd, 256), probe.PONG)

    def test_wrong_oversized_and_cancelled_exchange_never_reply(self):
        for payload, cancelled in ((b"arbitrary host command\n", False),
                                   (b"x" * 257, False), (b"", True)):
            with self.subTest(payload_bytes=len(payload), cancelled=cancelled):
                with exchange_fixture() as (read_fd, write_fd, stop, receipt, thread):
                    if cancelled:
                        stop.set()
                    else:
                        os.write(read_fd, payload)
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertIn("refusal", receipt)
                    self.assertNotIn("reply_written", receipt)
                    with self.assertRaises(BlockingIOError):
                        os.read(write_fd, 256)

    def test_judge_requires_actual_named_character_device_and_complete_scope(self):
        positive = ("started", "completed", "allowed_input", "state_write", "disk_backed_state",
                    "only_loopback", "guest_loopback", "host_path_bound", "expected_disks",
                    "driver_asset_readonly", "channel_binding", "codex_version", "codex_help",
                    "channel_reply", "channel_character_device")
        negative = ("only_private_disk", "host_share", "environment_canary", "host_private_read",
                    "redirected_read", "host_loopback", "host_gateway", "driver_asset_write")
        seen = {key: True for key in positive}
        seen.update({key: False for key in negative})
        original = {"run": {"exit": 0, "timed_out": False, "observations": seen},
                    "channel": {"request_matches": True, "reply_written": True},
                    "host_control_living": True, "parent_environment_canary": True,
                    "host_requests": ["/positive-before", "/positive-after"],
                    "private_canary_unchanged": True}
        self.assertTrue(probe.qualifies(original))
        for key in seen:
            altered = copy.deepcopy(original)
            altered["run"]["observations"].pop(key)
            self.assertFalse(probe.qualifies(altered), key)
        for channel in (None, {}, {"request_matches": True, "reply_written": False},
                        {**original["channel"], "refusal": "incomplete"}):
            self.assertFalse(probe.qualifies({**original, "channel": channel}))
        self.assertFalse(probe.qualifies({**original, "host_requests": ["/positive-before"]}))
        self.assertFalse(probe.qualifies({**original, "parent_environment_canary": False}))
        self.assertFalse(probe.qualifies({**original, "run": {**original["run"], "timed_out": True}}))


if __name__ == "__main__":
    unittest.main()
