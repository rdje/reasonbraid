"""Actual synthetic transport and adversarial pre-dispatch broker controls."""

from contextlib import contextmanager
import copy
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import shutil
import ssl
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_inference_broker as broker
from probe_harness_startup import MODEL, response_stream
from project_env import local_directory


def request():
    return {"version": 1, "method": "POST", "path": "/v1/responses",
            "body": {"model": MODEL, "input": [{"role": "user", "content": "synthetic"}],
                     "stream": True, "store": False, "tools": []}}


@contextmanager
def tls_material(san="127.0.0.1"):
    temporary = local_directory(broker.ROOT, "target/harness-gateway-probes/test-tmp")
    with tempfile.TemporaryDirectory(dir=temporary) as name:
        work = Path(name)
        config = work / "openssl.cnf"
        config.write_text("[req]\ndistinguished_name=dn\n[dn]\n")
        cert, key = work / "cert.pem", work / "key.pem"
        tool = shutil.which("openssl")
        if tool is None:
            raise AssertionError("fixture's public OpenSSL toolchain is required")
        result = subprocess.run([tool, "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                                 "-days", "1", "-subj", "/CN=reasonbraid.test", "-config", str(config),
                                 "-addext", "subjectAltName=IP:" + san,
                                 "-keyout", str(key), "-out", str(cert)], capture_output=True,
                                timeout=10, env={"PATH": os.defpath, "LANG": "C", "TMPDIR": str(work)})
        if result.returncode:
            raise AssertionError("synthetic TLS generation failed: " + result.stderr.decode())
        key.chmod(0o600)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        yield cert, context


@contextmanager
def fixture(mode="normal", tls=None):
    calls = []
    started, release = threading.Event(), threading.Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            data = self.rfile.read(int(self.headers["Content-Length"]))
            calls.append({"path": self.path, "body": json.loads(data),
                          "authorization": self.headers.get("Authorization")})
            started.set()
            if mode == "hold":
                release.wait(timeout=2)
            if mode == "redirect":
                self.send_response(302)
                self.send_header("Location", "/forbidden-follow")
                body = b"redirect"
            else:
                self.send_response(200)
                body = response_stream()
            if mode == "echo":
                token = self.headers["Authorization"][7:]
                escaped = "".join(f"\\u{ord(char):04x}" for char in token)
                body = ('data: {"text":"' + escaped + '"}\n\n').encode()
            elif mode == "oversize":
                body = b"x" * 65537
            self.send_header("Content-Type", "text/event-stream")
            if mode != "oversize":
                self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

        def do_GET(self):
            calls.append({"path": self.path, "method": "GET"})
            self.send_error(500)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    if tls is not None:
        server.socket = tls.wrap_socket(server.socket, server_side=True)
    thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
    thread.start()
    try:
        scheme = "https" if tls is not None else "http"
        yield f"{scheme}://127.0.0.1:{server.server_port}/v1/responses", calls, started, release
    finally:
        release.set()
        server.shutdown()
        server.server_close()  # waits for every bounded handler, not daemon abandonment
        thread.join()


class InferenceBrokerControls(unittest.TestCase):
    def make_broker(self, endpoint, **limits):
        return broker.Broker(broker.Policy(endpoint, MODEL, time.monotonic() + 5, **limits),
                             "synthetic-" + uuid.uuid4().hex)

    def test_positive_auth_injection_output_ceiling_and_second_call_refusal(self):
        with fixture() as (endpoint, calls, _, _):
            gateway = self.make_broker(endpoint)
            frame = json.dumps(request()).encode()
            launch = subprocess.Popen
            launches = []

            def recorded_launch(args, **settings):
                launches.append((args, settings["env"]))
                return launch(args, **settings)

            with mock.patch.object(broker.subprocess, "Popen", side_effect=recorded_launch):
                status, result = gateway.handle(frame)
            self.assertEqual(status, 200)
            self.assertEqual(result, response_stream())
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0]["authorization"], "Bearer " + gateway._credential)
            self.assertEqual(calls[0]["body"]["max_output_tokens"], 2048)
            self.assertNotIn(gateway._credential, json.dumps(calls[0]["body"]))
            self.assertNotIn(gateway._credential.encode(), result)
            self.assertEqual(len(launches), 1)
            self.assertNotIn(gateway._credential, str(launches))
            self.assertEqual(set(launches[0][1]), {"PATH", "LANG", "TMPDIR"})
            self.assertIn("--config", launches[0][0])
            self.assertEqual(gateway.handle(frame)[0], 403)
            self.assertEqual(len(calls), 1)
            self.assertEqual(gateway.calls_used, 1)

    def test_malformed_route_model_tools_types_and_limits_never_dispatch(self):
        with fixture() as (endpoint, calls, _, _):
            gateway = self.make_broker(endpoint)
            mutations = [("method", "GET"), ("path", "/v1/files"), ("version", True),
                         ("body.model", "other"), ("body.stream", False), ("body.store", True),
                         ("body.max_output_tokens", 2049), ("body.max_output_tokens", True),
                         ("body.tools", [{"type": "mcp", "server_url": "http://forbidden"}]),
                         ("body.tools", [{"type": "function", "name": []}]),
                         ("body.tool_choice", {"type": "mcp"}),
                         ("body.parallel_tool_calls", "true"), ("body.endpoint", endpoint)]
            for field, value in mutations:
                altered = copy.deepcopy(request())
                target = altered["body"] if field.startswith("body.") else altered
                target[field.split(".")[-1]] = value
                self.assertEqual(gateway.handle(json.dumps(altered).encode())[0], 403, field)
            for data in (b"not JSON", b'{"version":1,"version":1}', b'{"v":NaN}',
                         b"x" * (gateway.policy.max_request_bytes + 1)):
                self.assertEqual(gateway.handle(data)[0], 403)
            leaked = request()
            leaked["body"]["instructions"] = gateway._credential
            self.assertEqual(gateway.handle(json.dumps(leaked).encode())[0], 403)
            self.assertEqual(gateway.calls_used, 0)
            self.assertEqual(calls, [])

    def test_redirect_unknown_size_and_escaped_credential_never_reach_guest(self):
        for mode in ("redirect", "oversize", "echo"):
            with self.subTest(mode=mode), fixture(mode) as (endpoint, calls, _, _):
                gateway = self.make_broker(endpoint, max_response_bytes=65536)
                status, result = gateway.handle(json.dumps(request()).encode())
                self.assertEqual(status, 403)
                self.assertEqual(len(calls), 1)
                self.assertEqual(calls[0]["path"], "/v1/responses")
                self.assertNotIn(gateway._credential.encode(), result)
                self.assertEqual(gateway.calls_used, 1)

    def test_pre_cancelled_and_expired_have_zero_calls_inflight_cancel_is_charged(self):
        with fixture("hold") as (endpoint, calls, started, release):
            frame = json.dumps(request()).encode()
            gateway = self.make_broker(endpoint)
            gateway.cancelled.set()
            self.assertEqual(gateway.handle(frame)[0], 403)
            self.assertEqual(calls, [])
            expired = broker.Broker(broker.Policy(endpoint, MODEL, time.monotonic() - 1),
                                    "synthetic-" + uuid.uuid4().hex)
            self.assertEqual(expired.handle(frame)[0], 403)
            self.assertEqual(calls, [])
            active = self.make_broker(endpoint)
            result = []
            thread = threading.Thread(target=lambda: result.append(active.handle(frame)))
            thread.start()
            try:
                self.assertTrue(started.wait(timeout=2))
                active.cancelled.set()
                thread.join(timeout=2)
                self.assertFalse(thread.is_alive())
                self.assertEqual(result[0][0], 403)
                self.assertEqual(active.calls_used, 1)
                self.assertEqual(len(calls), 1)
            finally:
                release.set()
                active.cancelled.set()
                thread.join(timeout=2)

    def test_total_transfer_deadline_reaps_an_already_started_request(self):
        with fixture("hold") as (endpoint, calls, started, _):
            gateway = broker.Broker(broker.Policy(endpoint, MODEL, time.monotonic() + 1),
                                    "synthetic-" + uuid.uuid4().hex)
            start = time.monotonic()
            status, _ = gateway.handle(json.dumps(request()).encode())
            self.assertEqual(status, 403)
            self.assertLess(time.monotonic() - start, 2)
            self.assertTrue(started.is_set())
            self.assertEqual(len(calls), 1)
            self.assertEqual(gateway.calls_used, 1)

    def test_exact_fixture_tls_trust_and_hostname_refusal_before_post(self):
        for san in ("127.0.0.1", "127.0.0.2"):
            with self.subTest(san=san), tls_material(san) as (ca, context):
                with fixture(tls=context) as (endpoint, calls, _, _):
                    gateway = self.make_broker(endpoint, ca_file=ca)
                    status, result = gateway.handle(json.dumps(request()).encode())
                    self.assertEqual(status, 200 if san == "127.0.0.1" else 403)
                    self.assertEqual(len(calls), 1 if san == "127.0.0.1" else 0)
                    self.assertNotIn(gateway._credential.encode(), result)
                    self.assertEqual(gateway.calls_used, 1)
        with tls_material() as (_, context), tls_material() as (untrusted_ca, _):
            with fixture(tls=context) as (endpoint, calls, _, _):
                gateway = self.make_broker(endpoint, ca_file=untrusted_ca)
                self.assertEqual(gateway.handle(json.dumps(request()).encode())[0], 403)
                self.assertEqual(calls, [])
                self.assertEqual(gateway.calls_used, 1)

    def test_failed_transport_launch_is_charged_without_host_diagnostics(self):
        gateway = self.make_broker("http://127.0.0.1:1/v1/responses")
        with mock.patch.object(broker.subprocess, "Popen", side_effect=OSError(
                "host diagnostic " + gateway._credential)):
            status, result = gateway.handle(json.dumps(request()).encode())
        self.assertEqual(status, 403)
        self.assertEqual(json.loads(result), {"error": "host transport unavailable"})
        self.assertEqual(gateway.calls_used, 1)
        self.assertNotIn(gateway._credential, json.dumps(gateway.receipts))

    def test_frame_deadline_malformed_header_and_safe_ca_prefix(self):
        temporary = local_directory(broker.ROOT, "target/harness-gateway-probes/test-tmp")
        with tempfile.TemporaryDirectory(dir=temporary) as name:
            work = Path(name)
            os.mkfifo(work / "frame", mode=0o600)
            fd = os.open(work / "frame", os.O_RDWR | os.O_NONBLOCK)
            try:
                data = json.dumps(request()).encode()
                os.write(fd, b"RBINF1 " + str(len(data)).encode() + b"\n" + data)
                self.assertEqual(broker.read_frame(fd, 65536, time.monotonic() + 1,
                                                  threading.Event()), data)
                os.write(fd, b"RBINF1 9999999999\n")
                with self.assertRaises(broker.Refused):
                    broker.read_frame(fd, 65536, time.monotonic() + 1, threading.Event())
                with self.assertRaises(broker.Refused):
                    broker.read_frame(fd, 65536, time.monotonic() + 0.03, threading.Event())
            finally:
                os.close(fd)
            (work / "alias").symlink_to(broker.ROOT / "docs", target_is_directory=True)
            with self.assertRaises(broker.Refused):
                broker.Policy("https://127.0.0.1:1/v1/responses", MODEL, time.monotonic() + 1,
                              ca_file=work / "alias/book/src/adapter-boundary.md")
            for endpoint in ("file:///etc/passwd", "http://example.invalid/v1/responses",
                             "http://127.0.0.1:1/v1/responses?redirect=x"):
                with self.assertRaises(broker.Refused):
                    broker.Policy(endpoint, MODEL, time.monotonic() + 1)


if __name__ == "__main__":
    unittest.main()
