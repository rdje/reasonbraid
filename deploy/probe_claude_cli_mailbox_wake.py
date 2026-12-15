#!/usr/bin/env python3
"""Exercise the real managed mailbox worker with a stock Claude Code process."""

import argparse
from contextlib import contextmanager, suppress
from hashlib import sha256
import json
import os
from pathlib import Path
from queue import Empty
import shlex
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory
from threading import Event
from time import monotonic, sleep
from urllib.parse import urlsplit
from uuid import uuid4

from probe_claude_mailbox_wake import (
    ROOT, local_directory, no_provider_request, prepare_claude_fixture,
    provider_fixture, provider_request, require, run_claude_fixture,
)
from probe_claude_managed_mailbox_wake import MOD
from probe_codex_mailbox_wake import mailbox_fixture, process, timestamp
from probe_wake_receipts import settled_wake_receipt


ROLE = "fixture-claude"


def write_private(path, value):
    pending = path.with_suffix(".next")
    with os.fdopen(os.open(pending, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w") as output:
        json.dump(value, output)
    pending.replace(path)


def wait_for(check, description, timeout=16):
    deadline = monotonic() + timeout
    while monotonic() < deadline:
        result = check()
        if result:
            return result
        sleep(0.1)
    raise RuntimeError(f"Timed out waiting for {description}")


def no_request_during_recheck(requests):
    try:
        actual = requests.get(timeout=2.5)
    except Empty:
        return
    raise RuntimeError(f"Unexpected synthetic provider request while held: {actual}")


def prepare(work, claude, rb, provider, mailbox, role, tenant):
    grant_path = work / "workspace" / "wake.json"
    launches = work / "recoveries"

    def configure(plugin, _workspace, _session, _env, settings):
        for module in ("register.js", "wake.js"):
            shutil.copyfile(MOD / "hooks" / module, plugin / "hooks" / module)
        manifest = json.loads((MOD / ".claude-plugin/plugin.json").read_text())
        manifest["userConfig"]["wakeGrant"]["default"] = str(grant_path.relative_to(ROOT))
        (plugin / ".claude-plugin/plugin.json").write_text(json.dumps(manifest))
        settings["sandbox"] = {
            "enabled": True,
            "network": {"strictAllowlist": True, "allowedDomains": [urlsplit(mailbox).netloc]},
        }

    native, workspace, env, _ = prepare_claude_fixture(claude, work, provider, configure)
    flag = native.index("--session-id")
    initial = shlex.join(native[:flag])
    options = shlex.join(native[flag + 2:])
    grant = shlex.quote(str(grant_path))
    debug_path = native[native.index("--debug-file") + 1]
    commands = work / "bin"
    commands.mkdir(mode=0o700)
    wrapper = commands / "claude"
    wrapper.write_text(f'''#!/bin/sh
if [ "$1" = --print ]; then
    printf '%s\\n' "$$" >> {shlex.quote(str(launches))}
    exec {shlex.quote(str(claude))} "$@" {options} \
        >> {shlex.quote(str(work / 'recovered.jsonl'))} 2>> {shlex.quote(str(work / 'recovery.log'))}
fi
attempt=0
while [ ! -r {grant} ]; do
    [ "$attempt" -lt 100 ] || exit 1
    attempt=$((attempt + 1))
    sleep 0.05
done
exec {initial} "$@" {options}
''')
    wrapper.chmod(0o700)
    # Keep the synthetic mailbox HTTP traffic on Claude Code's port-scoped proxy.
    # The native provider still connects directly to its own loopback fixture.
    client = commands / "rb"
    client_log = shlex.quote(str(workspace / "client.log"))
    client.write_text(f'#!/bin/sh\nunset NO_PROXY no_proxy\n'
                      f'exec {shlex.quote(str(rb))} "$@" 2>> {client_log}\n')
    client.chmod(0o700)
    state = workspace / "mailbox"
    state.mkdir(mode=0o700)
    write_private(state / "state.json", {"version": 1, "threads": {}, "principals": {
        ROLE: {"id": role, "kind": "role", "tenant": tenant},
    }})
    env.update(PATH=f'{commands}{os.pathsep}{env["PATH"]}',
               REASONBRAID_CLI_STATE=str(state), REASONBRAID_SERVER=mailbox)
    return workspace, env, grant_path, launches, debug_path


def read_pids(path):
    return [int(line) for line in path.read_text().splitlines()] if path.exists() else []


def stop_fixture_owner(pid, debug_path):
    def owns_process():
        command = subprocess.run(["ps", "-p", str(pid), "-o", "command="],
                                 capture_output=True, text=True, timeout=2).stdout
        return f"--debug-file {debug_path}" in command and "--resume" in command

    for action in (signal.SIGTERM, signal.SIGKILL):
        if not owns_process():
            return
        with suppress(ProcessLookupError):
            os.kill(pid, action)
        deadline = monotonic() + 4
        while monotonic() < deadline and owns_process():
            sleep(0.1)
    require(not owns_process(), "The exact recovered fixture process did not stop")


def probe(work, claude, rb, provider, mailbox, role, sender, requests, history, arrive, mode,
          *, tenant=None, stop_instance=None):
    workspace, env, grant_path, launches, debug_path = prepare(
        work, claude, rb, provider, mailbox, role, tenant or f"ten_{uuid4()}",
    )
    base = [str(rb), "mailbox"]
    profile = Path(env["CLAUDE_CONFIG_DIR"]).relative_to(ROOT)

    def args(*parts):
        return [*base, *parts, "--as", ROLE]

    def run(*parts, cwd=workspace):
        result = subprocess.run(args(*parts), cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                                text=True, capture_output=True, timeout=8)
        require(result.returncode == 0, f"rb {parts[:2]} failed: {result.stderr[-1600:]}")
        return result.stdout

    def status():
        return json.loads(run("listener", "status", "--stream", "--harness"))

    @contextmanager
    def listener(label):
        with process(args("listener", "run", "--activity", "quiet"), env, work / f"{label}.log",
                     cwd=workspace) as child:
            wait_for(lambda: status()["stream"] == "ready", "the ready mailbox subscription")
            try:
                yield
            finally:
                run("listener", "stop")
                require(child.wait(timeout=8) == 0, "The managed listener did not stop normally")

    def exact_owner(state):
        return status().get("claude_terminal") == {"session_id": identity, "state": state}

    def digest(parts):
        return sha256(json.dumps(parts, separators=(",", ":")).encode()).hexdigest()

    def receive(message_id):
        binding = digest([mailbox, role])
        scope = digest(["claude", identity])
        ledger = workspace / "mailbox" / "listeners" / binding / "wake-receipts" / scope / "state.json"

        def settled():
            try:
                state = json.loads(ledger.read_text())
            except FileNotFoundError:
                return False
            return settled_wake_receipt(ledger.parent, state, message_id)

        provider_request(requests, "wake")
        wait_for(settled, "the actual scoped wake receipt to settle")
        no_provider_request(requests)

    terminal = args("listener", "claude-terminal", "--config-dir", str(profile))

    def interrupt_approval(session):
        session.prompt("Request approval")
        provider_request(requests, "approval")
        session.wait_frame(lambda item: item.get("request", {}).get("subtype") == "can_use_tool")
        queued = arrive()
        no_request_during_recheck(requests)
        os.killpg(session.process.pid, signal.SIGKILL)
        session.process.wait(timeout=5)
        return queued

    def resume_approval_hold(message_id):
        with run_claude_fixture(terminal, workspace, env, identity, stderr_name="resumed-terminal.log") as resumed:
            resumed.control("initialize")
            no_request_during_recheck(requests)
            resumed.prompt("Ordinary recovery")
            provider_request(requests, "ordinary")
            receive(message_id)
        require(resumed.process.returncode == 0, "The resumed native owner did not exit normally")

    try:
        with listener("first-listener"):
            with run_claude_fixture(terminal, workspace, env, None) as original:
                owner = wait_for(lambda: status().get("claude_terminal"), "the first native owner")
                identity = owner["session_id"]
                original.identity = identity
                grant = {"role": ROLE, "session": identity, "senders": [sender], "kinds": ["question"],
                         "since": timestamp(-60), "expiresAt": timestamp(300), "paused": False}
                write_private(grant_path, grant)
                original.control("initialize")
                original.prompt("Initial ordinary prompt")
                provider_request(requests, "ordinary")
                result = original.wait_frame(lambda item: item.get("type") == "result")
                require(result.get("subtype") == "success", "The original conversation did not finish")
                receive(arrive())
                if mode == "approval":
                    held = interrupt_approval(original)
            if mode == "approval":
                require(exact_owner("departed"), "The prior native approval owner was still live")
                resume_approval_hold(held)
                return
            require(original.process.returncode == 0, "The first native owner did not exit normally")
            if mode == "open":
                return
            history.clear()
            run("wake", "claude-configure", "--grant", str(grant_path.relative_to(ROOT)))
            require(status()["claude_wake"]["admission"] == "idle", "An ordinary exit lost its idle admission")
            no_request_during_recheck(requests)
            require(exact_owner("exited") and not read_pids(launches), "A settled message reopened Claude Code")
            write_private(grant_path, dict(grant, paused=True))
            require(status()["claude_wake"]["state"] == "inactive", "The paused grant appeared active")
            first = arrive()
            no_request_during_recheck(requests)
            require(exact_owner("exited") and not read_pids(launches), "A paused grant started Claude Code")
            write_private(grant_path, grant)
            receive(first)
            require(history.is_set() and exact_owner("running"), "Wake lost the original conversation")
            require(len(read_pids(launches)) == 1, "Expected one recovered owner")
            rejected = subprocess.run(terminal, cwd=workspace, env=env, stdin=subprocess.DEVNULL,
                                      text=True, capture_output=True, timeout=8)
            require(rejected.returncode != 0 and exact_owner("running"), "A second owner displaced recovery")
            receive(arrive())

        require(exact_owner("running"), "Stopping the mailbox listener stopped its native owner")
        with listener("restarted-listener"):
            receive(arrive())
            require(len(read_pids(launches)) == 1, "Listener restart created a duplicate native owner")
            if stop_instance is not None:
                stop_instance(read_pids(launches)[0])
                terminal_status = status().get("claude_terminal", {})
                require(terminal_status.get("session_id") == identity and terminal_status["state"] != "running",
                        "The selected instance kept the recovered Claude owner alive")
                return
            stop_fixture_owner(read_pids(launches)[0], debug_path)
            wait_for(lambda: exact_owner("exited") or exact_owner("failed"), "the recovered owner to exit")
            with run_claude_fixture(terminal, workspace, env, identity, stderr_name="approval-terminal.log") as resumed:
                resumed.control("initialize")
                held = interrupt_approval(resumed)
            no_request_during_recheck(requests)
            require(exact_owner("departed") and len(read_pids(launches)) == 1,
                    "A headless launcher displaced the terminal needed to clear a saved approval hold")
            require(status()["claude_wake"]["admission"] == "working", "The prior approval left no durable hold")
            resume_approval_hold(held)
    finally:
        if grant_path.exists():
            write_private(grant_path, dict(json.loads(grant_path.read_text()), paused=True))
        for pid in read_pids(launches):
            stop_fixture_owner(pid, debug_path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=Path("target/debug/rb"))
    controls = parser.add_mutually_exclusive_group()
    controls.add_argument("--open-control", dest="mode", action="store_const", const="open",
                          help="verify the already-open owner only")
    controls.add_argument("--approval-control", dest="mode", action="store_const", const="approval",
                          help="verify the approval hold through an explicit terminal reopen")
    parser.set_defaults(mode="managed")
    args = parser.parse_args()
    rb = (ROOT / args.rb).resolve(strict=True)
    require(rb.is_relative_to(ROOT) and os.access(rb, os.X_OK), "Use a checkout rb executable")
    claude = shutil.which("claude")
    require(claude, "Install Claude Code before running the native control")
    parent = local_directory(ROOT, "target/claude-cli-mailbox-wake-probe")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history) as (port, requests, _, _),
          mailbox_fixture(role, sender) as (mailbox, arrive, _)):
        work = Path(scratch)
        try:
            probe(work, claude, rb, port, mailbox, role, sender, requests, history, arrive, args.mode)
        except Exception:
            log = work / "workspace" / "client.log"
            if log.exists():
                print(log.read_text(errors="replace")[-1600:], flush=True)
            raise
    if args.mode == "open":
        print("CLAUDE-CLI-WAKE: the open native owner woke and settled the exact real CLI receipt")
    elif args.mode == "approval":
        print("CLAUDE-CLI-WAKE: the exact native owner kept mail held across interrupted approval and reopen")
    else:
        print("CLAUDE-CLI-WAKE: paused grant held, exact conversation recovered, "
              "listener restart and approval hold preserved ownership")


if __name__ == "__main__":
    main()
