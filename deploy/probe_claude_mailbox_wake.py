#!/usr/bin/env python3
"""Exercise native Claude Code prompt admission with an owned loopback provider."""

from contextlib import contextmanager, suppress
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import argparse
import json
import os
from pathlib import Path
from queue import Empty, Queue
import shutil
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Thread
from time import monotonic, sleep
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from project_env import local_directory


WAKE = (
    "Check the ReasonBraid mailbox for newly arrived coordination messages "
    "and summarize what needs attention."
)
APPROVAL_CALL_ID = "toolu_rb_approval_fixture"
INPUT_LABELS = (
    (WAKE, "wake"),
    ("Hold for message", "busy"),
    ("Hold for interrupt", "interrupt"),
    ("Request approval", "approval"),
    ("fixture permission denied", "denied"),
    ("Initial ordinary prompt", "ordinary"),
    ("Ordinary recovery", "ordinary"),
    ("Read the fixture greeting", "refusal"),
    ("Read the HTTP error fixture", "http-error"),
)
MOD = r'''
async function record($, name, value) {
    await $.fs.write(`probe-${name}.json`, JSON.stringify(value));
}

export function register(on) {
    let turn = 0;
    let latest = 0;
    on("session.start", async ($, event, next) => {
        const started = await next(event);
        $.clock.every(100, async () => {
            if (!await $.fs.exists("probe-signal.json")) return;
            const signal = JSON.parse(await $.fs.read("probe-signal.json"));
            if (!Number.isInteger(signal) || signal <= latest) return;
            latest = signal;
            await record($, `submitted-${signal}`, { turn });
            const result = await $.prompt.submit({ text: WAKE_TEXT });
            await record($, `admission-${signal}`, { drop: result?.drop ?? null });
        });
        return started;
    });
    on("turn.start", async ($, event, next) => {
        if (event.agentId === undefined) {
            turn += 1;
            await record($, `start-${turn}`, { id: event.turnId });
        }
        return next(event);
    });
    on("turn.complete", async ($, event, next) => {
        if (event.agentId === undefined) {
            await record($, `end-${turn}`, {
                id: event.turnId, reason: event.reason, aborted: event.isAborted,
            });
        }
        return next(event);
    });
}
'''


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def response_frames(model, tool=False, approval_call=None, stop_reason="end_turn"):
    message = {
        "type": "message", "role": "assistant", "id": f"msg_{uuid4().hex}",
        "model": model, "content": [], "stop_reason": None, "stop_sequence": None,
        "usage": {"input_tokens": 20, "output_tokens": 1},
    }
    if tool:
        name, arguments = approval_call or ("Bash", {
            "command": "printf reasonbraid-fixture", "description": "ReasonBraid approval fixture",
        })
        block = {"type": "tool_use", "id": APPROVAL_CALL_ID, "name": name, "input": {}}
        delta = {"type": "input_json_delta", "partial_json": json.dumps(arguments)}
    else:
        block = {"type": "text", "text": ""}
        delta = {"type": "text_delta", "text": "ReasonBraid synthetic answer"}
    frames = [
        ("message_start", {"message": message}),
        ("content_block_start", {"index": 0, "content_block": block}),
        ("content_block_delta", {"index": 0, "delta": delta}),
        ("content_block_stop", {"index": 0}),
        ("message_delta", {"delta": {"stop_reason": "tool_use" if tool else stop_reason,
                                     "stop_sequence": None}, "usage": {"output_tokens": 5}}),
        ("message_stop", {}),
    ]
    for name, fields in frames:
        yield f"event: {name}\ndata: {json.dumps({'type': name, **fields})}\n\n".encode()


def latest_user_input(messages):
    for message in reversed(messages):
        if message["role"] != "user":
            continue
        content = message["content"]
        if isinstance(content, str):
            return content
        # Claude can append system reminder blocks after the actual prompt.
        supplied = [block for block in content
                    if not block.get("text", "").startswith("<system-reminder>")]
        if supplied:
            return json.dumps(supplied)
    return ""


@contextmanager
def provider_fixture(*, resumed_history=None, approval_call=None, error_after_denial=False, hold_wake=False):
    requests = Queue()
    resume_busy = Event()
    resume_interrupted = Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            request = json.loads(self.rfile.read(int(self.headers["content-length"])))
            endpoint = self.path.partition("?")[0]
            if endpoint == "/v1/messages/count_tokens":
                payload = b'{"input_tokens":20}'
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)
                return
            if endpoint != "/v1/messages":
                self.send_error(404)
                return
            content = latest_user_input(request["messages"])
            # A resumed Claude turn can merge consecutive user blocks.
            position, label = max((content.rfind(marker), label) for marker, label in INPUT_LABELS)
            last_content = request["messages"][-1]["content"]
            # DSH can pair a restored tool result with a fresh ordinary or wake prompt.
            if (approval_call and (position < 0 or label not in ("ordinary", "wake"))
                and isinstance(last_content, list)
                and any(block.get("type") == "tool_result" and block.get("tool_use_id") == APPROVAL_CALL_ID
                        for block in last_content)
            ):
                position, label = 0, "approval-result"
            if position < 0:
                requests.put("unrecognized fixture input")
                self.send_error(400)
                return
            if label == "http-error" or (error_after_denial and label == "denied"):
                requests.put(label)
                self.send_error(400)
                return
            if resumed_history is not None and label == "wake" and any(
                message["role"] == "user" and "Initial ordinary prompt" in json.dumps(message["content"])
                for message in request["messages"]
            ):
                resumed_history.set()
            wait = {"busy": resume_busy, "interrupt": resume_interrupted}.get(label)
            if label == "wake" and hold_wake:
                wait = resume_busy
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            requests.put(label)
            if wait is not None and not wait.wait(18):
                return
            with suppress(BrokenPipeError, ConnectionResetError):
                stop_reason = "refusal" if label == "refusal" else "end_turn"
                for frame in response_frames(request["model"], tool=label == "approval",
                                             approval_call=approval_call, stop_reason=stop_reason):
                    self.wfile.write(frame)
                self.wfile.flush()

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            yield server.server_port, requests, resume_busy, resume_interrupted
        finally:
            resume_busy.set()
            resume_interrupted.set()
            server.shutdown()
            worker.join()


def fixture_plugin(work):
    plugin = work / "plugin"
    (plugin / ".claude-plugin").mkdir(parents=True)
    (plugin / "hooks").mkdir()
    (plugin / ".claude-plugin/plugin.json").write_text(json.dumps({
        "name": "reasonbraid-wake-probe", "description": "Owned native mailbox wake fixture",
    }))
    (plugin / "hooks/hooks.json").write_text('{"modules":["./register.js"]}')
    (plugin / "hooks/register.js").write_text(f"const WAKE_TEXT = {json.dumps(WAKE)};\n" + MOD)
    return plugin


class Session:
    def __init__(self, process, workspace, identity):
        self.process = process
        self.work = workspace
        self.identity = identity
        self.frames = Queue()
        self.output = Thread(target=self.collect)
        self.output.start()

    def collect(self):
        try:
            for line in self.process.stdout:
                self.frames.put(json.loads(line))
        finally:
            self.frames.put(None)

    def send(self, value):
        self.process.stdin.write((json.dumps(value) + "\n").encode())
        self.process.stdin.flush()

    def prompt(self, text):
        self.send({"type": "user", "message": {"role": "user", "content": text}})

    def wait_frame(self, predicate, *, timeout=12):
        deadline = monotonic() + timeout
        while monotonic() < deadline:
            try:
                frame = self.frames.get(timeout=max(0.01, deadline - monotonic()))
            except Empty:
                break
            require(frame is not None, "Claude fixture exited before the expected frame")
            if frame.get("session_id") is not None:
                require(frame["session_id"] == self.identity, "Claude changed the fixture session")
            if predicate(frame):
                return frame
        raise RuntimeError("timed out waiting for a Claude frame")

    def control(self, subtype):
        request = f"probe-{subtype}"
        self.send({"type": "control_request", "request_id": request, "request": {"subtype": subtype}})
        frame = self.wait_frame(lambda item: item.get("response", {}).get("request_id") == request)
        require(frame["response"]["subtype"] == "success", f"Claude refused the fixture {subtype}")

    def witness(self, name):
        deadline = monotonic() + 12
        while monotonic() < deadline:
            with suppress(FileNotFoundError, json.JSONDecodeError):
                return json.loads((self.work / f"probe-{name}.json").read_text())
            sleep(0.025)
        raise RuntimeError(f"missing Claude mod witness: {name}")

    def arrive(self, number, current_turn):
        pending = self.work / "probe-signal.next"
        pending.write_text(str(number))
        pending.replace(self.work / "probe-signal.json")
        require(self.witness(f"submitted-{number}")["turn"] == current_turn,
                f"wake {number} was submitted during an unexpected Claude turn")

    def settled(self, turn, reason="answer"):
        start = self.witness(f"start-{turn}")
        end = self.witness(f"end-{turn}")
        require(start["id"] and start["id"] == end["id"] and end["reason"] == reason
                and bool(end.get("aborted")) == (reason == "aborted"),
                f"Claude turn {turn} did not settle with its exact start and expected outcome")

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait()
        self.output.join()


def prepare_claude_fixture(claude, work, port, configure=None, *, config_dir=None):
    workspace = work / "workspace"
    temporary = work / "tmp"
    for directory in (workspace, temporary):
        directory.mkdir(mode=0o700)
    if config_dir is None:
        config_dir = work / "state"
        config_dir.mkdir(mode=0o700)
    session_id = str(uuid4())
    environment = {
        "PATH": os.environ["PATH"], "TERM": "dumb", "LANG": "en_US.UTF-8",
        "CLAUDE_CONFIG_DIR": str(config_dir), "TMPDIR": str(temporary), "TMP": str(temporary),
        "TEMP": str(temporary), "NO_PROXY": "127.0.0.1,localhost",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
    }
    if port is not None:
        environment.update(ANTHROPIC_API_KEY="reasonbraid-loopback-fixture",
                           ANTHROPIC_BASE_URL=f"http://127.0.0.1:{port}")
    settings = {"permissions": {"ask": ["Bash"]}}
    plugin = fixture_plugin(work)
    if configure:
        configure(plugin, workspace, session_id, environment, settings)
    command = [
        claude, "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
        "--session-id", session_id, "--plugin-dir", str(plugin), "--setting-sources", "",
        "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}', "--tools", "Bash",
        "--permission-prompt-tool", "stdio", "--permission-mode", "default",
        "--settings", json.dumps(settings), "--model", "claude-sonnet-5",
        "--max-turns", "4", "--system-prompt", "Reply with a short fixture answer.",
    ]
    if port is not None:
        command.extend(("--debug-file", str(work / "claude-debug.log")))
    return command, workspace, environment, session_id


@contextmanager
def run_claude_fixture(command, workspace, environment, session_id, *, stderr_name="stderr.log"):
    with (workspace.parent / stderr_name).open("wb") as stderr:
        process = subprocess.Popen(command, cwd=workspace, env=environment,
                                   stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=stderr, start_new_session=True)
        session = Session(process, workspace, session_id)
        try:
            yield session
        finally:
            session.close()


@contextmanager
def claude_fixture(claude, work, port, configure=None):
    with run_claude_fixture(*prepare_claude_fixture(claude, work, port, configure)) as session:
        yield session


def provider_request(requests, expected):
    actual = requests.get(timeout=12)
    require(actual == expected, f"expected synthetic request {expected}, got {actual}")


def no_provider_request(requests):
    try:
        actual = requests.get(timeout=0.4)
    except Empty:
        return
    raise RuntimeError(f"unexpected synthetic request while held: {actual}")


def probe(session, requests, resume_busy, resume_interrupted):
    session.control("initialize")
    session.prompt("Initial ordinary prompt")
    provider_request(requests, "ordinary")
    session.settled(1)
    session.arrive(1, 1)
    provider_request(requests, "wake")
    session.settled(2)

    session.prompt("Hold for message")
    provider_request(requests, "busy")
    session.arrive(2, 3)
    no_provider_request(requests)
    resume_busy.set()
    session.settled(3)
    provider_request(requests, "wake")
    session.settled(4)

    session.prompt("Request approval")
    provider_request(requests, "approval")
    permission = session.wait_frame(lambda frame: frame.get("request", {}).get("subtype") == "can_use_tool")
    require(permission["request"]["tool_name"] == "Bash", "unexpected fixture approval target")
    session.arrive(3, 5)
    no_provider_request(requests)
    session.send({"type": "control_response", "response": {"subtype": "success",
                  "request_id": permission["request_id"],
                  "response": {"behavior": "deny", "message": "fixture permission denied"}}})
    provider_request(requests, "denied")
    session.settled(5)
    provider_request(requests, "wake")
    session.settled(6)

    session.prompt("Hold for interrupt")
    provider_request(requests, "interrupt")
    session.arrive(4, 7)
    no_provider_request(requests)
    session.control("interrupt")
    resume_interrupted.set()
    session.settled(7, "aborted")
    require(session.witness("admission-4")["drop"], "interruption kept a queued wake")
    session.arrive(5, 7)
    require(session.witness("admission-5")["drop"], "an interrupted session accepted a wake")
    no_provider_request(requests)

    session.prompt("Ordinary recovery")
    provider_request(requests, "ordinary")
    session.settled(8)
    session.arrive(6, 8)
    provider_request(requests, "wake")
    session.settled(9)
    no_provider_request(requests)


def check_terminal_refusal(session, requests):
    session.control("initialize")
    session.prompt("Initial ordinary prompt")
    provider_request(requests, "ordinary")
    session.settled(1)
    session.wait_frame(lambda frame: frame.get("type") == "result")

    session.prompt("Read the fixture greeting")
    provider_request(requests, "refusal")
    session.settled(2, "refusal")
    result = session.wait_frame(lambda frame: frame.get("type") == "result")
    require(result.get("stop_reason") == "refusal", "Claude did not report a final structured refusal")
    # Native Claude Code may make another provider request within the same turn.
    while not requests.empty():
        provider_request(requests, "refusal")
    require(not (session.work / "probe-start-3.json").exists(), "an unexpected new turn started")


def check_saved_refusal(sdk, workspace, environment, session_id, turn_id):
    # Project only the typed evidence from this loopback fixture after the harness exits.
    reader = r'''
import { pathToFileURL } from 'node:url';
const [entry, session, worktree, turn] = process.argv.slice(1);
const { getSessionMessages } = await import(pathToFileURL(entry).href);
const rows = await getSessionMessages(session, { dir: worktree, limit: 32, includeSystemMessages: true });
const refusals = rows.filter(row => row.type === 'assistant' && row.message?.stop_reason === 'refusal');
const matches = rows.filter(row => row.uuid === turn || row.turnId === turn || row.turn_id === turn
    || row.message?.turnId === turn || row.message?.turn_id === turn);
console.log(JSON.stringify({ refusals: refusals.length,
    refusal_message_ids: new Set(refusals.map(row => row.uuid).filter(id => typeof id === 'string')).size,
    matched_native_turn: matches.length, scoped: rows.every(row => row.session_id === session) }));
'''
    result = subprocess.run(
        ["node", "--input-type=module", "-e", reader, str(sdk / "sdk.mjs"), session_id, str(workspace), turn_id],
        cwd=workspace, env=environment, text=True, capture_output=True, timeout=12, check=True,
    )
    report = json.loads(result.stdout)
    require(report["scoped"] and report["refusal_message_ids"] > 0, "The local SDK missed the fixture refusal evidence")
    require(report["matched_native_turn"] == 0, "The SDK exposed an apparent native turn link that requires qualification")
    version = json.loads((sdk / "package.json").read_text())["version"]
    print(f"CLAUDE-SAVED-REFUSAL: SDK {version} read {report['refusals']} refusal messages "
          f"with {report['refusal_message_ids']} message IDs and no matching native turn ID.")


def check_budget_stop_usage(session, requests):
    session.prompt("Initial ordinary prompt")
    provider_request(requests, "ordinary")
    result = session.wait_frame(lambda item: item.get("type") == "result")
    require(result["subtype"] == "error_max_budget_usd" and result["is_error"] is True,
            "Claude did not report a definitive local budget stop")
    activity = result["usage"]
    require(activity["input_tokens"] == activity["output_tokens"] == 0,
            "The turn totals now include the request that crossed the budget")
    models = list(result["modelUsage"].values())
    require(len(models) == 1, "The budget fixture must have only one model request")
    model, = models
    require(model["inputTokens"] == 20 and model["outputTokens"] == 5
            and model["cacheCreationInputTokens"] == model["cacheReadInputTokens"] == 0
            and result["total_cost_usd"] > 0,
            "The per-model accounting lost the request that crossed the budget")
    no_provider_request(requests)
    print("CLAUDE BUDGET STOP: turn totals were 0 input and 0 output, and per-model totals were 20 and 5")


def check_api_failure_usage(claude):
    parent = local_directory(ROOT, "target/claude-mailbox-probe")
    with TemporaryDirectory(dir=parent) as scratch, provider_fixture() as fixture:
        port, requests, _, _ = fixture
        prepared = prepare_claude_fixture(claude, Path(scratch), port)
        with run_claude_fixture(*prepared) as session:
            session.prompt("Read the HTTP error fixture")
            provider_request(requests, "http-error")
            initial = session.wait_frame(lambda item: item.get("type") == "result")
            require(initial["is_error"] is True and initial["api_error_status"] == 400
                    and initial["subtype"] == "success" and not initial["modelUsage"]
                    and initial["total_cost_usd"] == 0,
                    "The initial HTTP failure changed its reported verdict or zeroed usage")
        while not requests.empty():
            provider_request(requests, "http-error")

    with TemporaryDirectory(dir=parent) as scratch, provider_fixture(error_after_denial=True) as fixture:
        port, requests, _, _ = fixture
        prepared = prepare_claude_fixture(claude, Path(scratch), port)
        with run_claude_fixture(*prepared) as session:
            session.control("initialize")
            session.prompt("Request approval")
            provider_request(requests, "approval")
            permission = session.wait_frame(lambda item: item.get("request", {}).get("subtype") == "can_use_tool")
            require(permission["request"]["tool_name"] == "Bash", "Unexpected fixture tool")
            session.send({"type": "control_response", "response": {"subtype": "success",
                          "request_id": permission["request_id"],
                          "response": {"behavior": "deny", "message": "fixture permission denied"}}})
            provider_request(requests, "denied")
            after_work = session.wait_frame(lambda item: item.get("type") == "result")
            require(after_work["is_error"] is True and after_work["api_error_status"] == 400
                    and after_work["subtype"] == "success", "The final HTTP error was not an exact failed result")
            models = list(after_work["modelUsage"].values())
            require(len(models) == 1 and models[0]["inputTokens"] == 20
                    and models[0]["outputTokens"] == 5 and after_work["total_cost_usd"] > 0,
                    "The failed result lost the measured earlier request")
        while not requests.empty():
            provider_request(requests, "denied")

    with TemporaryDirectory(dir=parent) as scratch, provider_fixture() as fixture:
        port, requests, release, _ = fixture
        prepared = prepare_claude_fixture(claude, Path(scratch), port)
        with run_claude_fixture(*prepared) as session:
            session.prompt("Hold for message")
            provider_request(requests, "busy")
            session.process.kill()
            release.set()
            require(session.process.wait(timeout=8) == -signal.SIGKILL, "The fixture process was not stopped")
            session.output.join(timeout=8)
            require(not session.output.is_alive(), "The stopped fixture still has an open stream")
            while not session.frames.empty():
                frame = session.frames.get_nowait()
                require(frame is None or frame.get("type") != "result",
                        "A final result unexpectedly survived the in-flight process loss")
    print("CLAUDE API FAILURE: retained exact HTTP errors with zero and measured usage, and no result after process loss")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--terminal-refusal", action="store_true", help="check the native terminal refusal event")
    modes.add_argument("--saved-refusal-sdk", type=Path, help="read the closed fixture using a local Claude Agent SDK package")
    modes.add_argument("--budget-stop-usage", action="store_true", help="compare reported token totals after a local budget stop")
    modes.add_argument("--api-failure-usage", action="store_true", help="compare HTTP error receipts with process loss")
    arguments = parser.parse_args()
    binary = shutil.which("claude")
    require(binary, "claude must be available on PATH")
    if arguments.api_failure_usage:
        check_api_failure_usage(binary)
        raise SystemExit(0)
    sdk = None
    if arguments.saved_refusal_sdk:
        sdk = (ROOT / arguments.saved_refusal_sdk).resolve(strict=True)
        require(sdk.is_relative_to(ROOT) and (sdk / "sdk.mjs").is_file(), "Use the SDK package in this checkout")
    with TemporaryDirectory(dir=local_directory(ROOT, "target/claude-mailbox-probe")) as temporary:
        with provider_fixture() as (port, requests, resume_busy, resume_interrupted):
            command, workspace, environment, session_id = prepare_claude_fixture(binary, Path(temporary), port)
            if arguments.budget_stop_usage:
                command.extend(["--max-budget-usd", "0.000001"])
            with run_claude_fixture(command, workspace, environment, session_id) as session:
                if arguments.budget_stop_usage:
                    check_budget_stop_usage(session, requests)
                elif arguments.terminal_refusal or sdk is not None:
                    check_terminal_refusal(session, requests)
                else:
                    probe(session, requests, resume_busy, resume_interrupted)
                if sdk is not None:
                    turn_id = session.witness("end-2")["id"]
        if sdk is not None:
            check_saved_refusal(sdk, workspace, environment, session_id, turn_id)
    if arguments.terminal_refusal:
        print("CLAUDE-TERMINAL-REFUSAL: native completion and structured result matched the refused turn")
    elif sdk is None and not arguments.budget_stop_usage:
        print("CLAUDE-MAILBOX-WAKE: native idle, busy, approval and interruption controls passed")
