#!/usr/bin/env python3
"""Exercise independent mailbox peers against a private ReasonBraid instance."""

import argparse
from contextlib import ExitStack, contextmanager, nullcontext
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import socket
import subprocess
from tempfile import mkdtemp
from urllib.parse import urlsplit
from uuid import uuid4

from probe_claude_cli_mailbox_wake import MOD, no_request_during_recheck, write_private
from probe_claude_mailbox_wake import (
    prepare_claude_fixture,
    provider_fixture as claude_provider,
    provider_request,
    run_claude_fixture,
)
from probe_codex_mailbox_wake import (
    ROOT,
    WAKE,
    app_server,
    isolate_codex,
    local_directory,
    provider_fixture,
    provider_posts,
    require,
    timestamp,
)
from probe_codex_terminal_lifecycle import seed
from probe_dsh_mailbox_arrival import settled_dsh_receipt
from probe_dsh_mailbox_pairing import PAIRING as DSH_PAIRING
from probe_dsh_mailbox_wake import acp
from probe_mailbox_host_supervisor import fixture_worktree, local_supervisor
from probe_multi_peer_mailbox_link import relay
from probe_pi_listener_exit import wait_for
from probe_wake_receipts import codex_settled_messages, settled_wake_receipt


RB = ROOT / "target/debug/rb"
CLAUDE_PROFILE = ROOT / "target/multi-peer-claude-auth"
CLAUDE_MODEL = "claude-sonnet-5-5"


def open_ports():
    with socket.socket() as server, socket.socket() as postgres:
        for endpoint in (server, postgres):
            endpoint.bind(("127.0.0.1", 0))
        return server.getsockname()[1], postgres.getsockname()[1]


class LocalService:
    def __init__(self, work):
        self.work = work
        self.port, self.pg_port = open_ports()
        self.origin = f"http://127.0.0.1:{self.port}"
        self.storage = ROOT / ".project-data/reasonbraid-local" / str(self.port)
        require(not self.storage.exists(), "The selected port already has a retained ReasonBraid instance")
        self.child = None
        self.onboarding = None
        self.launches = 0

    def start(self):
        require(self.child is None, "Stop the private service before restarting it")
        self.launches += 1
        log_path = self.work / f"server-launch-{self.launches}.log"
        detail = f"See {log_path.relative_to(ROOT)}"
        env = {**os.environ, "NO_PROXY": "localhost,127.0.0.1"}
        env.pop("REASONBRAID_LOCAL_HOST_APP", None)
        env.pop("REASONBRAID_LOCAL_SERVICE_START", None)
        command = ["bash", "scripts/dev.sh", "--prebuilt", "--retain-data", "--port", str(self.port),
                   "--pg-port", str(self.pg_port)]
        with log_path.open("wb") as log:
            self.child = subprocess.Popen(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                          stdout=log, stderr=subprocess.STDOUT, start_new_session=True)

        def link():
            require(self.child.poll() is None, f"The isolated service stopped. {detail}")
            return next((line for line in log_path.read_text().splitlines()
                         if line.startswith(f"{self.origin}/onboarding?tenant_id=ten_")), None)

        current = wait_for(link, "the isolated server's onboarding link", timeout=30)
        require(self.onboarding is None or self.onboarding == current, "Restart changed the isolated onboarding link")
        self.onboarding = current

    def stop(self):
        if self.child is None:
            return
        if self.child.poll() is None:
            self.child.send_signal(signal.SIGTERM)
        require(self.child.wait(timeout=25) == 143,
                f"The isolated service did not shut down cleanly. See {self.work.relative_to(ROOT)}")
        for port in (self.port, self.pg_port):
            with socket.socket() as probe:
                probe.settimeout(1)
                require(probe.connect_ex(("127.0.0.1", port)) != 0,
                        "An isolated server port stayed open after shutdown")
        self.child = None


@contextmanager
def local_service(work):
    service = LocalService(work)
    try:
        service.start()
        yield service
    finally:
        service.stop()
        if service.onboarding is not None:
            require(service.storage.is_dir() and not service.storage.is_symlink(), "The isolated data directory changed")
            shutil.rmtree(service.storage)


class Peer:
    def __init__(self, work, name, onboarding, *, checkout_state=False):
        self.name = name
        self.origin = onboarding.partition("/onboarding?")[0]
        self.home = work / name
        self.home.mkdir(mode=0o700)
        self.workspace = self.home / "workspace"
        if checkout_state:
            self.workspace.mkdir(mode=0o700)
            private = self.workspace / ".mailbox"
            private.mkdir(mode=0o700)
        else:
            private = fixture_worktree(self.workspace)
        self.repository = ROOT if checkout_state else self.workspace
        self.state = private / "cli"
        self.env = {**os.environ, "REASONBRAID_CLI_STATE": str(self.state.relative_to(self.repository)),
                    "NO_PROXY": "localhost,127.0.0.1"}
        self.env.pop("REASONBRAID_SERVER", None)
        self.mailbox("connect", onboarding, "--enroll", name, "--save-only")
        principal = json.loads((self.state / "state.json").read_text())["principals"][name]
        self.role_id = principal["id"]
        self.tenant_id = principal["tenant"]

    def mailbox(self, *args, payload=None, failure=False):
        result = subprocess.run([RB, "mailbox", *args], cwd=self.workspace, env=self.env,
                                input=payload, capture_output=True, text=True, timeout=15)
        if failure:
            require(result.returncode != 0 and result.stderr.strip(),
                    f"{self.name} mailbox {args[0]} succeeded despite the fixture fault")
            return result.stderr
        require(result.returncode == 0, f"{self.name} mailbox {args[0]} failed: {result.stderr.strip()}")
        return result.stdout

    def status(self):
        return json.loads(self.mailbox("listener", "status", "--as", self.name, "--stream", "--owner", "--harness"))

    def ready(self):
        status = self.status()
        if status["stream"] == "ready" and status["owned"] and status["managed"]:
            return status["owner"]["worker"]["registration"]
        return None

    def reconnecting(self, registration):
        status = self.status()
        return (status["stream"] == "reconnecting" and status["owned"] and status["managed"]
                and status["owner"]["worker"]["registration"] == registration)

    def stop(self):
        self.mailbox("listener", "stop", "--as", self.name)
        wait_for(lambda: not self.status()["owned"], f"the {self.name} fixture listener to stop")


def send_message(sender, recipient, *, body=None, kind="question"):
    if body is None:
        body = f"Synthetic round trip from {sender.name} to {recipient.name} for {uuid4().hex}."
    key = f"peer-trial-{uuid4().hex}"
    options = ("send", recipient.name, body, "--as", sender.name, "--enrollment-name",
               "--kind", kind, "--idempotency-key", key, "--json")
    original = json.loads(sender.mailbox(*options))
    replay = json.loads(sender.mailbox(*options))
    message_id = original["message_id"]
    require(replay["message_id"] == message_id and replay["replayed"], "Retry changed the original send receipt")
    return message_id, body


def read_message(recipient, delivery, before_read):
    message_id, body = delivery
    if before_read is not None:
        before_read(message_id)
    messages = json.loads(recipient.mailbox("wait", "--as", recipient.name, "--until-mail", "--json"))["messages"]
    require([(item["message_id"], item["body"]) for item in messages] == [(message_id, body)],
            "The recipient did not read the single exact message")


def empty_inbox(recipient):
    remaining = json.loads(recipient.mailbox("inbox", "--as", recipient.name, "--json"))["messages"]
    require(not remaining, "The acknowledged message remained queued")


def settle_message(recipient, delivery, before_read):
    read_message(recipient, delivery, before_read)
    recipient.mailbox("ack", delivery[0], "--as", recipient.name)
    empty_inbox(recipient)


def exchange_message(sender, recipient, *, before_read=None):
    settle_message(recipient, send_message(sender, recipient), before_read)


def exercise_link_faults(peer, sibling, sender, link, registrations, wake, sibling_wake):
    original, unaffected = registrations[:2]
    for _ in range(2):
        require(link.block_streams(), "The receiver had no active link to interrupt")
        wait_for(lambda: peer.reconnecting(original), "the same receiver to report a stream interruption")
        # HTTP mail stays usable for both worktrees while this receiver's SSE is held.
        exchange_message(peer, sibling, before_read=sibling_wake)
        queued = send_message(sender, peer)
        require(peer.reconnecting(original) and sibling.ready() == unaffected,
                "The isolated stream failure disrupted the other worktree")
        link.restore_streams()
        wait_for(lambda: peer.ready() == original, "the same receiver to recover its stream")
        settle_message(peer, queued, wake)

    hints = link.duplicate_count()
    delivery = send_message(sender, peer)
    wait_for(lambda: link.duplicate_count() > hints, "the relay to replay an actual server arrival hint")
    read_message(peer, delivery, wake)
    message_id = delivery[0]
    link.lose_ack_reply(message_id)
    ack = ("ack", message_id, "--as", peer.name, "--json")
    peer.mailbox(*ack, failure=True)
    original_ack = link.lost_receipt()
    require(original_ack and original_ack["message_id"] == message_id and not original_ack["replayed"],
            "The relay lost no successful first acknowledgement")
    empty_inbox(peer)
    replay = json.loads(peer.mailbox(*ack))
    require(replay == {**original_ack, "replayed": True}, "Retry changed the first acknowledgement receipt")
    empty_inbox(peer)


def exercise_retained_restart(service, peers, link, registrations, wake, sibling_wake):
    receiver, sibling = peers[:2]
    original, unaffected = registrations[:2]
    acknowledged = send_message(receiver, sibling)
    read_message(sibling, acknowledged, sibling_wake)
    ack = ("ack", acknowledged[0], "--as", sibling.name, "--json")
    first_ack = json.loads(sibling.mailbox(*ack))
    empty_inbox(sibling)

    require(link.block_streams(), "The receiver had no active link before the restart")
    wait_for(lambda: receiver.reconnecting(original), "the receiver to report reconnecting before mail is queued")
    pending = send_message(peers[-1], receiver)
    service.stop()
    wait_for(lambda: all(peer.reconnecting(registration) for peer, registration in zip(peers, registrations)),
             "all original subscriptions to report the retained service outage")
    service.start()
    wait_for(lambda: sibling.ready() == unaffected, "the sibling to reconnect to the retained service")
    require(receiver.reconnecting(original), "The paused stream recovered before the relay was restored")
    link.restore_streams()
    wait_for(lambda: [peer.ready() for peer in peers] == registrations, "all original subscriptions to reconnect")
    settle_message(receiver, pending, wake)

    replay = json.loads(sibling.mailbox(*ack))
    require(not first_ack["replayed"] and replay == {**first_ack, "replayed": True},
            "The retained restart changed the original acknowledgement")
    archived = json.loads(sibling.mailbox("read-acknowledged", acknowledged[0], "--as", sibling.name, "--json"))
    require((archived["message_id"], archived["body"], archived["acknowledged_at"])
            == (*acknowledged, first_ack["acknowledged_at"]), "The retained restart changed the acknowledged mail")
    empty_inbox(sibling)
    exchange_message(receiver, sibling, before_read=sibling_wake)


@contextmanager
def codex_session(peer, sender, *, live, mailbox_mcp=None, developer_instructions=None,
                  wake_senders=(), wake_kinds=("question",)):
    codex = shutil.which("codex")
    require(codex, "Install Codex to run the stock native wake fixture")
    expected = set()
    with ExitStack() as contexts:
        cwd = peer.home
        native_work = peer.state.parent / "native"
        native_work.mkdir(mode=0o700)
        native = native_work / "codex"
        requests = None
        if live:
            native.mkdir(mode=0o700)
            temporary = native_work / "temporary"
            temporary.mkdir(mode=0o700)
            auth = native / "auth.json"
            contexts.callback(auth.unlink, missing_ok=True)
            shutil.copyfile(Path.home() / ".codex/auth.json", auth)
            auth.chmod(0o600)
            instructions = developer_instructions or (
                "This is a synthetic wake test. On the initial baseline, reply MAILBOX_FIXTURE_READY. "
                "On each ReasonBraid mailbox wake, call read_inbox once, acknowledge the exact message ID once, "
                "and reply MAILBOX_FIXTURE_DONE. Use only these two mailbox tools."
                if mailbox_mcp else
                "This is a synthetic wake test. Reply with exactly MAILBOX_FIXTURE_READY to each prompt. "
                "The test driver reads and acknowledges mail."
            )
            (native / "config.toml").write_text(
                'model = "gpt-6-luna"\nmodel_reasoning_effort = "medium"\n'
                'approval_policy = "never"\nsandbox_mode = "read-only"\nweb_search = "disabled"\n'
                f'developer_instructions = {json.dumps(instructions)}\n'
                'cli_auth_credentials_store = "file"\ncheck_for_update_on_startup = false\n'
                'project_doc_max_bytes = 0\n[analytics]\nenabled = false\n'
                '[feedback]\nenabled = false\n[agents]\nenabled = false\n'
                '[features]\nhooks = false\napps = false\nplugins = false\n'
                'shell_snapshot = false\nshell_tool = false\nview_image = false\nmulti_agent_v2 = false\n'
                'goals = false\n[features.code_mode]\nenabled = false\n'
                + (mailbox_mcp or ""), encoding="utf-8",
            )
            model_env = {"PATH": f"{RB.parent}{os.pathsep}{os.defpath}", "CODEX_HOME": str(native),
                         "TMPDIR": str(temporary), "NO_PROXY": "localhost,127.0.0.1",
                         "REASONBRAID_CLI_STATE": peer.env["REASONBRAID_CLI_STATE"]}
            if mailbox_mcp:
                status = subprocess.run([codex, "features", "list"], cwd=peer.workspace, env=model_env,
                                        capture_output=True, text=True, timeout=10)
                disabled = {fields[0] for line in status.stdout.splitlines()
                            if (fields := line.split()) and fields[-1] == "false"}
                require(status.returncode == 0 and {"shell_tool", "view_image", "apps", "multi_agent_v2"} <= disabled,
                        "The authenticated mailbox fixture did not disable unrelated stock tools")
        else:
            port, requests = contexts.enter_context(provider_fixture())
            model_env = isolate_codex(native_work, port)
        endpoint = peer.state.parent / "s"
        with app_server(codex, model_env, cwd, endpoint, "codex-daemon"):
            thread = seed(codex, peer.workspace, endpoint, model_env)
            profile = {
                "pairing": {"role_id": peer.role_id, "thread_id": thread,
                            "workspace": str(peer.workspace), "socket": str(endpoint)},
                "senders": [sender.role_id, *wake_senders], "kinds": list(wake_kinds),
                "since": timestamp(-60), "expires_at": timestamp(300),
            }
            peer.env["CODEX_HOME"] = str(native)
            peer.mailbox("wake", "codex-configure", "--as", peer.name, payload=json.dumps(profile))

            def settlement(message_id):
                expected.add(message_id)

                def complete():
                    if not any(peer.state.glob("listeners/*/wake-receipts/*/settled-index/state.json")):
                        return False
                    return codex_settled_messages(peer.state, thread) == expected

                wait_for(complete, "the exact Codex wake receipt", timeout=90 if live else 25)

            yield settlement
            if requests is not None:
                posts = provider_posts(requests, expected_count=1 + len(expected))
                require(all(WAKE in row["body"] for row in posts[1:]), "A native Codex wake used a different prompt")
            else:
                rollout, = native.glob(f"sessions/**/rollout-*{thread}.jsonl")
                with rollout.open(encoding="utf-8") as lines:
                    items = [json.loads(line) for line in lines]
                tool_types = {"function_call", "custom_tool_call"}
                if not mailbox_mcp:
                    require(not any(row["type"] == "response_item" and row["payload"].get("type") in tool_types
                                    for row in items), "The authenticated Codex fixture attempted a tool call")
                completed = [row["payload"]["turn_id"] for row in items
                             if row["type"] == "event_msg" and row["payload"].get("type") == "task_complete"]
                require(len(set(completed)) == len(completed) == len(expected) + 1,
                        "The authenticated Codex thread did not complete one turn per tested wake")


def claude_auth_profile():
    claude = shutil.which("claude")
    require(claude, "Install Claude Code to run the authenticated wake test")
    require(CLAUDE_PROFILE.is_dir() and CLAUDE_PROFILE.resolve() == CLAUDE_PROFILE,
            "Create the private target/multi-peer-claude-auth directory before signing in")
    info = CLAUDE_PROFILE.stat()
    require(info.st_uid == os.geteuid() and info.st_mode & 0o077 == 0
            and info.st_dev == ROOT.stat().st_dev, "The Claude test profile must be private and on the checkout volume")
    environment = {"PATH": os.environ["PATH"], "CLAUDE_CONFIG_DIR": str(CLAUDE_PROFILE),
                   "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1"}
    status = subprocess.run([claude, "auth", "status"], cwd=ROOT, env=environment,
                            capture_output=True, timeout=15, check=False)
    try:
        signed_in = status.returncode == 0 and json.loads(status.stdout).get("loggedIn") is True
    except (ValueError, AttributeError):
        signed_in = False
    require(signed_in, "Sign in with Claude Code using the dedicated target/multi-peer-claude-auth profile")
    return CLAUDE_PROFILE


def authenticated_claude_result(session, expected=None):
    observed_model = False

    def finished(frame):
        nonlocal observed_model
        if frame.get("type") == "assistant":
            message = frame["message"]
            model = message.get("model", "")
            require(model == CLAUDE_MODEL or model.startswith(f"{CLAUDE_MODEL}-"),
                    "The authenticated Claude turn used an unexpected model")
            require(all(block.get("type") != "tool_use" for block in message.get("content", ())),
                    "The authenticated Claude turn attempted a tool call")
            observed_model = True
        return frame.get("type") == "result"

    result = session.wait_frame(finished, timeout=60)
    require(observed_model and result.get("session_id") == session.identity and result.get("subtype") == "success",
            "The authenticated Claude turn did not finish in its original Sonnet session")
    if expected is not None:
        require(result.get("result", "").strip() == expected, "Claude did not return the exact history check")


@contextmanager
def claude_session(peer, sender, *, expected_wakes, live_profile=None):
    claude = shutil.which("claude")
    require(claude, "Install Claude Code to run the stock native wake fixture")
    runtime = peer.state.parent / "native"
    runtime.mkdir(mode=0o700)
    grant = runtime / "wake.json"

    def configure(plugin, _workspace, _session, _env, settings):
        for module in ("register.js", "wake.js"):
            shutil.copyfile(MOD / "hooks" / module, plugin / "hooks" / module)
        manifest = json.loads((MOD / ".claude-plugin/plugin.json").read_text())
        manifest["userConfig"]["wakeGrant"]["default"] = str(grant.relative_to(peer.repository))
        (plugin / ".claude-plugin/plugin.json").write_text(json.dumps(manifest), encoding="utf-8")
        settings["sandbox"] = {"enabled": True, "network": {"strictAllowlist": True,
                                                              "allowedDomains": [urlsplit(peer.origin).netloc]}}

    provider = nullcontext((None, None, None, None)) if live_profile else claude_provider()
    with provider as (port, requests, _, _):
        command, _, env, _ = prepare_claude_fixture(claude, runtime, port, configure, config_dir=live_profile)
        command[command.index("--model") + 1] = CLAUDE_MODEL
        # Leave room to detect an unexpected model request after the planned turns.
        command[command.index("--max-turns") + 1] = str(expected_wakes + (3 if live_profile else 2))
        command.extend(("--effort", "medium"))
        if live_profile:
            env["CLAUDE_CODE_DISABLE_CLAUDE_MDS"] = "1"
            command[command.index("--tools") + 1] = ""
        flag = command.index("--session-id")
        options = shlex.join(command[flag + 2:])
        wrappers = runtime / "bin"
        wrappers.mkdir(mode=0o700)
        wrapper = wrappers / "claude"
        wrapper.write_text(f'''#!/bin/sh
attempt=0
while [ ! -r {shlex.quote(str(grant))} ]; do
    [ "$attempt" -lt 100 ] || exit 1
    attempt=$((attempt + 1))
    sleep 0.05
done
exec {shlex.join(command[:flag])} "$@" {options}
''', encoding="utf-8")
        wrapper.chmod(0o700)
        client = wrappers / "rb"
        client.write_text(f'#!/bin/sh\nunset NO_PROXY no_proxy\nexec {shlex.quote(str(RB))} "$@"\n', encoding="utf-8")
        client.chmod(0o700)
        env.update(PATH=f"{wrappers}{os.pathsep}{RB.parent}{os.pathsep}{env['PATH']}",
                   REASONBRAID_CLI_STATE=peer.env["REASONBRAID_CLI_STATE"],
                   CLAUDE_CODE_DISABLE_TERMINAL_TITLE="1")
        configured = Path(env["CLAUDE_CONFIG_DIR"]).relative_to(peer.repository)
        terminal = [RB, "mailbox", "listener", "claude-terminal", "--as", peer.name,
                    "--config-dir", str(configured)]
        with run_claude_fixture(terminal, peer.workspace, env, None) as session:
            owner = wait_for(lambda: peer.status().get("claude_terminal"), "the exact Claude session owner")
            identity = owner["session_id"]
            session.identity = identity
            write_private(grant, {"role": peer.name, "session": identity, "senders": [sender.role_id],
                                  "kinds": ["question"], "since": timestamp(-60),
                                  "expiresAt": timestamp(900 if live_profile else 300)})
            session.control("initialize")
            if live_profile:
                marker = f"RB_RETENTION_{uuid4().hex[:12]}"
                session.prompt(f"Remember this marker for later: {marker}. Reply exactly RB_READY.")
                authenticated_claude_result(session, "RB_READY")
            else:
                session.prompt("Initial ordinary prompt")
                provider_request(requests, "ordinary")
                result = session.wait_frame(lambda item: item.get("type") == "result")
                require(result.get("subtype") == "success", "The ordinary Claude turn did not complete")
            report = peer.status()
            binding = report["owner"]["binding"]
            scope = sha256(json.dumps(["claude", identity], separators=(",", ":")).encode()).hexdigest()
            receipts = peer.state / "listeners" / binding / "wake-receipts" / scope

            def settlement(message_id):
                if live_profile:
                    authenticated_claude_result(session)
                else:
                    provider_request(requests, "wake")

                def complete():
                    record = receipts / "state.json"
                    return record.is_file() and settled_wake_receipt(receipts, json.loads(record.read_text()), message_id)

                wait_for(complete, "the exact Claude Code wake receipt")
                require(peer.status()["claude_terminal"]["session_id"] == identity,
                        "Claude Code replaced the original session during wake")
                if not live_profile:
                    no_request_during_recheck(requests)

            yield settlement
            if live_profile:
                session.prompt("Return exactly the marker I asked you to remember in the first turn.")
                authenticated_claude_result(session, marker)
        require(session.process.returncode == 0, "The Claude Code fixture did not stop cleanly")


def configure_live_pi(peer, sender, *, prepare_extensions=None, wake_senders=(), wake_kinds=("question",)):
    pi = shutil.which("pi")
    require(pi and os.environ.get("DEEPSEEK_API_KEY"), "The live Pi test requires stock Pi and DeepSeek credentials")
    private = peer.state.parent
    agent = private / "pi"
    agent.mkdir(mode=0o700)
    sessions = agent / "sessions"
    sessions.mkdir(mode=0o700)
    identity = str(uuid4())
    session = sessions / "ordinary.jsonl"
    session.write_text(json.dumps({"type": "session", "version": 3, "id": identity,
                                   "cwd": str(peer.workspace), "timestamp": timestamp()}) + "\n", encoding="utf-8")
    write_private(agent / "settings.json", {"defaultProvider": "deepseek", "defaultModel": "deepseek-flash",
                                           "defaultProjectTrust": "always", "defaultTools": []})
    peer.env.update(PI_CODING_AGENT_DIR=str(agent), BUN_INSTALL_CACHE_DIR=str(private / "bun"))
    result = subprocess.run([pi, "--provider", "deepseek", "--model", "deepseek-flash", "--approve", "--no-tools",
                             "--no-extensions", "--session", str(session), "--print",
                             "Reply with exactly MAILBOX_FIXTURE_READY. This is synthetic test data."],
                            cwd=peer.workspace, env=peer.env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, timeout=35)
    require(result.returncode == 0 and result.stdout.strip() == "MAILBOX_FIXTURE_READY",
            "The DeepSeek Flash baseline did not finish in stock Pi")
    history = [json.loads(line) for line in session.read_text().splitlines()]
    # Start from the same retained ordinary close as the stock Pi recovery probe.
    closure = {"type": "custom", "customType": "reasonbraid-mailbox-session-phase", "id": uuid4().hex[:8],
               "parentId": history[-1]["id"], "timestamp": timestamp(),
               "data": {"version": 1, "session": identity, "phase": "closed_idle", "ownerLease": True}}
    with session.open("a", encoding="utf-8") as output:
        print(json.dumps(closure, separators=(",", ":")), file=output)
    extensions = peer.workspace / ".pi/extensions"
    extensions.mkdir(parents=True, mode=0o700)
    follower = ROOT / "crates/reasonbraid-cli/integrations/pi/mailbox.mjs"
    (extensions / "reasonbraid-mailbox.js").write_text(
        f"import mailbox from {json.dumps(str(follower))};\n"
        f"export default pi => mailbox(pi, {{ role: {json.dumps(peer.name)}, follow: true }});\n",
        encoding="utf-8",
    )
    if prepare_extensions is not None:
        prepare_extensions(extensions)
    profile = private / "pi-wake.json"
    write_private(profile, {"server": peer.origin, "tenant_id": peer.tenant_id, "role": peer.name,
                            "grant": {"session": identity, "senders": [sender.role_id, *wake_senders], "kinds": list(wake_kinds),
                                      "since": timestamp(-60), "expiresAt": timestamp(300)},
                            "recovery": {"agent_directory": str(agent.relative_to(peer.workspace)),
                                         "session_file": str(session.relative_to(peer.workspace))}})
    peer.mailbox("listener", "save-wake-profile", "--as", peer.name, "--harness", "pi",
                 "--profile", str(profile.relative_to(peer.workspace)))
    scope = sha256(json.dumps(["pi", identity], separators=(",", ":")).encode()).hexdigest()

    def settlement(message_id):
        binding = peer.status()["owner"]["binding"]
        receipts = peer.state / "listeners" / binding / "wake-receipts" / scope

        def complete():
            native = peer.status().get("pi_wake", {})
            launch = native.get("launcher", {})
            record = receipts / "state.json"
            return (launch.get("successful") is True and native.get("retained_phase") == "closed_idle"
                    and record.is_file() and settled_wake_receipt(receipts, json.loads(record.read_text()), message_id))

        wait_for(complete, "the exact live Pi wake to settle and close", timeout=40)

    return settlement


def watch_worktree(peer, env):
    env = {**env, "PATH": f"{RB.parent}{os.pathsep}{env['PATH']}"}
    command = ["python3", "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
               "--worktree", "--saved-state-dir", str(peer.state.relative_to(peer.workspace))]
    return local_supervisor(command, peer.workspace, env, peer.home / "host-supervisor.log")


@contextmanager
def dsh_session(peer, sender, *, fixture=None):
    dsh = shutil.which("dsh")
    require(dsh, "Install DSH to run the stock native wake fixture")
    runtime = peer.state.parent / "dsh"
    runtime.mkdir(mode=0o700)
    home = runtime / "profile"
    env = {"PATH": os.environ["PATH"], "DSH_TELEMETRY_MODE": "DISABLED",
           "NO_PROXY": "localhost,127.0.0.1", "REASONBRAID_CLI_STATE": peer.env["REASONBRAID_CLI_STATE"]}
    if fixture is None:
        key = os.environ.get("DEEPSEEK_API_KEY")
        require(key, "The live DSH test requires DeepSeek credentials")
        env["DEEPSEEK_API_KEY"] = key
    else:
        port, requests, _, _ = fixture
        env.update(DEEPSEEK_API_KEY="reasonbraid-synthetic-fixture", DEEPSEEK_BASE_URL=f"http://127.0.0.1:{port}")
    for variable, directory in (("DSH_HOME", "profile"), ("DSH_AGENTS_HOME", "agents"), ("TMPDIR", "tmp"),
                                ("XDG_CACHE_HOME", "cache"), ("XDG_CONFIG_HOME", "config"),
                                ("XDG_STATE_HOME", "state"), ("XDG_DATA_HOME", "data")):
        path = runtime / directory
        path.mkdir(mode=0o700)
        env[variable] = str(path)

    guard = runtime / "deny-tools.mjs"
    guard.write_text(
        'export const inject = ["tools"];\n'
        'export function apply(ctx) {\n'
        '    const reason = "The external test driver handles all mailbox actions.";\n'
        '    ctx.on("tools/pre-execute", async () => ({kind: "deny", reason}));\n'
        '    ctx.tools.guard(() => reason);\n'
        '}\n',
        encoding="utf-8",
    )
    terminal_patch = runtime / "terminal.patch.yml"
    terminal_patch.write_text(
        '- id: agent-default-model\n  config: {provider: deepseek-official, model: deepseek-flash}\n'
        '- id: agent-instructions\n  disabled: true\n'
        '- id: session-log-deepseek\n  config: {enabled: false}\n'
        '- id: system-prompt\n  config: {personaPrefix: "This is a synthetic wake test. Reply with exactly '
        'MAILBOX_FIXTURE_READY to each prompt. The external test driver handles all mailbox actions."}\n'
        f'- insert:\n    - id: rb-fixture-deny-tools\n      name: {json.dumps(guard.as_uri())}\n',
        encoding="utf-8",
    )
    scope = {"cwd": str(peer.workspace), "mcpServers": []}
    with acp(dsh, peer.home, env, terminal_patch, "dsh-original") as native:
        identity = native.call("session/new", scope)["sessionId"]
        native.session = identity
        prompt = native.prompt("Initial ordinary prompt")
        if fixture is not None:
            provider_request(requests, "ordinary")
        native.completed(prompt)
        require(native.assistant_updates > 0, "The ordinary stock DSH model turn produced no reply")
        native.call("session/close", {"sessionId": identity})

    grant = runtime / "wake.json"
    write_private(grant, {"role": peer.name, "session": identity, "senders": [sender.role_id],
                          "kinds": ["question"], "since": timestamp(-60), "expiresAt": timestamp(300)})
    grant_path = str(grant.relative_to(peer.workspace))
    recovery_patch = runtime / "recovery.patch.yml"
    pairing = {"role": peer.name, "session": identity, "workspace": ".", "grant": grant_path,
               "managedRecovery": True}
    recovery_overlay = (terminal_patch.read_text(encoding="utf-8")
                        + f'    - id: rb-dsh-host-recovery\n      name: {json.dumps(DSH_PAIRING.as_uri())}\n')

    def install_pairing(configuration):
        replacement = runtime / "recovery-next.patch.yml"
        replacement.write_text(recovery_overlay + f'      config: {json.dumps(configuration)}\n', encoding="utf-8")
        replacement.replace(recovery_patch)

    inactive = fixture is not None
    install_pairing({**pairing, "session": str(uuid4())} if inactive else pairing)
    profile = runtime / "wake-profile.json"
    write_private(profile, {"server": peer.origin, "tenant_id": peer.tenant_id, "role": peer.name,
                            "session": identity, "dsh_home": str(home.relative_to(peer.workspace)),
                            "patch": str(recovery_patch.relative_to(peer.workspace)), "grant": grant_path})
    peer.mailbox("listener", "save-wake-profile", "--as", peer.name, "--harness", "dsh",
                 "--profile", str(profile.relative_to(peer.workspace)))
    bin_dir = runtime / "bin"
    bin_dir.mkdir(mode=0o700)
    launcher = bin_dir / "dsh"
    launch_log = shlex.quote(str(peer.home / "dsh-recovery.log"))
    launcher.write_text(f'#!/bin/sh\nexec {shlex.quote(dsh)} "$@" 2>>{launch_log}\n', encoding="utf-8")
    launcher.chmod(0o700)

    def launch_status():
        return peer.status().get("dsh_wake", {}).get("launcher", {})

    def settlement(message_id):
        nonlocal inactive
        if inactive:
            wait_for(lambda: launch_status().get("reason") == "pairing_unconfirmed",
                     "the inactive DSH plugin to report a bounded readiness failure", timeout=35)
            require(peer.ready() == registration and not settled_dsh_receipt(peer.state, message_id),
                    "The inactive DSH plugin disrupted its listener or settled a wake")
            no_request_during_recheck(requests)
            install_pairing(pairing)
            inactive = False
        wait_for(lambda: launch_status().get("state") == "pairing_ready",
                 "the exact DSH pairing to confirm its subscription", timeout=35)
        if fixture is not None:
            provider_request(requests, "wake")
        wait_for(lambda: settled_dsh_receipt(peer.state, message_id), "the exact DSH wake receipt", timeout=40)
        if fixture is not None:
            no_request_during_recheck(requests)

    recovery_env = {**env, "PATH": f"{bin_dir}{os.pathsep}{env['PATH']}"}
    with watch_worktree(peer, recovery_env):
        wait_for(lambda: peer.status().get("dsh_wake", {}).get("state") == "configured",
                 "the host to recover the exact DSH wake profile")
        registration = wait_for(peer.ready, "the DSH listener to become ready")
        yield settlement
        with acp(dsh, peer.home, env, terminal_patch, "dsh-returned") as native:
            native.session = identity

            def resumed():
                request = native.send("session/resume", {**scope, "sessionId": identity})
                return "result" in native.response(request)

            wait_for(resumed, "the original DSH conversation to return to its ordinary terminal")
            native.call("session/close", {"sessionId": identity})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--codex-wake", action="store_true", help="exercise repeated stock Codex wakes with a fixture model")
    mode.add_argument("--live-codex", action="store_true", help="exercise repeated wakes with GPT-6 Luna at medium effort")
    claude_mode = parser.add_mutually_exclusive_group()
    claude_mode.add_argument("--claude-wake", action="store_true", help="exercise repeated stock Claude wakes with a fixture model")
    claude_mode.add_argument("--live-claude", action="store_true", help="exercise live wakes with Sonnet 5.5 at medium effort")
    parser.add_argument("--live-pi", action="store_true", help="exercise live wakes with stock Pi and DeepSeek Flash")
    dsh_mode = parser.add_mutually_exclusive_group()
    dsh_mode.add_argument("--dsh-wake", action="store_true", help="exercise repeated stock DSH wakes with a fixture model")
    dsh_mode.add_argument("--live-dsh", action="store_true", help="exercise live wakes with stock DSH and DeepSeek Flash")
    parser.add_argument("--faults", action="store_true", help="interrupt and replay one peer's stream and lose an ACK reply")
    parser.add_argument("--restart", action="store_true", help="restart the server and PostgreSQL while mail is queued")
    args = parser.parse_args()
    os.umask(0o077)
    live_claude = claude_auth_profile() if args.live_claude else None
    require(all(os.access(binary, os.X_OK) for binary in (RB, RB.with_name("rb-server"))),
            "Prepare the checkout rb and rb-server before running this probe")
    work = Path(mkdtemp(prefix="mp-", dir=local_directory(ROOT, "target")))
    print(f"Isolated peer trial: {work.relative_to(ROOT)}", flush=True)
    codex_count = 3 + 3 * args.faults + args.restart
    claude_count = 3 + 2 * args.faults + 2 * args.restart
    with local_service(work) as service, ExitStack() as transport, ExitStack() as sessions, ExitStack() as listeners:
        onboarding = service.onboarding
        first_link, link = (transport.enter_context(relay(onboarding))
                            if args.faults or args.restart else (onboarding, None))
        first = Peer(work, "trial-codex", first_link)
        second = Peer(work, "trial-claude", onboarding, checkout_state=args.live_claude)
        peers = [first, second]
        wakes = {}
        recovered = set()
        pi = None
        if args.live_pi:
            pi = Peer(work, "trial-pi", onboarding)
            peers.append(pi)
            wakes[pi] = configure_live_pi(pi, second)
            sessions.enter_context(watch_worktree(pi, pi.env))
            recovered.add(pi)
        if args.dsh_wake or args.live_dsh:
            dsh = Peer(work, "trial-dsh", onboarding)
            fixture = sessions.enter_context(claude_provider()) if args.dsh_wake else None
            wakes[dsh] = sessions.enter_context(dsh_session(dsh, peers[-1], fixture=fixture))
            peers.append(dsh)
            recovered.add(dsh)
        if args.codex_wake or args.live_codex:
            wakes[first] = sessions.enter_context(codex_session(first, peers[-1], live=args.live_codex))
        registrations = []
        for peer in peers:
            listeners.callback(peer.stop)
            if peer not in recovered:
                peer.mailbox("listener", "start", "--as", peer.name)
            registrations.append(wait_for(peer.ready, f"the {peer.name} fixture listener to become ready"))
        if pi is not None:
            wait_for(lambda: pi.status().get("pi_wake", {}).get("retained_phase") == "closed_idle",
                     "the host to recover the exact Pi wake profile")
        with ExitStack() as native:
            if args.claude_wake or live_claude:
                wakes[second] = native.enter_context(claude_session(second, first, expected_wakes=claude_count,
                                                                   live_profile=live_claude))
            for _ in range(3 if wakes else 1):
                for sender, receiver in zip(peers, peers[1:] + [first]):
                    exchange_message(sender, receiver, before_read=wakes.get(receiver))
            if args.faults:
                exercise_link_faults(first, second, peers[-1], link, registrations, wakes.get(first), wakes.get(second))
            if args.restart:
                exercise_retained_restart(service, peers, link, registrations, wakes.get(first), wakes.get(second))
        require([peer.ready() for peer in peers] == registrations, "A managed listener changed during the round trips")
    print(f"{len(peers)} independently enrolled test peers exchanged and acknowledged exact mail on the real loopback server.")
    if args.faults:
        print("The same receiver recovered from two stream interruptions. A duplicate arrival and lost ACK reply preserved one message and receipt.")
    if args.restart:
        print("The original subscriptions recovered after the server and PostgreSQL restarted with queued mail and a prior acknowledgement intact.")
    if args.codex_wake or args.live_codex:
        print(f"The same stock Codex thread settled {codex_count} distinct automatic wakes.")
    if live_claude:
        print(f"The same Sonnet 5.5 conversation settled {claude_count} distinct automatic wakes and recalled its first turn.")
    elif args.claude_wake:
        print(f"The same stock Claude Code conversation settled {claude_count} distinct automatic wakes.")
    if args.live_pi:
        print("The same saved Pi session settled three DeepSeek Flash wakes and returned to ordinary closure.")
    if args.dsh_wake or args.live_dsh:
        provider = "DeepSeek Flash" if args.live_dsh else "fixture-model"
        print(f"The same saved DSH conversation settled three {provider} wakes and returned to its ordinary terminal.")


if __name__ == "__main__":
    main()
