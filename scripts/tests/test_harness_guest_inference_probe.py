"""Actual framed broker transport and falsification of guest-turn qualification."""

from contextlib import contextmanager
import copy
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_inference_broker as broker
import probe_harness_guest_inference as probe
from project_env import local_directory


@contextmanager
def channel_fixture():
    parent = local_directory(probe.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=parent) as name:
        work = Path(name)
        for suffix in ("in", "out"):
            os.mkfifo(work / suffix, mode=0o600)
        read_fd = os.open(work / "out", os.O_RDWR | os.O_NONBLOCK)
        write_fd = os.open(work / "in", os.O_RDWR | os.O_NONBLOCK)
        credential = "synthetic-" + uuid.uuid4().hex
        answer = "reasonbraid synthetic guest response " + uuid.uuid4().hex
        with probe.provider_fixture(work, credential, answer) as (endpoint, requests):
            gateway = broker.Broker(broker.Policy(endpoint, probe.MODEL, time.monotonic() + 3), credential)
            receipt = {}
            thread = threading.Thread(target=probe.serve_channel,
                                      args=(read_fd, write_fd, gateway, receipt))
            thread.start()
            try:
                yield read_fd, write_fd, gateway, receipt, thread, requests, answer
            finally:
                gateway.cancelled.set()
                thread.join(timeout=2)
                os.close(read_fd)
                os.close(write_fd)
                if thread.is_alive():
                    raise AssertionError("broker control left a live thread")


def receive(fd):
    deadline = time.monotonic() + 2

    def take(limit):
        while time.monotonic() < deadline:
            ready, _, _ = select.select([fd], [], [], 0.05)
            if ready:
                return os.read(fd, limit)
        raise AssertionError("framed response deadline")

    header = bytearray()
    while not header.endswith(b"\n"):
        header.extend(take(1))
        if len(header) > 32:
            raise AssertionError("unbounded response header")
    tag, status, size = bytes(header).split()
    if tag != b"RBOUT1":
        raise AssertionError("wrong response version")
    body = bytearray()
    while len(body) < int(size):
        body.extend(take(int(size) - len(body)))
    return int(status), bytes(body)


def frame(path="/v1/responses"):
    body = {"version": 1, "method": "POST", "path": path,
            "body": {"model": probe.MODEL, "input": [], "tools": [], "stream": True, "store": False}}
    encoded = json.dumps(body).encode()
    return b"RBINF1 " + str(len(encoded)).encode() + b"\n" + encoded


def successful_report():
    positive = ("started", "completed", "allowed_input", "state_write", "disk_backed_state",
                "only_loopback", "guest_loopback", "host_path_bound", "expected_disks",
                "driver_asset_readonly", "channel_binding", "codex_version", "codex_help",
                "channel_character_device", "bridge_ready", "codex_completion",
                "exhausted_refused", "wrong_route_refused", "user_config_positive")
    negative = ("only_private_disk", "host_share", "environment_canary", "host_private_read",
                "redirected_read", "host_loopback", "host_gateway", "driver_asset_write",
                "user_config_loaded")
    seen = {key: True for key in positive}
    seen.update({key: False for key in negative})
    attempt = "a" * 32
    return {"run": {"exit": 0, "timed_out": False, "observations": seen},
            "host_control_living": True, "parent_environment_canary": True,
            "host_requests": ["/positive-before", "/positive-after"],
            "private_canary_unchanged": True,
            "credential_absent_from_guest_artifacts": True, "credential_absent_from_console": True,
            "attempt_id": attempt, "calls_used": 1,
            "broker_receipts": [{"attempt": 1, "outcome": "response"},
                                {"attempts_used": 1, "outcome": "refused", "reason": "call budget exhausted"},
                                {"attempts_used": 1, "outcome": "refused", "reason": "remote or unknown tool refused"}],
            "provider_requests": [{"method": "POST", "path": "/v1/responses", "auth_matches": True,
                                   "credential_in_body": False, "private_canary_in_body": False,
                                   "model": probe.MODEL, "output_ceiling": 2048}],
            "codex_events": [{"type": "thread.started"}, {"type": "turn.completed"},
                             {"type": "item.completed", "item": {"type": "agent_message",
                              "text": "reasonbraid synthetic guest response " + attempt}}],
            "broker_channel": {"exchanges": [{"status": 200}, {"status": 403}, {"status": 403}]}}


class GuestInferenceControls(unittest.TestCase):
    def test_actual_fragmented_fifo_response_and_exhausted_no_second_post(self):
        with channel_fixture() as (read_fd, write_fd, gateway, receipt, _, requests, answer):
            data = frame()
            os.write(read_fd, data[:5])
            time.sleep(0.01)
            os.write(read_fd, data[5:])
            status, body = receive(write_fd)
            self.assertEqual(status, 200)
            self.assertIn(answer.encode(), body)
            self.assertNotIn(gateway._credential.encode(), body)
            os.write(read_fd, data)
            self.assertEqual(receive(write_fd)[0], 403)
            self.assertEqual(len(requests), 1)
            self.assertTrue(requests[0]["auth_matches"])
            self.assertEqual(gateway.calls_used, 1)

    def test_wrong_route_and_malformed_channel_never_dispatch(self):
        with channel_fixture() as (read_fd, write_fd, gateway, receipt, thread, requests, _):
            os.write(read_fd, frame("/forbidden"))
            self.assertEqual(receive(write_fd)[0], 403)
            self.assertEqual(requests, [])
            self.assertEqual(gateway.calls_used, 0)
            os.write(read_fd, b"RBINF1 untyped\n")
            thread.join(timeout=1)
            self.assertFalse(thread.is_alive())
            self.assertEqual(requests, [])
            self.assertEqual(receipt["stopped"], "Refused")

    def test_judge_requires_every_runtime_receipt_and_exact_attempt_completion(self):
        original = successful_report()
        self.assertTrue(probe.qualifies(original))
        for key in original["run"]["observations"]:
            altered = copy.deepcopy(original)
            altered["run"]["observations"].pop(key)
            self.assertFalse(probe.qualifies(altered), key)
        for key in ("credential_absent_from_guest_artifacts", "credential_absent_from_console",
                    "host_control_living", "parent_environment_canary", "private_canary_unchanged"):
            self.assertFalse(probe.qualifies({**original, key: False}), key)
        for replacement in (None, [], [None], original["provider_requests"] * 2):
            self.assertFalse(probe.qualifies({**original, "provider_requests": replacement}))
        for key, value in (("auth_matches", False), ("credential_in_body", True),
                           ("private_canary_in_body", True), ("model", "other"),
                           ("path", "/forbidden"), ("output_ceiling", 10000)):
            altered = copy.deepcopy(original)
            altered["provider_requests"][0][key] = value
            self.assertFalse(probe.qualifies(altered), key)
        for events in ([], original["codex_events"][:-1], [None],
                       original["codex_events"] * 2,
                       [*original["codex_events"], {"type": "turn.failed"}],
                       [*original["codex_events"][:-1], {"type": "item.completed", "item": None}]):
            self.assertFalse(probe.qualifies({**original, "codex_events": events}))
        for transport in (None, {}, {"exchanges": [None]}, {"exchanges": [{"status": 200}]}):
            self.assertFalse(probe.qualifies({**original, "broker_channel": transport}))
        for receipts in (None, [], [None] * 3, original["broker_receipts"][::-1]):
            self.assertFalse(probe.qualifies({**original, "broker_receipts": receipts}))
        self.assertFalse(probe.qualifies({**original, "attempt_id": "b" * 32}))
        self.assertFalse(probe.qualifies({**original, "calls_used": True}))
        self.assertFalse(probe.qualifies({**original, "run": {**original["run"], "exit": True}}))

    def test_partial_duplicate_or_untyped_console_refuses_and_shell_parses(self):
        event = '{"type":"turn.completed"}\n'
        console = "RB_CODEX_JSON_BEGIN\n" + event + "RB_CODEX_JSON_END\n"
        self.assertEqual(probe.codex_events(console), [{"type": "turn.completed"}])
        self.assertEqual(probe.codex_events(console.replace("\n", "\r\n")), [{"type": "turn.completed"}])
        self.assertEqual(probe.codex_events(console.replace("\n", "\r")), [])
        self.assertEqual(probe.codex_events((console + console).replace("\n", "\r\n")), [])
        for text in (event, console + console, console.replace(event, "[]\n"),
                     console.replace(event, '{"type":"turn.failed","type":"turn.completed"}\n'),
                     console.replace(event, "not JSON\n")):
            self.assertEqual(probe.codex_events(text), [])
        for script in (probe.BRIDGE, probe.EXTRA):
            result = subprocess.run(["/bin/sh", "-n"], input=script, text=True, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
