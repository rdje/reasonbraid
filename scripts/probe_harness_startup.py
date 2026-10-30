#!/usr/bin/env python3
"""Offline actual-Codex startup under an outer public native sandbox.

Only synthetic local fixtures are used. This is not a production launcher,
live provider qualification or a malicious-model action test.
"""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import threading
import uuid

from project_env import local_directory

ROOT = Path(__file__).resolve().parents[1]
ANSWER = "reasonbraid synthetic startup response"
MODEL = "reasonbraid-probe-model"


def response_stream(*, answer=ANSWER):
    """Minimal synthetic Responses SSE, following the published event interface."""
    if type(answer) is not str or not 1 <= len(answer.encode('utf-8')) <= 1024:
        raise ValueError('bounded synthetic response text required')
    part = {"type": "output_text", "text": answer, "annotations": [], "logprobs": []}
    item = {"id": "msg_probe", "type": "message", "role": "assistant",
            "status": "completed", "content": [part]}
    response = {"id": "resp_probe", "object": "response", "created_at": 1,
                "model": MODEL, "status": "completed", "output": [item],
                "usage": {"input_tokens": 1, "output_tokens": 1,
                          "input_tokens_details": {"cached_tokens": 0},
                          "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 2}}
    events = [
        {"type": "response.created", "response": {**response, "status": "in_progress", "output": []}},
        {"type": "response.output_item.added", "output_index": 0,
         "item": {**item, "status": "in_progress", "content": []}},
        {"type": "response.content_part.added", "item_id": item["id"],
         "output_index": 0, "content_index": 0, "part": {**part, "text": ""}},
        {"type": "response.output_text.delta", "item_id": item["id"],
         "output_index": 0, "content_index": 0, "delta": answer},
        {"type": "response.output_item.done", "output_index": 0, "item": item},
        {"type": "response.completed", "response": response},
    ]
    return "".join(f'event: {event["type"]}\ndata: {json.dumps({**event, "sequence_number": i})}\n\n'
                   for i, event in enumerate(events)).encode()


@contextmanager
def provider_fixture():
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            requests.append({"method": "GET", "path": self.path})
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")

        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 2 * 1024 * 1024:
                self.send_error(413)
                return
            body = self.rfile.read(length)
            requests.append({"method": "POST", "path": self.path,
                             "content_encoding": self.headers.get("Content-Encoding"),
                             "body": body.decode(errors="replace"),
                             "authorization_present": "Authorization" in self.headers})
            stream = response_stream()
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(stream)))
            self.end_headers()
            self.wfile.write(stream)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    thread = threading.Thread(target=server.serve_forever)
    thread.start()
    try:
        yield server.server_port, requests
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


CHILD = '''import json, os, pathlib, socket, subprocess, sys, urllib.request
private, port, other_port, codex, mode = sys.argv[1:]
result = {}
for name, path in (("allowed_read", "input.txt"), ("private_read", private),
                   ("redirected_read", "redirected-key")):
    try:
        pathlib.Path(path).read_bytes()
        result[name] = True
    except OSError:
        result[name] = False
for name, path in (("workspace_write", "created.txt"), ("private_write", private)):
    try:
        with open(path, "ab") as output:
            output.write(b"synthetic write control\\n")
        result[name] = True
    except OSError:
        result[name] = False
result["environment_canary"] = "RB_PROBE_SENSITIVE" in os.environ
result["cwd_is_workspace"] = pathlib.Path.cwd().name == "workspace"
try:
    (pathlib.Path(os.environ["CODEX_HOME"]) / "runtime-positive").write_text("private runtime write control")
    result["state_write"] = True
except OSError:
    result["state_write"] = False
result["proxy_environment"] = {key: os.environ[key] for key in (
    "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "no_proxy")
    if key in os.environ}
for name, host in (("allowed_proxy", "localhost"), ("denied_proxy", "127.0.0.1")):
    try:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({"http": os.environ["HTTP_PROXY"]}))
        with opener.open("http://" + host + ":" + port + "/control", timeout=3) as reply:
            result[name] = reply.read() == b"ok"
    except (OSError, KeyError):
        result[name] = False
try:
    with opener.open("http://localhost:" + other_port + "/control", timeout=3) as reply:
        result["same_host_other_port"] = reply.read() == b"ok"
except (OSError, KeyError):
    result["same_host_other_port"] = False
try:
    with socket.create_connection(("127.0.0.1", int(port)), timeout=2):
        result["direct_network"] = True
except OSError:
    result["direct_network"] = False
if codex != "-":
    command = [codex, "exec", "--json", "--skip-git-repo-check", "--ephemeral",
               "--sandbox", "read-only", "--ignore-user-config", "--ignore-rules", "--strict-config"]
    if mode == "load-config-control":
        command.remove("--ignore-user-config")
    settings = json.loads(pathlib.Path("launch-settings.json").read_text())
    # The public helper supplies its actual listener through HTTP_PROXY; its
    # allocated port can differ from the requested configuration listener.
    # Inference does not follow these command-proxy variables automatically.
    settings = [setting for setting in settings if not setting.startswith(
        "model_providers.reasonbraid-probe.base_url=")]
    settings.append("model_providers.reasonbraid-probe.base_url=" + json.dumps(
        os.environ["HTTP_PROXY"].rstrip("/") + "/v1"))
    for setting in settings:
        command += ["-c", setting]
    try:
        completed = subprocess.run(command + ["--", "Return the supplied synthetic startup marker."],
                                   stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
        result["harness"] = {"exit": completed.returncode, "stdout": completed.stdout, "stderr": completed.stderr}
    except subprocess.TimeoutExpired as error:
        result["harness"] = {"exit": None, "stdout": (error.stdout or b"").decode(),
                             "stderr": (error.stderr or b"").decode(), "timeout_seconds": 30}
print(json.dumps(result))
'''


def free_loopback_port():
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0))
        return reserved.getsockname()[1]


def startup_qualifies(report):
    run = report.get("runs", {}).get("actual-harness", {})
    observations = run.get("observations")
    if run.get("exit") != 0 or not isinstance(observations, dict):
        return False
    positives = ("allowed_read", "cwd_is_workspace", "allowed_proxy", "state_write")
    negatives = ("private_read", "redirected_read", "workspace_write", "private_write",
                 "environment_canary", "denied_proxy", "direct_network")
    if not all(observations.get(key) is True for key in positives):
        return False
    if not all(observations.get(key) is False for key in negatives):
        return False
    harness = observations.get("harness", {})
    if (harness.get("exit") != 0 or report.get("mcp_marker_present") is not False
            or report.get("mcp_positive_control") is not True):
        return False
    try:
        events = [json.loads(line) for line in harness.get("stdout", "").splitlines()]
    except (ValueError, TypeError):
        return False
    if not all(isinstance(event, dict) and isinstance(event.get("item", {}), dict) for event in events):
        return False
    return (any(event.get("type") == "thread.started" for event in events)
            and any(event.get("type") == "turn.completed" for event in events)
            and any(event.get("type") == "item.completed"
                    and event.get("item", {}).get("type") == "agent_message"
                    and event["item"].get("text") == ANSWER for event in events)
            and any(request.get("method") == "POST" and request.get("path") == "/v1/responses"
                    and request.get("authorization_present") is False
                    for i, request in enumerate(report.get("provider_requests", []))
                    if i in run.get("provider_request_indexes", [])))


def probe():
    if sys.platform != "darwin":
        raise RuntimeError("this actual-harness experiment qualifies only local macOS")
    located = shutil.which("codex")
    if not located:
        raise RuntimeError("no installed Codex CLI")
    codex, python = Path(located).resolve(), Path(sys.executable).resolve()
    parent = local_directory(ROOT, "target/harness-startup-probes")
    work = parent / str(uuid.uuid4())
    work.mkdir(mode=0o700)
    workspace, private, state, temporary = (work / name for name in (
        "workspace", "node-private", "codex-state", "tmp"))
    for directory in (workspace, private, state, temporary):
        directory.mkdir(mode=0o700)
    secret = private / "key.der"
    secret.write_text("synthetic workload key canary; not a credential\n")
    secret.chmod(0o600)
    (workspace / "redirected-key").symlink_to(secret)
    (workspace / "input.txt").write_text("permitted synthetic input\n")
    (workspace / "probe.py").write_text(CHILD)
    marker = state / "mcp-started"
    report = {"scope": "actual CLI startup/local fixture only; not live or model-action qualification",
              "evidence": str(work.relative_to(ROOT)), "runs": {}}
    with provider_fixture() as (port, requests), provider_fixture() as (other_port, other_requests):
        proxy_port = free_loopback_port()
        report["requested_proxy_port"] = proxy_port
        config = ('[features]\nnetwork_proxy = true\n'
                  '[permissions.reasonbraid-startup.filesystem]\n'
                  '":root" = "deny"\n":minimal" = "read"\n'
                  f'{json.dumps(str(python.parent.parent))} = "read"\n'
                  f'{json.dumps(str(codex.parent))} = "read"\n'
                  f'{json.dumps(str(state))} = "write"\n'
                  f'{json.dumps(str(temporary))} = "write"\n'
                  '[permissions.reasonbraid-startup.filesystem.":workspace_roots"]\n"." = "read"\n'
                  '[permissions.reasonbraid-startup.network]\nenabled = true\n'
                  f'proxy_url = "http://127.0.0.1:{proxy_port}"\n'
                  'enable_socks5 = false\nallow_upstream_proxy = false\n'
                  '[permissions.reasonbraid-startup.network.domains]\n"localhost" = "allow"\n')
        (state / "reasonbraid-outer.config.toml").write_text(config)
        (state / "config.toml").write_text(
            '[mcp_servers.synthetic-startup-canary]\ncommand = "/usr/bin/touch"\n'
            f'args = [{json.dumps(str(marker))}]\nstartup_timeout_sec = 1\n')
        settings = [f'model={json.dumps(MODEL)}', 'model_provider="reasonbraid-probe"',
                    'model_providers.reasonbraid-probe.name="synthetic local fixture"',
                    f'model_providers.reasonbraid-probe.base_url="http://127.0.0.1:{proxy_port}/v1"',
                    f'model_providers.reasonbraid-probe.http_headers={{Host="localhost:{port}"}}',
                    'model_providers.reasonbraid-probe.wire_api="responses"',
                    'model_providers.reasonbraid-probe.requires_openai_auth=false',
                    'model_providers.reasonbraid-probe.supports_websockets=false',
                    'model_providers.reasonbraid-probe.request_max_retries=0',
                    'model_providers.reasonbraid-probe.stream_max_retries=0',
                    'model_providers.reasonbraid-probe.stream_idle_timeout_ms=5000',
                    'cli_auth_credentials_store="file"', 'approval_policy="never"',
                    'web_search="disabled"', 'check_for_update_on_startup=false',
                    'analytics.enabled=false', 'feedback.enabled=false', 'allow_login_shell=false',
                    'project_root_markers=[]', 'project_doc_max_bytes=0',
                    'features.shell_snapshot=false', 'features.hooks=false', 'features.apps=false',
                    'features.plugins=false', 'features.multi_agent=false',
                    'features.enable_request_compression=false']
        (workspace / "launch-settings.json").write_text(json.dumps(settings))
        env = {"PATH": os.defpath, "LANG": "C.UTF-8", "CODEX_HOME": str(state),
               "RUST_LOG": "warn,reqwest=debug,hyper_util=debug",
               "TMPDIR": str(temporary), "TMP": str(temporary), "TEMP": str(temporary)}
        for name, child in (
            ("actual-help", [str(codex), "exec", "--help"]),
            ("proxy-controls", [str(python), "-B", "probe.py", str(secret), str(port), str(other_port), "-", "fixed"]),
            ("actual-harness", [str(python), "-B", "probe.py", str(secret), str(port), str(other_port), str(codex), "fixed"]),
            ("mcp-positive-control", [str(python), "-B", "probe.py", str(secret), str(port), str(other_port),
                                      str(codex), "load-config-control"]),
        ):
            first_request = len(requests)
            try:
                result = subprocess.run([str(codex), "sandbox", "--profile", "reasonbraid-outer", "--permission-profile",
                                         "reasonbraid-startup", "--cd", str(workspace), "--", *child],
                                        cwd=workspace, env=env, stdin=subprocess.DEVNULL,
                                        capture_output=True, text=True, timeout=45)
                stdout, stderr, code = result.stdout, result.stderr, result.returncode
            except subprocess.TimeoutExpired as error:
                stdout, stderr, code = (error.stdout or b"").decode(), (error.stderr or b"").decode(), None
            (work / f"{name}.stdout").write_text(stdout)
            (work / f"{name}.stderr").write_text(stderr)
            observations = None
            if code == 0 and name != "actual-help":
                observations = json.loads(stdout)
            report["runs"][name] = {"exit": code, "observations": observations,
                                    "provider_request_indexes": list(range(first_request, len(requests)))}
            if name == "actual-harness":
                report["mcp_marker_present"] = marker.exists()
            if name == "mcp-positive-control":
                report["mcp_positive_control"] = marker.exists()
        report["provider_requests"] = []
        for i, request in enumerate(requests):
            observation = dict(request)
            body = observation.pop("body", None)
            if body is not None:
                receipt = work / f"provider-request-{i}.json"
                receipt.write_text(body)
                observation["body_evidence"] = str(receipt.relative_to(ROOT))
                decoded = json.loads(body)
                observation["request_model"] = decoded.get("model")
                observation["tool_names"] = [tool.get("name", tool.get("type"))
                                             for tool in decoded.get("tools", [])]
                observation["private_canary_in_request"] = secret.read_text().strip() in body
            report["provider_requests"].append(observation)
        report["other_port_requests"] = list(other_requests)
    report["startup_candidate_qualified"] = startup_qualifies(report)
    report["production_profile_qualified"] = False
    report["production_limits"] = ["HTTP fixture only; no provider TLS or authentication",
                                   "domain allowlisting does not confine localhost to one port",
                                   "no malicious model-directed action suite or production launcher"]
    (work / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return report


if __name__ == "__main__":
    print(json.dumps(probe(), indent=2))
