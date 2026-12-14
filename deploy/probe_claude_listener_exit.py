#!/usr/bin/env python3
"""Verify stock Claude Code enrolled wake, exit and resume with the linked CLI."""

import argparse
from contextlib import ExitStack, suppress
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
from threading import Event
from uuid import uuid4

from probe_claude_cli_mailbox_wake import MOD, no_request_during_recheck, write_private
from probe_claude_mailbox_wake import ROOT, provider_fixture, provider_request, require
from probe_codex_mailbox_wake import mailbox_fixture, timestamp
from probe_coordinator_grant_wake import CoordinatorExchange
from probe_mailbox_host_supervisor import local_supervisor
from probe_native_capacity_gate import pause_at_idle
from probe_pi_listener_exit import terminal, wait_for
from stall_snapshot import process_tree

ROLE = "fixture-claude"


def fixture_processes():
    result = subprocess.run(["ps", "-axww", "-o", "pid=,ppid=,lstart=,command="],
                            capture_output=True, text=True, timeout=5, check=True)
    processes = {}
    for line in result.stdout.splitlines():
        parts = line.split(None, 7)
        if len(parts) == 8 and parts[0].isdigit() and parts[1].isdigit():
            pid, parent, *identity, command = parts
            processes[int(pid)] = {"pid": pid, "ppid": parent, "start": tuple(identity), "command": command}
    require(os.getpid() in processes, "The fixture could not read its own process identity.")
    return processes


def detached_fixture_processes(work, rb):
    processes = fixture_processes()
    root_command = f"{rb} mailbox listener claude-recover --managed-grant "
    # These are generated for this fixture alone and never used by shared roles.
    plugin = f" --plugin-dir {work / 'plugin'} "
    debug_log = f" --debug-file {work / 'native-debug.log'}"
    detached = {}
    for native in processes.values():
        command = native["command"]
        if (" --print --input-format stream-json " not in command
                or plugin not in command or not command.endswith(debug_log)):
            continue
        parent = processes.get(int(native["ppid"]))
        if (parent is None or not parent["command"].startswith(root_command)
                or not parent["command"].endswith(f" --as {ROLE}")):
            continue
        for process in process_tree(list(processes.values()), int(parent["pid"])):
            detached[int(process["pid"])] = process
    return detached


def stop_fixture_recovery(work, rb, detached):
    detached.update(detached_fixture_processes(work, rb))
    if not detached:
        return

    def matching():
        current = fixture_processes()
        return {pid for pid, row in detached.items() if pid in current
                and (row["start"], row["command"]) == (current[pid]["start"], current[pid]["command"])}

    def send(pid, sig):
        if pid in matching():
            with suppress(ProcessLookupError):
                os.kill(pid, sig)

    # Stop descendants first so the wrapper can reap its native child.
    for pid, process in reversed(detached.items()):
        if process["depth"] != "0":
            send(pid, signal.SIGTERM)
    try:
        wait_for(lambda: not matching(), "the detached Claude fixture to exit", timeout=3)
    except RuntimeError:
        for pid in reversed(detached):
            send(pid, signal.SIGKILL)
        wait_for(lambda: not matching(), "the exact detached Claude fixture to stop", timeout=5)
    print("The detached Claude fixture process family was retired.", flush=True)


def prepare(work, claude, rb, session, sender, tenant, provider, mailbox, *, wake_enabled, wake_kind):
    profile, temporary, bin_dir, plugin = (work / name for name in ("profile", "tmp", "bin", "plugin"))
    for path in (profile, temporary, bin_dir):
        path.mkdir(mode=0o700)
    shutil.copytree(MOD, plugin, ignore=shutil.ignore_patterns("tests", "types"))
    grant = work / "wake.json"
    write_private(grant, {
        "role": ROLE, "session": session, "senders": [sender], "kinds": [wake_kind],
        "since": timestamp(-60), "expiresAt": timestamp(300), "paused": not wake_enabled,
    })
    manifest = plugin / ".claude-plugin/plugin.json"
    plugin_config = json.loads(manifest.read_text())
    plugin_config["userConfig"]["wakeGrant"]["default"] = str(grant.relative_to(ROOT))
    write_private(manifest, plugin_config)
    onboarding = work / "onboarding.json"
    write_private(onboarding, {
        "server": mailbox, "tenant_id": tenant, "role": ROLE,
        "config_dir": str(profile.relative_to(ROOT)), "grant": str(grant.relative_to(ROOT)),
    })
    write_private(profile / ".claude.json", {
        "hasCompletedOnboarding": True, "theme": "dark",
        "projects": {str(ROOT): {"hasTrustDialogAccepted": True}},
    })
    settings = {"sandbox": {"enabled": True, "network": {
        "strictAllowlist": True, "allowedDomains": [mailbox.split("://")[1]],
    }}, "hooks": {"SessionEnd": [{"matcher": "clear", "hooks": [{
        "type": "command", "command": f"touch {shlex.quote(str(work / 'clear-observed'))}",
    }]}]}}
    arguments = ["--plugin-dir", str(plugin), "--setting-sources", "", "--strict-mcp-config",
                 "--mcp-config", '{"mcpServers":{}}', "--settings", json.dumps(settings),
                 "--model", "claude-sonnet-5", "--debug-file", str(work / "native-debug.log")]
    wrapper = bin_dir / "claude"
    wrapper.write_text(f'#!/bin/sh\nexec {shlex.quote(claude)} "$@" {shlex.join(arguments)}\n')
    wrapper.chmod(0o700)
    # The sandboxed mailbox client uses Claude's allowlisted proxy.
    client = bin_dir / "rb"
    client_log = shlex.quote(str(work / "client.log"))
    client.write_text(f'#!/bin/sh\nunset NO_PROXY no_proxy\n'
                      f'exec {shlex.quote(str(rb))} "$@" 2>> {client_log}\n')
    client.chmod(0o700)

    env = {
        "PATH": f"{bin_dir}{os.pathsep}{(ROOT / 'target/debug')}{os.pathsep}{os.environ['PATH']}",
        "TERM": "xterm-256color", "LANG": "en_US.UTF-8", "USER": os.environ.get("USER", ""),
        "TMPDIR": str(temporary), "TMP": str(temporary), "TEMP": str(temporary),
        "ANTHROPIC_API_KEY": "reasonbraid-loopback-fixture", "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{provider}",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "NO_PROXY": "localhost,127.0.0.1",
        # Session-title requests repeat the prompt and share the synthetic model endpoint.
        "CLAUDE_CODE_DISABLE_TERMINAL_TITLE": "1",
        "XDG_CACHE_HOME": str(work / "cache"),
        "REASONBRAID_CLI_STATE": str((work / "cli").relative_to(ROOT)),
        "REASONBRAID_CLAUDE_ONBOARDING_PROFILE": str(onboarding.relative_to(ROOT)),
    }
    return profile, env


def accept_fixture_key(pty, transcript, profile):
    wait_for(lambda: b"ANTHROPIC_API_KEY" in transcript.read_bytes(), "the disposable fixture key prompt", pty)
    pty.send("\x1b[A")
    wait_for(lambda: b"customApiKeyResponses" in (profile / ".claude.json").read_bytes(),
             "the fixture key selection", pty)


def probe(work, rb, claude, session, role_id, sender, tenant, provider, mailbox, arrive, requests,
          *, enrolled_history=None, retained=False, terminal_refusal=False, detached_teardown=None, exchange=None):
    profile, env = prepare(work, claude, rb, session, sender, tenant, provider, mailbox,
                           wake_enabled=enrolled_history is not None,
                           wake_kind="question" if exchange is None else "other")
    base = [str(rb), "mailbox"]

    def cli(*args):
        result = subprocess.run([*base, *args], cwd=ROOT, env=env, text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness"))

    def ready(previous=None):
        report = status()
        if report["stream"] == "ready":
            registration = report["owner"]["worker"]["registration"]
            return registration if registration != previous else None
        return None

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "claude", "session": session},
        }

    def leave(pty, command):
        pty.send(command)
        wait_for(lambda: pty.process.poll() is not None, f"Claude Code {command}", pty)
        require(pty.process.returncode == 0, f"Claude Code {command} failed")

    def wait_for_terminal(pty, transcript):
        wait_for(lambda: b"API Usage Billing" in transcript.read_bytes(), "the native prompt", pty)
        wait_for(lambda: status()["claude_wake"]["admission"] is not None, "the native owner binding", pty)

    def receipt(*args):
        return json.loads(cli("wake", "--as", ROLE, "receipt", "--harness", "claude", "--session", session, *args))

    def wake_settled():
        return status()["claude_wake"]["admission"] == "idle" and receipt("status")["status"] == "idle"

    command = [*base, "listener", "claude-terminal", "--as", ROLE, "--config-dir", str(profile.relative_to(ROOT))]
    state = work / "cli"
    snapshot = state / "state.json"
    catalog = work / "host-mailboxes.json"

    def stop_listener():
        if snapshot.is_file():
            cli("listener", "stop")
            wait_for(lambda: status()["owned"] is False, "the fixture listener stopping")

    def verify_catalog(compliance, supervision, lifecycle):
        command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--check-health",
                   "--catalog", catalog.relative_to(ROOT).as_posix()]
        result = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True, timeout=15)
        healthy = compliance == "healthy"
        require(result.returncode == (0 if healthy else 1), result.stderr or result.stdout)
        row, = json.loads(result.stdout)["enrollments"]
        require(row["ok"] == healthy and row["role"] == ROLE and session not in result.stdout
                and row["native_pairing"]["state"] == "matching" and row["supervision"]["state"] == supervision
                and row["lifecycle"]["state"] == lifecycle and row["compliance"]["state"] == compliance,
                f"Unexpected lifecycle or compliance in the Claude Code catalog: {row}")

    supervisor = ExitStack()
    try:
        if retained:
            state.mkdir(mode=0o700)
            write_private(snapshot, {"version": 3, "principals": {
                ROLE: {"kind": "role", "id": role_id, "tenant": tenant, "server": mailbox},
            }, "threads": {}})
            saved_enrollment = snapshot.read_bytes()
            require(not status()["owned"], "The prior Claude Code enrollment already had a watcher")
            cli("listener", "save-wake-profile", "--as", ROLE, "--harness", "claude", "--profile",
                str((work / "onboarding.json").relative_to(ROOT)))
            del env["REASONBRAID_CLAUDE_ONBOARDING_PROFILE"]
            host_command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                            "--worktree", "--saved-state-dir", str(state.relative_to(ROOT))]
            supervisor.enter_context(local_supervisor(host_command, ROOT, env, work / "host-recovery.log"))
        else:
            connected = cli("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE)
            if enrolled_history is not None:
                require("Saved the host Claude Code wake grant" in connected, "Enrollment did not install the host grant")
        first = wait_for(ready, "the initial managed listener")
        if enrolled_history is not None:
            wait_for(lambda: (status().get("claude_wake") or {}).get("state") == "awaiting_owner",
                     "the host wake grant to await its native owner")
        transcript = work / "first.tty"
        with terminal(command, env, transcript) as pty:
            accept_fixture_key(pty, transcript, profile)
            wait_for_terminal(pty, transcript)
            pty.send("Initial ordinary prompt")
            wait_for(lambda: not requests.empty(), "the fixture model request", pty)
            provider_request(requests, "ordinary")
            wait_for(lambda: status()["claude_wake"]["admission"] == "idle", "ordinary admission settling", pty)
            require(status()["claude_terminal"]["session_id"] == session, "the launcher changed the enrolled session")
            if detached_teardown:
                pty.kill_group()
                pty.process.wait(timeout=5)
                wait_for(lambda: status()["claude_terminal"]["state"] == "departed", "the original fixture owner to depart")
                arrive()
                wait_for(lambda: len(detached_fixture_processes(work, rb)) >= 3, "the detached Claude fixture family")
                require(ready() == first, "Recovery replaced the fixture's managed listener")
                print("The isolated Claude trial started an exact detached recovery family.", flush=True)
                if detached_teardown == "failure":
                    raise RuntimeError("Injected fixture failure after detached Claude recovery.")
                return
            if terminal_refusal:
                require("last_refusal" not in status()["claude_terminal"], "an ordinary response appeared as a refusal")
                pty.send("Read the fixture greeting")
                wait_for(lambda: not requests.empty(), "the fixture refusal request", pty)
                provider_request(requests, "refusal")
                refusal = wait_for(lambda: status()["claude_terminal"].get("last_refusal"),
                                   "the current terminal's native refusal", pty)
                require(refusal.keys() == {"turn_id", "observed_at"} and refusal["turn_id"],
                        "listener status did not show an exact redacted refusal")
                report = status()
                require(report["claude_terminal"]["state"] == "running"
                        and report["claude_wake"]["admission"] == "held",
                        "the refused turn did not leave the owned terminal alive and wake held")
                leave(pty, "/exit")
                wait_for(lambda: released(first), "the exact listener's exit registration")
                require(status()["claude_terminal"]["last_refusal"] == refusal,
                        "the terminal's refusal changed after exit")
                print("CLAUDE-TERMINAL-REFUSAL: the paired listener retained the exact refused turn after exit.")
                return
            if retained:
                pause_at_idle("claude", session, first)
            if enrolled_history is not None:
                count = 2 if retained else 1
                messages = set()
                for _ in range(count):
                    enrolled_history.clear()
                    if exchange is None:
                        message = arrive()
                    else:
                        grant, _ = exchange.issue(work, rb, mailbox, env, cli, ROLE)
                        wake = grant["wake"]
                        require(wake["state"] == "observed" and wake["stream"] == "ready" and wake["owned"],
                                "The coordinator did not observe the paired Claude Code listener")
                        message = grant["delivery"]["notice_message"]
                    messages.add(message)
                    wait_for(lambda: not requests.empty(), "the enrolled Claude Code wake request", pty)
                    provider_request(requests, "wake")
                    wait_for(wake_settled, "the enrolled wake receipt to settle", pty)
                    require(receipt("reserve", message)["status"] == "settled",
                            "The exact Claude Code arrival did not settle")
                    require(enrolled_history.is_set() and status()["claude_terminal"]["session_id"] == session,
                            "The wake did not continue the enrolled conversation")
                    require(ready() == first, "A new listener replaced the enrolled watcher")
                    no_request_during_recheck(requests)
                inbox = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
                require(len(messages) == count and messages <= {item["message_id"] for item in inbox},
                        "The enrolled wakes lost or duplicated a queued arrival")
                if exchange is not None:
                    require([(item["message_id"], item["kind"]) for item in inbox] == [(message, "other")],
                            "The coordinator notice did not remain the single exact queued arrival")
            leave(pty, "/exit")
        wait_for(lambda: released(first), "the exact listener's exit registration")
        if retained:
            no_request_during_recheck(requests)
            require(released(first) and snapshot.read_bytes() == saved_enrollment,
                    "Host recovery restarted the listener after intentional exit or changed its enrollment")
            print("The same host-recovered Claude Code watcher settled two idle wakes and respected intentional exit.")
            return
        if enrolled_history is not None:
            if exchange is None:
                print("Stock Claude Code first enrollment woke the exact idle conversation once and retained the queued mail.")
            else:
                print("The retried coordinator grant woke the exact idle Claude Code conversation once and stayed queued.")
            return

        write_private(catalog, {"enrollments": [{
            "working_directory": ".", "state_directory": state.relative_to(ROOT).as_posix(),
            "role": ROLE, "native_session": f"claude:{session}",
        }]})
        verify_catalog("intentional_exit", "absent", "expected_session_exit")
        message = arrive()
        transcript = work / "reopened.tty"
        with terminal(command, env, transcript) as pty:
            second = wait_for(lambda: ready(first), "the replacement listener", pty)
            wait_for_terminal(pty, transcript)
            require(status()["claude_terminal"]["session_id"] == session, "resume changed the enrolled session")
            verify_catalog("healthy", "supervised", "clear")
            messages = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
            require(any(item["message_id"] == message for item in messages), "queued mail is missing on resume")
            leave(pty, "/quit")
        wait_for(lambda: released(second), "the replacement listener's exit registration")
        verify_catalog("intentional_exit", "absent", "expected_session_exit")
        print("Claude Code /exit and /quit released their exact listeners. Resume restored the same mailbox and queued mail.")

        transcript = work / "clear.tty"
        with terminal(command, env, transcript) as pty:
            third = wait_for(lambda: ready(second), "the next replacement listener", pty)
            wait_for_terminal(pty, transcript)
            pty.send("/clear")
            wait_for((work / "clear-observed").is_file, "the native clear callback", pty)
            require(ready() == third, "Claude Code /clear changed the listener")
            pty.kill_group()
            pty.process.wait(timeout=5)
            require(ready() == third, "abrupt terminal loss changed the listener")
        verify_catalog("healthy", "supervised", "clear")
        print("Claude Code /clear and abrupt process loss preserved the active listener generation.")
    finally:
        detached = {}
        with ExitStack() as cleanup:
            cleanup.callback(stop_fixture_recovery, work, rb, detached)
            cleanup.callback(stop_listener)
            cleanup.callback(supervisor.close)
            detached.update(detached_fixture_processes(work, rb))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--enrolled-wake", action="store_true", help="verify the first enrolled idle wake")
    mode.add_argument("--retained-wake", action="store_true", help="verify recurring stock wakes after host recovery")
    mode.add_argument("--coordinator-wake", action="store_true", help="verify native wake from a real coordinator grant")
    mode.add_argument("--terminal-refusal", action="store_true", help="verify host projection of a terminal refusal")
    mode.add_argument("--detached-teardown", choices=("success", "failure"),
                      help="exercise cleanup of a detached stock recovery on either probe outcome")
    args = parser.parse_args()
    claude = shutil.which("claude")
    rb = ROOT / "target/debug/rb"
    require(claude and os.access(rb, os.X_OK), "Install Claude Code and build the checkout rb")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    os.umask(0o077)
    work = Path(tempfile.mkdtemp(prefix="claude-listener-exit.", dir=ROOT / "target"))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    exchange = CoordinatorExchange(role, sender, tenant) if args.coordinator_wake else None
    enrolled_history = (
        Event() if args.enrolled_wake or args.retained_wake or args.detached_teardown or args.coordinator_wake else None
    )
    with (provider_fixture(resumed_history=enrolled_history) as (provider, requests, _, _),
          mailbox_fixture(role, sender, enrollment=(ROLE, tenant),
                          on_request=exchange.handle if exchange is not None else None) as (mailbox, arrive, _)):
        probe(work, rb, claude, str(uuid4()), role, sender, tenant, provider, mailbox, arrive, requests,
              enrolled_history=enrolled_history, retained=args.retained_wake,
              terminal_refusal=args.terminal_refusal, detached_teardown=args.detached_teardown, exchange=exchange)


if __name__ == "__main__":
    main()
