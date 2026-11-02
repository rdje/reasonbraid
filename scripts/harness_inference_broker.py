"""Bounded synthetic inference broker; not the production node launcher.

Only a locally selected loopback fixture is permitted. The guest sends typed
requests, never a destination, host command, credential or runtime policy.
"""

from dataclasses import dataclass
import ipaddress
import json
import math
import os
from pathlib import Path
import re
import select
import subprocess
import threading
import time
from urllib.parse import urlsplit
import uuid

from project_env import local_directory
from harness_owned_child import available, exited_unreaped, kill_and_reap
from harness_private_store import Refused as OwnershipRefused
import harness_provider_input as provider_input

ROOT = Path(__file__).resolve().parents[1]
REQUEST_TAG = b"RBINF1"
RESPONSE_TAG = b"RBOUT1"
FIELDS = {"model", "instructions", "input", "tools", "tool_choice", "parallel_tool_calls",
          "reasoning", "store", "stream", "include", "prompt_cache_key", "client_metadata",
          "max_output_tokens"}
FUNCTIONS = provider_input.FUNCTIONS


class Refused(ValueError):
    """A fixed public reason, never an echoed request or upstream diagnostic."""


def strict_json(data):
    def pairs(values):
        result = {}
        for key, value in values:
            if key in result:
                raise Refused("duplicate JSON field")
            result[key] = value
        return result

    def constant(_):
        raise Refused("non-finite JSON value")

    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=pairs, parse_constant=constant)
    except (ValueError, UnicodeError, RecursionError) as error:
        raise Refused("invalid request JSON") from error


@dataclass(frozen=True)
class Policy:
    endpoint: str
    model: str
    deadline: float
    max_calls: int = 1
    max_request_bytes: int = 2 * 1024 * 1024
    max_response_bytes: int = 1024 * 1024
    max_output_tokens: int = 2048
    ca_file: Path | None = None

    def __post_init__(self):
        if (not isinstance(self.endpoint, str) or len(self.endpoint) > 2048
                or any(ord(char) < 32 or ord(char) == 127 for char in self.endpoint)):
            raise Refused("fixture endpoint required")
        parts = urlsplit(self.endpoint)
        try:
            loopback = ipaddress.ip_address(parts.hostname or "").is_loopback
            port = parts.port
        except ValueError as error:
            raise Refused("fixture endpoint required") from error
        if (parts.scheme not in ("http", "https") or not loopback or not port
                or parts.path != "/v1/responses" or parts.query or parts.fragment
                or parts.username is not None or parts.password is not None):
            raise Refused("fixture endpoint required")
        if not isinstance(self.model, str) or not 1 <= len(self.model) <= 128:
            raise Refused("fixed model required")
        if type(self.deadline) not in (float, int) or not math.isfinite(self.deadline):
            raise Refused("finite deadline required")
        for value, maximum in ((self.max_calls, 16), (self.max_request_bytes, 2 * 1024 * 1024),
                               (self.max_response_bytes, 2 * 1024 * 1024),
                               (self.max_output_tokens, 4096)):
            if type(value) is not int or not 0 < value <= maximum:
                raise Refused("finite positive limits required")
        if parts.scheme == "https" and self.ca_file is None:
            raise Refused("explicit fixture CA required")
        if self.ca_file is not None:
            path = Path(self.ca_file)
            if not path.is_absolute():
                path = ROOT / path
            try:
                relative = path.relative_to(ROOT)
            except ValueError as error:
                raise Refused("repository-local fixture CA required") from error
            if ".." in relative.parts:
                raise Refused("safe fixture CA required")
            current = ROOT
            for part in relative.parts:
                current = current / part
                if current.is_symlink() or not current.exists() or current.stat().st_dev != ROOT.stat().st_dev:
                    raise Refused("safe fixture CA required")
            if not path.is_file():
                raise Refused("safe fixture CA required")
            object.__setattr__(self, "ca_file", path)


def safe_body(frame, policy):
    return _safe_body(frame, policy, _validate=provider_input.validate_body)


def _safe_body(frame, policy, *, _validate):
    """Private fixed-validator seam; public generic limits remain unchanged."""
    if not isinstance(frame, bytes) or not 0 < len(frame) <= policy.max_request_bytes:
        raise Refused("request size refused")
    request = strict_json(frame)
    if (not isinstance(request, dict) or set(request) != {"version", "method", "path", "body"}
            or type(request["version"]) is not int or request["version"] != 1
            or request["method"] != "POST" or request["path"] != "/v1/responses"):
        raise Refused("request route refused")
    body = request["body"]
    if not isinstance(body, dict) or set(body) - FIELDS or body.get("model") != policy.model:
        raise Refused("fixed model and fields required")
    if body.get("stream") is not True or body.get("store") is not False:
        raise Refused("streaming nonstored response required")
    if not isinstance(body.get("input"), list):
        raise Refused("typed input required")
    tools = body.get("tools", [])
    if not isinstance(tools, list) or len(tools) > 32:
        raise Refused("local function tools required")
    for tool in tools:
        if (not isinstance(tool, dict) or tool.get("type") != "function"
                or not isinstance(tool.get("name"), str) or tool["name"] not in FUNCTIONS):
            raise Refused("remote or unknown tool refused")
    if body.get("tool_choice", "auto") not in ("auto", "none"):
        raise Refused("tool choice refused")
    if "parallel_tool_calls" in body and type(body["parallel_tool_calls"]) is not bool:
        raise Refused("parallel tool choice refused")
    ceiling = body.get("max_output_tokens", policy.max_output_tokens)
    if type(ceiling) is not int or not 0 < ceiling <= policy.max_output_tokens:
        raise Refused("output ceiling refused")
    body["max_output_tokens"] = ceiling
    try:
        _validate(body)
    except OwnershipRefused as error:
        raise Refused("typed provider input refused") from error
    try:
        encoded = json.dumps(body, allow_nan=False, separators=(",", ":")).encode()
    except (ValueError, UnicodeError, RecursionError) as error:
        raise Refused("invalid bounded body") from error
    if len(encoded) > policy.max_request_bytes:
        raise Refused("request size refused")
    return encoded


def read_frame(fd, limit, deadline, cancelled):
    def take(maximum):
        while not cancelled.is_set() and time.monotonic() < deadline:
            ready, _, _ = select.select([fd], [], [], min(0.05, max(0, deadline - time.monotonic())))
            if ready:
                chunk = os.read(fd, maximum)
                if chunk:
                    return chunk
                raise Refused("channel closed")
        raise Refused("cancelled or deadline")

    header = bytearray()
    while not header.endswith(b"\n"):
        header.extend(take(1))
        if len(header) > 32:
            raise Refused("frame header refused")
    match = re.fullmatch(rb"RBINF1 ([1-9][0-9]{0,9})\n", header)
    if not match or int(match[1]) > limit:
        raise Refused("frame length refused")
    remaining = int(match[1])
    body = bytearray()
    while remaining:
        chunk = take(min(65536, remaining))
        body.extend(chunk)
        remaining -= len(chunk)
    return bytes(body)


def response_frame(status, body):
    return RESPONSE_TAG + b" " + str(status).encode() + b" " + str(len(body)).encode() + b"\n" + body


class Broker:
    def __init__(self, policy, credential, cancelled=None):
        if not isinstance(credential, str) or not re.fullmatch(r"[A-Za-z0-9_.+=/-]{8,512}", credential):
            raise Refused("safe synthetic credential required")
        self.policy = policy
        self._credential = credential
        self.cancelled = cancelled if cancelled is not None else threading.Event()
        self.calls_used = 0
        self.receipts = []
        self._lock = threading.Lock()
        try:
            version = subprocess.run(["/usr/bin/curl", "-q", "--version"], capture_output=True,
                                     text=True, timeout=3, check=True,
                                     env={"PATH": os.defpath, "LANG": "C"}).stdout.splitlines()[0]
            match = re.match(r"curl (\d+)\.(\d+)\.(\d+) ", version)
            if not match or tuple(map(int, match.groups())) < (8, 4, 0):
                raise Refused("bounded curl contract unavailable")
            self.curl_version = version
        except (OSError, subprocess.SubprocessError, IndexError) as error:
            raise Refused("bounded curl contract unavailable") from error

    def _request_body(self, frame):
        return safe_body(frame, self.policy)

    def handle(self, frame):
        with self._lock:
            try:
                body = self._request_body(frame)
                if self._credential.encode() in body:
                    raise Refused("credential in request refused")
                if self.cancelled.is_set() or time.monotonic() >= self.policy.deadline:
                    raise Refused("cancelled or deadline")
                if self.calls_used >= self.policy.max_calls:
                    raise Refused("call budget exhausted")
                self.calls_used += 1  # charge the irreversible attempt, including failure
                try:
                    result = self._transfer(body)
                except OSError as error:
                    raise Refused("host transport unavailable") from error
                self.receipts.append({"attempt": self.calls_used, "outcome": "response",
                                      "response_bytes": len(result)})
                return 200, result
            except Refused as error:
                reason = str(error)
                self.receipts.append({"attempts_used": self.calls_used, "outcome": "refused",
                                      "reason": reason})
                return 403, json.dumps({"error": reason}).encode()

    def _transfer(self, body):
        parent = local_directory(ROOT, "target/harness-gateway-probes/broker-attempts")
        work = parent / uuid.uuid4().hex
        work.mkdir(mode=0o700)
        temporary = work / "tmp"
        temporary.mkdir(mode=0o700)
        request, response = work / "request.json", work / "response.bin"
        request.write_bytes(body)
        remaining = self.policy.deadline - time.monotonic()
        if self.cancelled.is_set() or remaining <= 0:
            raise Refused("cancelled or deadline")
        args = ["/usr/bin/curl", "-q", "--silent", "--show-error", "--globoff", "--proxy", "",
                "--proto", "=http,https", "--retry", "0", "--max-time", f"{remaining:.6f}",
                "--max-filesize", str(self.policy.max_response_bytes), "--request", "POST",
                "--header", "Content-Type: application/json", "--config", "-",
                "--data-binary", "@" + str(request), "--output", str(response),
                "--write-out", "%{http_code}\n%{content_type}\n"]
        if self.policy.ca_file is not None:
            args.extend(["--cacert", str(self.policy.ca_file)])
        args.append(self.policy.endpoint)
        config = f'header = "Authorization: Bearer {self._credential}"\n'.encode()
        env = {"PATH": os.defpath, "LANG": "C", "TMPDIR": str(temporary)}
        refusal = None
        try:
            available()
        except OwnershipRefused as error:
            raise Refused("upstream ownership unavailable") from error
        with (work / "stdout").open("wb") as stdout, (work / "stderr").open("wb") as stderr:
            child = subprocess.Popen(args, env=env, stdin=subprocess.PIPE, stdout=stdout,
                                     stderr=stderr, cwd=work, start_new_session=True)
            try:
                child.stdin.write(config)
                child.stdin.close()
                while not exited_unreaped(child):
                    if self.cancelled.is_set() or time.monotonic() >= self.policy.deadline:
                        refusal = "cancelled or deadline"
                        break
                    if response.exists() and response.stat().st_size > self.policy.max_response_bytes:
                        refusal = "upstream size refused"
                        break
                    self.cancelled.wait(0.01)
            except OwnershipRefused as error:
                raise Refused("upstream ownership unavailable") from error
            finally:
                try:
                    kill_and_reap(child, grace=0)
                except OwnershipRefused as error:
                    raise Refused("upstream cleanup unconfirmed") from error
        if refusal:
            raise Refused(refusal)
        if child.returncode != 0:
            raise Refused("upstream transfer refused")
        metadata = (work / "stdout").read_bytes()
        if len(metadata) > 1024:
            raise Refused("upstream metadata refused")
        lines = metadata.decode(errors="replace").splitlines()
        if len(lines) != 2 or lines[0] != "200" or lines[1].split(";", 1)[0] != "text/event-stream":
            raise Refused("upstream status or type refused")
        result = response.read_bytes()
        if not 0 < len(result) <= self.policy.max_response_bytes:
            raise Refused("upstream size refused")
        # Decode event JSON too: escaped strings must not hide a reflected credential.
        normalized = []
        try:
            for line in result.splitlines():
                if line.startswith(b"data: "):
                    normalized.append(strict_json(line[6:]))
            decoded = json.dumps(normalized, ensure_ascii=False).encode()
        except (ValueError, UnicodeError, RecursionError) as error:
            raise Refused("upstream stream refused") from error
        if not normalized or self._credential.encode() in result or self._credential.encode() in decoded:
            raise Refused("upstream credential or stream refused")
        return result
