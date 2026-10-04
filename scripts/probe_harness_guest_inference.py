#!/usr/bin/env python3
"""Actual guest Codex against a synthetic, host-authenticated bounded broker."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import select
import shutil
import stat
import sys
import threading
import time
import uuid

import harness_inference_broker as broker
from project_env import local_directory
import probe_harness_guest as guest
import probe_harness_guest_channel as channel
from harness_guest_program import HTTP_BRIDGE as BRIDGE, SYNTHETIC_EXTRA as EXTRA
from probe_harness_startup import ANSWER, MODEL, response_stream

ROOT = Path(__file__).resolve().parents[1]


class ProviderGate:
    """Fixed finite synthetic response delay for cancellation qualification."""

    def __init__(self):
        self.arrived = threading.Event()
        self.release = threading.Event()
        self.expired = threading.Event()


@contextmanager
def provider_fixture(work, credential, answer, *, gate=None):
    if gate is not None and type(gate) is not ProviderGate:
        raise ValueError("typed synthetic provider gate required")
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 2 * 1024 * 1024:
                self.send_error(413)
                return
            data = self.rfile.read(length)
            path = work / f"provider-request-{len(requests)}.json"
            path.write_bytes(data)
            decoded = json.loads(data)
            requests.append({"method": "POST", "path": self.path,
                             "auth_matches": self.headers.get("Authorization") == "Bearer " + credential,
                             "credential_in_body": credential.encode() in data,
                             "model": decoded.get("model"),
                             "output_ceiling": decoded.get("max_output_tokens"),
                             "body_evidence": str(path.relative_to(ROOT))})
            if gate is not None:
                gate.arrived.set()
                if not gate.release.wait(10):
                    gate.expired.set()
                    self.send_error(503)
                    return
            body = response_stream().replace(ANSWER.encode(), answer.encode())
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/v1/responses", requests
    finally:
        if gate is not None:
            gate.release.set()
        server.shutdown()
        server.server_close()
        thread.join()


def serve_channel(read_fd, write_fd, gateway, receipt):
    receipt["exchanges"] = []
    while not gateway.cancelled.is_set() and time.monotonic() < gateway.policy.deadline:
        try:
            data = broker.read_frame(read_fd, gateway.policy.max_request_bytes,
                                     gateway.policy.deadline, gateway.cancelled)
            status, body = gateway.handle(data)
            output = memoryview(broker.response_frame(status, body))
            while output:
                if gateway.cancelled.is_set() or time.monotonic() >= gateway.policy.deadline:
                    raise broker.Refused("cancelled or deadline")
                _, writable, _ = select.select([], [write_fd], [], 0.05)
                if writable:
                    written = os.write(write_fd, output[:65536])
                    output = output[written:]
            receipt["exchanges"].append({"status": status, "response_bytes": len(body)})
        except (broker.Refused, OSError) as error:
            receipt["stopped"] = "cancelled" if gateway.cancelled.is_set() else type(error).__name__
            return


def codex_events(output):
    # QEMU serial output uses CRLF; the prototype text subprocess had normalized
    # it. Accept those transport newlines without relaxing marker/JSON checks.
    output = output.replace("\r\n", "\n")
    start, end = "RB_CODEX_JSON_BEGIN\n", "RB_CODEX_JSON_END\n"
    if output.count(start) != 1 or output.count(end) != 1:
        return []
    section = output.split(start, 1)[1].split(end, 1)[0]
    try:
        events = [broker.strict_json(line.encode()) for line in section.splitlines() if line]
        return events if all(isinstance(event, dict) for event in events) else []
    except ValueError:
        return []


def qualifies(report):
    if not isinstance(report, dict):
        return False
    run = report.get("run")
    if not isinstance(run, dict) or not isinstance(run.get("observations"), dict):
        return False
    requests, events = report.get("provider_requests"), report.get("codex_events")
    receipts = report.get("broker_receipts")
    transport = report.get("broker_channel")
    if not isinstance(transport, dict):
        return False
    exchanges = transport.get("exchanges")
    attempt = report.get("attempt_id")
    if not isinstance(attempt, str) or not re.fullmatch(r"[0-9a-f]{32}", attempt):
        return False
    expected = "reasonbraid synthetic guest response " + attempt
    if (not isinstance(requests, list) or len(requests) != 1 or not isinstance(requests[0], dict)
            or not isinstance(events, list) or not all(isinstance(event, dict) for event in events)
            or not isinstance(receipts, list) or len(receipts) != 3
            or not all(isinstance(item, dict) for item in receipts)
            or not isinstance(exchanges, list) or len(exchanges) != 3
            or not all(isinstance(item, dict) for item in exchanges)):
        return False
    messages = [event["item"].get("text") for event in events
                if event.get("type") == "item.completed" and isinstance(event.get("item"), dict)
                and event["item"].get("type") == "agent_message"]
    return (channel.runtime_qualifies(report)
            and all(run["observations"].get(key) is True for key in (
                "bridge_ready", "codex_completion", "exhausted_refused", "wrong_route_refused"))
            and run["observations"].get("user_config_positive") is True
            and run["observations"].get("user_config_loaded") is False
            and report.get("credential_absent_from_guest_artifacts") is True
            and report.get("credential_absent_from_console") is True
            and type(report.get("calls_used")) is int and report["calls_used"] == 1
            and receipts[0].get("attempt") == 1 and receipts[0].get("outcome") == "response"
            and receipts[1].get("attempts_used") == 1 and receipts[1].get("outcome") == "refused"
            and receipts[1].get("reason") == "call budget exhausted"
            and receipts[2].get("attempts_used") == 1 and receipts[2].get("outcome") == "refused"
            and receipts[2].get("reason") == "remote or unknown tool refused"
            and requests[0].get("method") == "POST" and requests[0].get("path") == "/v1/responses"
            and requests[0].get("auth_matches") is True
            and requests[0].get("credential_in_body") is False
            and requests[0].get("private_canary_in_body") is False
            and requests[0].get("model") == MODEL and requests[0].get("output_ceiling") == 2048
            and sum(event.get("type") == "thread.started" for event in events) == 1
            and sum(event.get("type") == "turn.completed" for event in events) == 1
            and not any(event.get("type") in ("error", "turn.failed") for event in events)
            and messages == [expected]
            and [item.get("status") for item in exchanges] == [200, 403, 403])


def main():
    os.umask(0o077)
    qemu = shutil.which("qemu-system-aarch64")
    if not qemu:
        raise ValueError("public QEMU aarch64 runtime required")
    assets = guest.verified_assets()
    entries = channel.package_entries(EXTRA)
    entries.append(("probe/http-bridge.sh", stat.S_IFREG | 0o700, BRIDGE.encode()))
    credential = "synthetic-" + uuid.uuid4().hex
    artifacts_clean = all(credential.encode() not in data for _, _, data in entries)
    parent = local_directory(ROOT, "target/harness-gateway-probes/guest-inference")
    work = parent / uuid.uuid4().hex
    work.mkdir(mode=0o700)
    private = work / "host-private.key"
    canary = os.urandom(32).hex().encode()
    private.write_bytes(canary)
    print("preparing pinned public guest distribution", file=sys.stderr, flush=True)
    boot = guest.prepare_boot(work, assets, str(private.relative_to(ROOT)), entries, disk_mib=1024)
    driver = work / "public-drivers.squashfs"
    driver.write_bytes(guest.iso_member(assets["alpine-virt-3.24.2-aarch64.iso"], "boot/modloop-virt"))
    pipe = work / "inference"
    for suffix in ("in", "out"):
        os.mkfifo(str(pipe) + "." + suffix, mode=0o600)
    write_fd = os.open(str(pipe) + ".in", os.O_RDWR | os.O_NONBLOCK)
    read_fd = os.open(str(pipe) + ".out", os.O_RDWR | os.O_NONBLOCK)
    extra_args = ["-drive", "if=none,id=drivers,format=raw,readonly=on,file="
                  + str(driver).replace(",", ",,"), "-device", "virtio-blk-pci,drive=drivers",
                  "-device", "virtio-serial-pci", "-chardev", "pipe,id=inference,path="
                  + str(pipe).replace(",", ",,"), "-device",
                  "virtserialport,chardev=inference,name=reasonbraid.inference"]
    receipt = {}
    answer = "reasonbraid synthetic guest response " + work.name
    with provider_fixture(work, credential, answer) as (endpoint, requests):
        gateway = broker.Broker(broker.Policy(endpoint, MODEL, time.monotonic() + 38), credential)
        thread = threading.Thread(target=serve_channel, args=(read_fd, write_fd, gateway, receipt))
        try:
            with guest.host_control() as (port, host_requests, before):
                thread.start()
                with guest.parent_environment_canary() as parent_canary:
                    run = guest.run_guest(qemu, work, boot, port, "hvf", extra_args, memory_mib=2048)
                gateway.cancelled.set()
                thread.join(timeout=2)
                if thread.is_alive():
                    raise RuntimeError("bounded broker failed to stop")
                after = guest.host_positive(port, "after")
                console = (work / "stdout").read_text(errors="replace")
                for request in requests:
                    body = (ROOT / request["body_evidence"]).read_bytes()
                    request["private_canary_in_body"] = canary in body
                report = {"scope": "actual guest Codex and synthetic host broker; no live provider",
                          "evidence": str(work.relative_to(ROOT)), "run": run,
                          "attempt_id": work.name,
                          "broker_channel": receipt, "broker_receipts": gateway.receipts,
                          "calls_used": gateway.calls_used, "provider_requests": list(requests),
                          "codex_events": codex_events(console),
                          "host_control_living": before and after, "host_requests": list(host_requests),
                          "parent_environment_canary": parent_canary,
                          "private_canary_unchanged": private.read_bytes() == canary,
                          "credential_absent_from_guest_artifacts": artifacts_clean,
                          "credential_absent_from_console": credential not in console,
                          "production_profile_qualified": False}
        finally:
            gateway.cancelled.set()
            if thread.ident is not None:
                thread.join(timeout=2)
            os.close(read_fd)
            os.close(write_fd)
    report["guest_inference_qualified"] = qualifies(report)
    (work / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["guest_inference_qualified"] else 1


if __name__ == "__main__":
    sys.exit(main())
