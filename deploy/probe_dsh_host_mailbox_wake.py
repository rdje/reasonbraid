#!/usr/bin/env python3
"""Exercise arrival-triggered reopen of an exact stock DSH conversation."""

import argparse
from contextlib import ExitStack, contextmanager, nullcontext
from http.cookiejar import CookieJar
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event
from urllib.error import HTTPError
from urllib.parse import urlencode, urljoin, urlsplit
from urllib.request import HTTPRedirectHandler, HTTPCookieProcessor, Request, build_opener, urlopen
from uuid import uuid4

from probe_claude_cli_mailbox_wake import no_request_during_recheck, wait_for, write_private
from probe_claude_mailbox_wake import ROOT, local_directory, provider_fixture, provider_request, require
from probe_codex_mailbox_wake import mailbox_fixture, process, send, timestamp
from probe_coordinator_grant_wake import CoordinatorExchange
from probe_dsh_desktop_lifecycle import desktop_bundle
from probe_dsh_desktop_owner_mailbox import probe_desktop_owner
from probe_dsh_mailbox_arrival import dsh_receipt_state, prepare_client, settled_dsh_receipt
from probe_dsh_mailbox_pairing import PAIRING, ROLE
from probe_dsh_mailbox_wake import (
    APPROVAL_CALL, AcpControl, acp, approval_policy, dsh_environment, request_approval,
)
from probe_mailbox_host_supervisor import local_supervisor
from probe_native_capacity_gate import pause_at_idle
from probe_owned_descendant import descendant_is_live, launch_descendant


def probe(binary, rb, work, env, mailbox, role, sender, tenant, requests, history, arrive, enrolled,
          owner_lifecycle, frontend_binding, web_lifecycle, desktop_app, *, retained=False,
          interruption=None, web_interruption=False, desktop_interruption=False, exchange=None,
          stop_phase=None, stop_instance=None):
    launcher = prepare_client(work, rb, env, mailbox, role)
    descendant = work / "dsh-descendant.lock"
    launched_pid = work / "dsh-recovery.pid"
    if stop_phase is not None:
        launch = "exec sleep 20" if stop_phase == "startup" else f'exec {shlex.quote(binary)} "$@"'
        native_launcher = launcher.with_name("dsh")
        native_launcher.write_text(
            f'#!/bin/sh\nprintf "%s\\n" "$$" > {shlex.quote(str(launched_pid))}\n'
            + launch_descendant(descendant) + launch + "\n", encoding="utf-8",
        )
        native_launcher.chmod(0o700)
    workspace = work / "workspace"
    scope = {"cwd": str(workspace), "mcpServers": []}
    terminal_patch = approval_policy(work)
    other = None
    with acp(binary, work, env, terminal_patch, "initial") as native:
        identity = native.call("session/new", scope)["sessionId"]
        native.session = identity
        ordinary = native.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        native.completed(ordinary)
        native.call("session/close", {"sessionId": identity})
        if desktop_app or web_lifecycle:
            other = native.call("session/new", scope)["sessionId"]
            native.call("session/close", {"sessionId": other})

    grant_path = work / "wake.json"
    grant = {"role": ROLE, "session": identity, "senders": [sender],
             "kinds": ["question" if exchange is None else "other"],
             "since": timestamp(-60), "expiresAt": timestamp(300), "paused": False}
    write_private(grant_path, dict(grant, paused=True))
    config = {"role": ROLE, "session": identity, "workspace": str(workspace.relative_to(ROOT)),
              "grant": str(grant_path.relative_to(ROOT)), "managedRecovery": True}
    binding = {"role": ROLE, "roleId": role, "session": identity, "cwd": str(workspace),
               "grant": config["grant"], "server": mailbox, "rb": str(launcher)}
    supervisor_env = dict(env, REASONBRAID_DSH_SUPERVISOR_BINDING=json.dumps(binding))
    supervisor_patch = work / "supervisor.patch.yml"
    supervisor_patch.write_text(terminal_patch.read_text()
                                + f"    - id: rb-dsh-host-recovery\n      name: {json.dumps(PAIRING.as_uri())}\n"
                                  f"      config: {json.dumps(config)}\n")
    supervisor_patch.chmod(0o600)

    def cli(*parts, mailbox_command="listener", payload=None):
        command = [str(launcher), "mailbox", mailbox_command, *parts, "--as", ROLE]
        return subprocess.run(command, cwd=workspace, env=env, text=True, capture_output=True,
                              input=payload, timeout=8, check=True).stdout

    def status():
        return json.loads(cli("status", "--stream", "--harness", "--owner"))

    def peer_cli(command, *parts):
        return cli(*parts, mailbox_command=command)

    def connect():
        profile = work / "onboarding.json"
        result = subprocess.run([str(launcher), "mailbox", "connect", f"{mailbox}/onboarding?tenant_id={tenant}",
                                 "--enroll", ROLE], cwd=workspace,
                                env=dict(env, REASONBRAID_DSH_ONBOARDING_PROFILE=str(profile.relative_to(ROOT))),
                                capture_output=True, text=True, timeout=12)
        require(result.returncode == 0, f"DSH enrollment failed: {result.stderr[-1200:]}")

    def stop():
        cli("stop")
        wait_for(lambda: not status()["owned"], "the enrolled mailbox listener to stop")

    @contextmanager
    def listener():
        if enrolled or retained:
            state_dir = work / "mailbox"
            state = state_dir / "state.json"
            profile = work / "onboarding.json"
            write_private(profile, {
                "server": mailbox, "tenant_id": tenant, "role": ROLE, "session": identity,
                "dsh_home": str((work / "profile").relative_to(ROOT)),
                "patch": str(supervisor_patch.relative_to(ROOT)), "grant": config["grant"],
            })
            try:
                with ExitStack() as host:
                    if retained:
                        write_private(state, {"version": 3, "principals": {
                            ROLE: {"kind": "role", "id": role, "tenant": tenant, "server": mailbox},
                        }, "threads": {}})
                        saved_enrollment = state.read_bytes()
                        require(not status()["owned"], "The saved DSH enrollment already had a watcher")
                        cli("save-wake-profile", "--harness", "dsh", "--profile", str(profile.relative_to(ROOT)))
                        catalog = work / "mailbox-catalog.json"
                        write_private(catalog, {"enrollments": [{
                            "working_directory": str(workspace.relative_to(ROOT)),
                            "state_directory": str(state_dir.relative_to(ROOT)),
                        }]})
                        command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                                   "--worktree", "--catalog", str(catalog.relative_to(ROOT))]
                        host.enter_context(local_supervisor(command, ROOT, env, work / "host-recovery.log"))
                        wait_for(lambda: status().get("dsh_wake"), "the recovered saved DSH wake profile")
                    elif stop_instance is not None:
                        state.unlink()
                        cli(f"{mailbox}/onboarding?tenant_id={tenant}", "--save-only",
                            mailbox_command="connect", payload=f"{role}\n")
                        cli("save-wake-profile", "--harness", "dsh", "--profile", str(profile.relative_to(ROOT)))
                        cli("start")
                    else:
                        state.unlink()
                        connect()
                    wait_for(lambda: status()["stream"] == "ready", "the enrolled mailbox listener")
                    yield
                    if retained:
                        require(state.read_bytes() == saved_enrollment, "Host recovery rewrote the saved DSH enrollment")
            except Exception:
                if retained and (work / "host-recovery.log").is_file():
                    print((work / "host-recovery.log").read_text(encoding="utf-8")[-2000:], flush=True)
                raise
            finally:
                if state.exists():
                    stop()
        else:
            mode = "supervise" if web_lifecycle else "run"
            command = [str(launcher), "mailbox", "listener", mode, "--activity", "quiet", "--as", ROLE]
            with process(command, env, work / "listener.log", cwd=workspace) as child:
                wait_for(lambda: status()["stream"] == "ready", "the mailbox listener")
                try:
                    yield child
                finally:
                    cli("stop")
                    require(child.wait(timeout=8) == 0, "The managed mailbox listener did not stop")
                    if web_lifecycle:
                        def drained():
                            report = json.loads(cli("status", "--owner", "--stream"))
                            return not report["owned"] and report.get("supervisor_gap") is None
                        wait_for(drained, "the Web listener and its supervisor to stop")

    def settled(message_id):
        return settled_dsh_receipt(work / "mailbox", message_id)

    def receive(message_id):
        provider_request(requests, "wake")
        wait_for(lambda: settled(message_id), "the exact host wake receipt to settle")

    def acquire_terminal(native):
        native.session = identity

        def resume():
            response = native.response(native.send("session/resume", {**scope, "sessionId": identity}))
            return "result" in response

        wait_for(resume, "the host to yield native ownership to the ordinary terminal")

    with listener() as listener_child:
        if stop_phase is not None:
            with acp(binary, work, env, terminal_patch, "independent") as native:
                native.session = native.call("session/new", scope)["sessionId"]
                require(native.session != identity, "The unrelated DSH session reused the recovery identity")
                write_private(grant_path, grant)
                message_id = arrive()
                if stop_phase == "wake":
                    provider_request(requests, "wake")
                    require(history.is_set(), "The managed DSH wake lost its original conversation")
                else:
                    wait_for(lambda: status()["dsh_wake"].get("launcher", {}).get("state") == "process_started",
                             "ACP startup to reach the worker-owned process")
                wait_for(lambda: descendant_is_live(descendant), "the DSH recovery's live descendant")
                pid = int(launched_pid.read_text())
                expected_parent = str(status()["owner"]["worker"]["pid"])
                process = ["ps", "-p", str(pid), "-o", "ppid=", "-o", "lstart="]
                original = subprocess.check_output(process, text=True, timeout=3).strip()
                require(original.split()[0] == expected_parent, "The observed DSH process belonged to another owner")
                _, receipt = dsh_receipt_state(work / "mailbox")
                if stop_phase == "wake":
                    require(receipt["pending"]["message_id"] == message_id,
                            "The outstanding DSH wake did not reserve the exact arrival")
                if stop_instance is not None:
                    stop_instance()
                    report = status()
                    require(not report["owned"] and report.get("supervisor_gap") is None,
                            "Instance shutdown left a DSH mailbox owner active")
                else:
                    stop()
                require(subprocess.run(process, text=True, capture_output=True, timeout=3).stdout.strip() != original,
                        "The selected DSH child survived worker shutdown")
                retired_with_worker = not descendant_is_live(descendant)
                if not retired_with_worker:
                    wait_for(lambda: not descendant_is_live(descendant),
                             "the time-limited test descendant to retire", timeout=22)
                require(retired_with_worker, "The worker reported shutdown with its DSH descendant still alive")
                _, after_stop = dsh_receipt_state(work / "mailbox")
                require(after_stop == receipt and not settled(message_id), "Shutdown changed the pending DSH delivery")
                pending = native.prompt("Ordinary recovery")
                provider_request(requests, "ordinary")
                native.completed(pending)
                native.call("session/close", {"sessionId": native.session})
                if stop_instance is None:
                    inbox = json.loads(cli("--json", mailbox_command="inbox"))["messages"]
                    require([item["message_id"] for item in inbox] == [message_id], "Worker stop lost the queued message")
            return
        if desktop_app:
            probe_desktop_owner(desktop_app, work, env, dict(config, managedRecovery=False), terminal_patch,
                                other, cli, arrive, requests, terminal_interruption=desktop_interruption)
            return
        if web_lifecycle:
            probe_web_owner(binary, work, env, dict(config, managedRecovery=False), other,
                            cli, arrive, requests, listener_child, terminal_interruption=web_interruption)
            return
        if owner_lifecycle:
            probe_owner(launcher, work, env, scope, identity, status, arrive, requests, stop, interruption)
            return
        if frontend_binding:
            interactive = dict(supervisor_env, REASONBRAID_DSH_SUPERVISOR_BINDING=json.dumps({
                **binding, "interactive": True,
            }))
            with acp(binary, work, interactive, supervisor_patch, "frontend-binding") as native:
                write_private(grant_path, grant)
                queued = arrive()
                no_request_during_recheck(requests)
                require(not settled(queued), "An unpaired DSH frontend reopened the saved agent")
                acquire_terminal(native)
                receive(queued)
                require(status()["owned"], "The interactive binding displaced its mailbox listener")
            return
        native_supervisor = nullcontext() if enrolled or retained else acp(binary, work, supervisor_env,
                                                                            supervisor_patch, "supervisor")
        with native_supervisor:
            if retained:
                registration = status()["owner"]["worker"]["registration"]
            arrivals = []
            if exchange is None:
                first = arrive()
                arrivals.append(first)
                no_request_during_recheck(requests)
                write_private(grant_path, dict(grant, expiresAt=timestamp(-1)))
                no_request_during_recheck(requests)
                write_private(grant_path, grant)
                receive(first)
                require(history.is_set(), "The host wake did not attach to the original conversation")
                if retained:
                    history.clear()
            with acp(binary, work, env, terminal_patch, "interactive") as native:
                acquire_terminal(native)
                if retained:
                    pause_at_idle("dsh", identity, registration)
                if exchange is None:
                    message = arrive()
                else:
                    write_private(grant_path, grant)
                    observed, _ = exchange.issue(work, rb, mailbox, env, peer_cli, ROLE)
                    wake = observed["wake"]
                    require(wake["state"] == "observed" and wake["stream"] == "ready" and wake["owned"],
                            "The coordinator did not observe the recovered DSH listener")
                    message = observed["delivery"]["notice_message"]
                    inbox = json.loads(cli("--json", mailbox_command="inbox"))["messages"]
                    require([(item["message_id"], item["kind"]) for item in inbox] == [(message, "other")],
                            "The grant did not stay queued while the DSH terminal held ownership")
                arrivals.append(message)
                no_request_during_recheck(requests)
                require(not settled(message), "The supervisor displaced the native terminal owner")
                native.call("session/close", {"sessionId": identity})
            receive(message)

            if retained:
                require(history.is_set(), "The recovered wake lost the original conversation")
                with acp(binary, work, env, terminal_patch, "after-wake") as native:
                    acquire_terminal(native)
                    native.call("session/close", {"sessionId": identity})
                report = status()
                require(report["stream"] == "ready" and report["owner"]["worker"]["registration"] == registration,
                        "A new listener replaced the recovered DSH watcher")
                messages = json.loads(cli("--json", mailbox_command="inbox"))["messages"]
                require(sorted(item["message_id"] for item in messages) == sorted(arrivals),
                        "The recovered DSH wake lost or duplicated queued mail")
                no_request_during_recheck(requests)
                return

            if enrolled:
                stop()
                third = arrive()
                connect()
                require(not status()["owned"], "Enrollment replay restarted an explicitly stopped listener")
                no_request_during_recheck(requests)
                cli("start")
                receive(third)

            with acp(binary, work, env, terminal_patch, "approval", exit_status=-signal.SIGKILL) as native:
                acquire_terminal(native)
                request_approval(native, requests)
                native.child.kill()
            held = arrive()
            no_request_during_recheck(requests)
            require(not settled(held), "The supervisor retired a wake during a retained approval hold")
            require(not (workspace / "permission-canary").exists(), "The interrupted approval ran its tool")


def probe_owner(launcher, work, env, scope, session, status, arrive, requests, manual_stop, interruption):
    base = [str(launcher), "mailbox", "listener"]
    command = [*base, "dsh-acp", "--as", ROLE]
    workspace = work / "workspace"

    @contextmanager
    def connected(label):
        with process(command, env, work / f"owner-{label}.log", cwd=workspace, interactive=True) as child:
            native = AcpControl(child)
            hello = native.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}})
            require(hello["protocolVersion"] == 1, "The owner did not relay ACP initialization")
            yield native
            child.stdin.close()
            require(child.wait(timeout=10) == 0, "The owner did not relay and close on transport EOF")

    def reopen(native):
        native.session = session
        native.call("session/resume", {**scope, "sessionId": session})

    def ready(previous=None):
        report = status_with_owner()
        worker = (report.get("owner") or {}).get("worker") or {}
        current = worker.get("registration")
        return current if report["stream"] == "ready" and current != previous else None

    def status_with_owner():
        result = subprocess.run([*base, "status", "--as", ROLE, "--owner", "--stream"], cwd=workspace,
                                env=env, text=True, capture_output=True, timeout=8, check=True)
        return json.loads(result.stdout)

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "dsh", "session": session},
        }

    registration = wait_for(ready, "the initial DSH listener registration")
    if interruption is not None:
        def latest():
            return status()["dsh_wake"].get("last_interruption")

        def latest_native():
            return status()["dsh_wake"].get("last_native_interruption")

        def refusals():
            result = subprocess.run([*base, "dsh-refusals", "--as", ROLE], cwd=workspace,
                                    env=env, text=True, capture_output=True, timeout=8, check=True)
            report = json.loads(result.stdout)
            require(report["harness"] == "dsh", "The refusal report changed harness")
            return report["alerts"]

        def refuse(native):
            failure = native.prompt("Read the fixture greeting.")
            provider_request(requests, "refusal")
            reply = native.response(failure)
            require(reply.get("error", {}).get("code") == -32603,
                    "Stock DSH did not return the expected generic prompt error")

        with connected("terminal-interruption") as native:
            reopen(native)
            require(latest() is None and latest_native() is None and refusals() == [],
                    "DSH reported an interruption before any prompt")
            refuse(native)
            retained = latest()
            require(retained and retained.keys() == {"outcome", "observed_at", "source"}
                    and retained["outcome"] == "internal_error" and retained["source"] == "session/prompt",
                    "The listener failed to retain the redacted ACP error")
            refused = latest_native()
            require(refused and refused.keys() == {"outcome", "turn", "observed_at", "source", "code"}
                    and refused["source"] == "turn/end" and refused["code"] == "CONTENT_REFUSED",
                    "The owned DSH session did not retain the native refusal code")
            first = refusals()
            require(len(first) == 1 and len(first[0]["alert_id"]) == 64
                    and first[0]["session_id"] == session and first[0]["turn"] == refused["turn"]
                    and first[0]["observed_at"] == refused["observed_at"]
                    and first[0]["code"] == "CONTENT_REFUSED" and first[0]["source"] == "turn/end",
                    "The first exact DSH refusal was missing from history")
            histories = list((work / "mailbox").rglob("dsh-refusals"))
            require(len(histories) == 1, "The fixture did not publish an exact refusal journal")
            history_dir, = histories
            history_dir.rename(history_dir.with_name("fixture-saved-refusal-history"))
            require(refusals() == first, "A legacy latest refusal lost its identity or timestamp")

            def provider_error():
                pending = native.prompt("Read the HTTP error fixture.")
                provider_request(requests, "http-error")
                reply = native.response(pending)
                require(reply.get("error", {}).get("code") == -32603, "Expected the generic ACP HTTP error")

            foreign = native.call("session/new", scope)["sessionId"]
            native.session = foreign
            refuse(native)
            native.call("session/close", {"sessionId": foreign})
            native.session = session
            require(latest_native() == refused and refusals() == first,
                    "A foreign refusal changed the paired interruption or history")
            provider_error()
            error = latest_native()
            require(error and error["code"] == "INVALID_REQUEST" and error["turn"] > refused["turn"],
                    "The native terminal record lost the distinct HTTP failure")
            retained = latest()

            pending = native.prompt("Hold for message")
            provider_request(requests, "busy")
            try:
                overlapping = native.response(native.prompt("Try a second fixture request."))
                require(overlapping.get("error", {}).get("code") == -32602 and latest() == retained,
                        "The listener treated rejected admission as a terminal interruption")
                send(native.child, {"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}})
                cancelled = native.response(pending)
                require(cancelled.get("result", {}).get("stopReason") == "cancelled",
                        "Stock DSH did not return the expected cancellation")
            finally:
                interruption.set()
            retained = latest()
            aborted = latest_native()
            require(retained and retained["outcome"] == "cancelled", "The listener lost the exact cancellation")
            require(aborted and aborted["outcome"] == "aborted" and aborted["turn"] > error["turn"]
                    and "code" not in aborted, "The native cancellation replaced a provider code with the wrong state")
            native.call("session/close", {"sessionId": session})
            wait_for(lambda: released(registration), "release of the listener after explicit ACP close")
        require(latest() == retained, "Explicit close or transport EOF changed the final interruption")
        require(latest_native() == aborted, "Explicit close or transport EOF changed the native interruption")
        require(refusals() == first, "A later error, cancellation or close removed the legacy refusal")
        with connected("later-refusal") as native:
            reopen(native)
            refuse(native)
            current = latest_native()
            native.call("session/close", {"sessionId": session})
        alerts = refusals()
        require(current["turn"] > refused["turn"] and len(alerts) == 2 and alerts[0] == first[0]
                and alerts[1]["turn"] == current["turn"] and alerts[1]["session_id"] == session
                and alerts[1]["alert_id"] != first[0]["alert_id"] and refusals() == alerts,
                "The next ACP launch did not preserve both exact refusal identities")
        # Replay the same native turn through the other admitted report path.
        grant_path = (work / "wake.json").relative_to(ROOT)
        subprocess.run([*base, "dsh-frontend-event", "--as", ROLE, "--grant", str(grant_path),
                        "--owner-pid", str(os.getpid())], cwd=workspace, env=env, text=True,
                       input=json.dumps({"session": session, "turn": current["turn"], "outcome": "content_refused"}),
                       capture_output=True, timeout=8, check=True)
        require(status()["dsh_terminal"]["last_native_interruption"] == current and refusals() == alerts,
                "The frontend replay duplicated or changed the first ACP refusal observation")
        return

    catalog = work / "acp-owner-catalog.json"
    write_private(catalog, {"enrollments": [{
        "working_directory": workspace.relative_to(ROOT).as_posix(),
        "state_directory": (work / "mailbox").relative_to(ROOT).as_posix(),
        "role": ROLE, "native_session": f"dsh:{session}",
    }]})
    catalog_env = {**env, "PATH": f"{launcher.parent}{os.pathsep}{env['PATH']}"}

    def verify_catalog(compliance, supervision, lifecycle):
        command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--check-health",
                   "--catalog", catalog.relative_to(ROOT).as_posix()]
        result = subprocess.run(command, cwd=ROOT, env=catalog_env, text=True, capture_output=True, timeout=15)
        healthy = compliance == "healthy"
        require(result.returncode == (0 if healthy else 1), result.stderr or result.stdout)
        row, = json.loads(result.stdout)["enrollments"]
        require(row["ok"] == healthy and row["role"] == ROLE and session not in result.stdout
                and row["native_pairing"]["state"] == "matching" and row["supervision"]["state"] == supervision
                and row["lifecycle"]["state"] == lifecycle and row["compliance"]["state"] == compliance,
                f"Unexpected lifecycle or compliance in the DSH ACP catalog: {row}")

    with connected("transport-loss") as native:
        reopen(native)
        other = native.call("session/new", scope)["sessionId"]
        native.call("session/close", {"sessionId": other})
        require(ready() == registration, "Closing a different DSH session changed the listener")
    require(ready() == registration, "Closing the ACP transport changed the listener")
    verify_catalog("healthy", "supervised", "clear")

    with connected("explicit-close") as native:
        reopen(native)
        response = native.response(native.send("session/resume", {**scope, "sessionId": session}))
        require("error" in response and ready() == registration, "A rejected ACP resume changed the listener")
        native.call("session/close", {"sessionId": session})
        wait_for(lambda: released(registration), "release of the listener after explicit ACP close")
    queued = arrive()
    require(released(registration), "A queued message overrode the retained DSH exit")
    verify_catalog("intentional_exit", "absent", "expected_session_exit")

    with connected("exact-return") as native:
        reopen(native)
        replacement = wait_for(lambda: ready(registration), "an exact replacement DSH listener")
        verify_catalog("healthy", "supervised", "clear")
        result = subprocess.run([str(launcher), "mailbox", "inbox", "--as", ROLE, "--json"], cwd=workspace,
                                env=env, text=True, capture_output=True, timeout=8, check=True)
        inbox = json.loads(result.stdout)
        require(queued in [message["message_id"] for message in inbox["messages"]],
                "The revived listener's mailbox lost the queued message")
        native.call("session/close", {"sessionId": session})
        wait_for(lambda: released(replacement), "the replacement DSH listener's retained exit")
    manual_stop()
    with connected("manual-stop") as native:
        reopen(native)
        require(not status()["owned"] and status().get("session_exit") is None,
                "An ACP resume undid a manual listener stop")
    verify_catalog("host_attention", "absent", "retained_stop")
    require(requests.empty(), "The DSH lifecycle started unexpected model work")


class KeepRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def probe_web_owner(binary, work, env, config, other, cli, arrive, requests, supervisor,
                    *, terminal_interruption=False):
    workspace = work / "workspace"
    session = config["session"]
    url_file = work / "browser-owner.json"
    prompt_gate = work / "web-interruption"
    plugin = work / "web-owner-fixture"
    plugin.mkdir(mode=0o700)
    package = "reasonbraid-dsh-web-owner-fixture"
    (plugin / "package.json").write_text(json.dumps({
        "name": package, "version": "1.0.0", "type": "module",
        "exports": {".": "./host.mjs", "./client": "./client.js"},
        "dsh": {"client": {"platform": "web", "inject": ["@deepseek-ai/dsh-api-session-controller"]}},
    }), encoding="utf-8")
    module = plugin / "host.mjs"
    module.write_text('''import { randomUUID } from "node:crypto";
import { existsSync, renameSync, writeFileSync } from "node:fs";
export const inject = ["agents", "agentLoop", "commands", "connection", "webApp"];
export function apply(ctx, { file, session, promptGate }) {
    async function prepare() {
        const { agent } = await ctx.agents.resume({ resumeSessionId: session });
        const command = ctx.commands.find(agent, "reasonbraid-mailbox");
        if (!command) throw new Error("The enrolled session cannot discover the mailbox controls");
        if (promptGate) {
            const timer = setInterval(() => {
                if (!existsSync(promptGate)) return;
                clearInterval(timer);
                agent.followup({ id: randomUUID(), role: "user", source: { kind: "reasonbraid-fixture" },
                    content: [{ type: "text", text: "Read the fixture greeting." }] });
            }, 25);
            ctx.effect(() => () => clearInterval(timer));
        }
        return { url: ctx.connection.authenticatedUrl(ctx.webApp.getAdvertisedUrl()) };
    }
    void prepare().catch(error => ({ error: error.message })).then(result => {
        writeFileSync(`${file}.next`, JSON.stringify(result), { mode: 0o600 });
        renameSync(`${file}.next`, file);
    });
}
''', encoding="utf-8")
    (plugin / "client.js").write_text('''globalThis.__ModuleLoader__.load({
    id: 'reasonbraid-dsh-web-owner-fixture',
    factory() {
        return {
            inject: ['sessions', 'uiWorkspace'],
            apply(ctx) {
                globalThis.reasonbraidWebFixture = {
                    available: id => Boolean(ctx.sessions.list.getSnapshot().byId[id]),
                    open: id => ctx.uiWorkspace.openSession(id),
                    ready: id => ctx.sessions.binding(id)?.session.getSnapshot().openState === 'open',
                    async background(id) {
                        const reference = ctx.sessions.retain(id, { source: 'workspaceOperation' });
                        ctx.effect(() => () => reference.release());
                        await reference.ready;
                        return true;
                    },
                };
            },
        };
    },
});
''', encoding="utf-8")
    patch = work / "web-owner.patch.yml"
    fixture = {"file": str(url_file), "session": session}
    if terminal_interruption:
        fixture["promptGate"] = str(prompt_gate)
    patch.write_text(f"- insert:\n    - id: rb-dsh-web-pairing\n      name: {json.dumps(PAIRING.as_uri())}\n"
                     f"      config: {json.dumps(config)}\n"
                     f"    - id: rb-dsh-web-owner-fixture\n      name: {json.dumps(module.as_uri())}\n"
                     f"      config: {json.dumps(fixture)}\n")

    def request(opener, base, action=None, origin=None):
        url = urljoin(base, "reasonbraid-mailbox")
        headers = {} if origin is None else {"Origin": origin}
        req = Request(url if action is None else f"{url}?action={action}",
                      headers=headers, data=None if action is None else b"")
        try:
            with opener(req, timeout=12) as result:
                return result.status, result.read().decode()
        except HTTPError as error:
            return error.code, error.read().decode()

    def submit(browser, base, login, action):
        chromium = os.getenv("R3_BROWSER_BIN")
        if not chromium:
            return request(browser, base, action, base.rstrip("/"))[0]
        worker = ROOT / "deploy/probe_dsh_web_browser.mjs"
        run = subprocess.run(["node", worker, str(Path(chromium).resolve()), work], cwd=workspace,
                             env=env, text=True, capture_output=True, timeout=30, input=json.dumps({
                                 "login": login, "panel": urljoin(base, "reasonbraid-mailbox"), "action": action,
                             }))
        require(run.returncode == 0,
                f"The pinned browser could not exercise the native Web form: {run.stderr[-1600:]}")
        return 200

    def return_request(opener, base, native, origin=None, cookie=None, action="return"):
        origin_header = {} if origin is None else {"Origin": origin}
        credentials = {} if cookie is None else {"Cookie": cookie}
        route = urljoin(base, f"api/reasonbraid-mailbox?{urlencode({'session': native})}")
        req = Request(route, data=json.dumps({"action": action}).encode(),
                      headers={"Content-Type": "application/json", **origin_header, **credentials})
        try:
            with opener(req, timeout=12) as result:
                return result.status
        except HTTPError as error:
            return error.code

    def api_credential(base, login):
        query = urlsplit(login).query
        try:
            build_opener(KeepRedirect()).open(urljoin(base, f"connect?{query}"), timeout=10).close()
        except HTTPError as error:
            with error:
                cookie = error.headers.get("Set-Cookie")
                require(error.code == 302 and cookie, "Stock DSH Web did not issue an independent API credential")
                return cookie.split(";", 1)[0]
        raise RuntimeError("Stock DSH Web did not redirect the independent API connection")

    @contextmanager
    def connected(label, browser_check=False):
        url_file.unlink(missing_ok=True)
        args = [binary, "--profile", "web", "--patch", str(patch), "--host", "127.0.0.1", "--port", "0", "--no-open"]
        with process(args, env, work / f"web-owner-{label}.log", cwd=workspace):
            boot = wait_for(lambda: json.loads(url_file.read_text()) if url_file.is_file() else None,
                            "the stock DSH Web owner and pairing")
            require("url" in boot, boot.get("error", "Missing DSH Web login URL"))
            origin = urlsplit(boot["url"])
            base = f"{origin.scheme}://{origin.netloc}/"
            opener = build_opener(HTTPCookieProcessor(CookieJar())).open
            if not (browser_check and os.getenv("R3_BROWSER_BIN")):
                with opener(boot["url"], timeout=10) as login:
                    require(login.geturl() == base, "Stock DSH Web did not establish the browser owner session")
            yield opener, base, boot["url"]

    def status():
        return json.loads(cli("status", "--owner", "--stream"))

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "dsh", "session": session},
        }

    def queued_messages():
        inbox = json.loads(cli("--json", mailbox_command="inbox"))
        return {message["message_id"] for message in inbox["messages"]}

    def select_exact(base, login, chromium, label, expected_status, same_while_background):
        ready = work / f"{label}-background"
        gate = work / f"{label}-select"
        worker = ROOT / "deploy/probe_dsh_web_browser.mjs"
        command = ["node", worker, str(Path(chromium).resolve()), work]
        with process(command, env, work / f"{label}-browser.log", cwd=workspace, interactive=True) as child:
            child.stdin.write(json.dumps({
                "login": login, "panel": urljoin(base, "reasonbraid-mailbox"), "action": "select",
                "session": session, "other": other, "ready": str(ready), "gate": str(gate),
                "status": expected_status,
            }).encode())
            child.stdin.close()
            wait_for(lambda: ready.exists() or child.poll() is not None, "DSH Web background history")
            require(ready.exists(), "The stock Web client could not load background history")
            require(same_while_background(), "Background DSH Web history changed the listener state")
            gate.touch(mode=0o600)
            require(child.wait(timeout=20) == 0, "The stock Web client did not observe the expected return response")

    if terminal_interruption:
        def interruption():
            return json.loads(cli("status", "--stream", "--harness")).get("dsh_terminal", {}).get("last_native_interruption")

        def refusals():
            return json.loads(cli("dsh-refusals"))["alerts"]

        with connected("native-interruption") as (browser, base, _):
            require(request(browser, base)[0] == 200 and interruption() is None and refusals() == [],
                    "The exact Web owner failed to start with a clean interruption report")

            def refuse_foreign(parent_pid, native, expected):
                result = subprocess.run(["rb", "mailbox", "listener", "dsh-frontend-event", "--as", ROLE,
                                         "--grant", config["grant"], "--owner-pid", str(parent_pid)],
                                        cwd=workspace, env=env, text=True, capture_output=True, timeout=8,
                                        input=json.dumps({"session": native, "turn": 1, "outcome": "content_refused"}))
                require(result.returncode != 0 and expected in result.stderr
                        and interruption() is None and refusals() == [],
                        "An unauthorized frontend report changed the paired DSH status")

            refuse_foreign(supervisor.pid, session, "direct child of the DSH frontend")
            refuse_foreign(os.getpid(), other, "does not match the paired grant")
            prompt_gate.touch(mode=0o600)
            provider_request(requests, "refusal")
            retained = wait_for(interruption, "the paired Web session's refused turn")
            require(retained.keys() == {"outcome", "code", "turn", "source", "observed_at"}
                    and retained["outcome"] == "error" and retained["code"] == "CONTENT_REFUSED"
                    and retained["source"] == "turn/end" and retained["turn"] > 0,
                    "The paired Web owner failed to retain the exact redacted native outcome")
            alerts = refusals()
            require(len(alerts) == 1 and alerts[0]["session_id"] == session
                    and alerts[0]["turn"] == retained["turn"]
                    and alerts[0]["observed_at"] == retained["observed_at"],
                    "The paired Web refusal was not recorded in the shared history")
        require(interruption() == retained and refusals() == alerts,
                "The Web process exit changed the retained report or alert")
        return

    initial = status()["owner"]["worker"]["registration"]
    with connected("disconnect") as (browser, base, login):
        code, panel = request(browser, base)
        require(code == 200 and "Take mailbox offline" in panel, f"The browser owner could not open the panel ({code})")
        origin = base.rstrip("/")
        require(request(urlopen, base, "leave", origin)[0] == 401, "The panel did not require a valid owner credential")
        require(request(browser, base, "leave", "http://different.invalid")[0] == 403,
                "The panel accepted a different origin")
        require(request(browser, base, "leave")[0] == 403, "The panel accepted a post without an origin")
        require(return_request(urlopen, base, session, origin) == 401, "The return route accepted a missing credential")
        require(return_request(browser, base, session, "http://different.invalid") == 403,
                "The return route accepted a different origin")
        require(return_request(browser, base, session) == 403, "The return route accepted a missing origin")
        require(return_request(browser, base, other, origin) == 404, "The return route accepted a different session")
        require(return_request(browser, base, session, origin, action="leave") == 400,
                "The Web return route accepted a leave action")
        require(return_request(urlopen, base, session, origin, cookie=api_credential(base, login)) == 403,
                "The Web return route accepted an independent API owner")
    require(status()["owner"]["worker"]["registration"] == initial, "Web shutdown unexpectedly released the listener")

    with connected("departure", browser_check=True) as (browser, base, login):
        worker = status()["owner"]["worker"]
        parent = subprocess.check_output(["ps", "-o", "ppid=", "-p", str(worker["pid"])], text=True)
        require(int(parent.strip()) == supervisor.pid and worker["registration"] == initial,
                "Only the fixture's original worker can be stopped for this check")
        supervisor.send_signal(signal.SIGSTOP)
        try:
            os.kill(worker["pid"], signal.SIGKILL)

            def observed_gap():
                report = status()
                if not report["owned"]:
                    return report.get("supervisor_gap")
                return None

            gap = wait_for(observed_gap, "the exact Web listener supervisor gap")
            require(gap["last_worker_registration"] == initial, "The supervisor gap lost its original worker identity")
            departed = gap["generation"]
            code = submit(browser, base, login, "leave")
            require(code == 200, f"The exact Web owner failed to take the listener offline during the gap ({code})")
            wait_for(lambda: released(departed), "the retained Web owner exit")
            queued = arrive()
            require(released(departed), "Queued mail overrode the Web owner's intentional exit")
        finally:
            supervisor.send_signal(signal.SIGCONT)
        require(supervisor.wait(timeout=8) == 0 and released(departed),
                "The Web supervisor restarted a worker after the retained exit")

    chromium = os.getenv("R3_BROWSER_BIN")
    previous = initial
    if chromium:
        with connected("automatic-return", browser_check=True) as (_, base, login):
            select_exact(base, login, chromium, "automatic-return", 200, lambda: released(departed))
        previous = status()["owner"]["worker"]["registration"]
        require(previous != initial and queued in queued_messages(),
                "Visible exact Web return did not restore the listener and its queued message")
        with connected("leave-again", browser_check=True) as (browser, base, login):
            require(submit(browser, base, login, "leave") == 200, "The Web panel could not release the second listener")
            wait_for(lambda: released(previous), "the second retained Web exit")

    with connected("return", browser_check=True) as (browser, base, login):
        code = submit(browser, base, login, "return")
        require(code == 200, f"The exact Web owner failed to restore the listener ({code})")
        require(status()["owner"]["worker"]["registration"] != previous, "The Web return reused a retired worker")
        require(queued in queued_messages(), "The revived Web listener lost its queued message")
    cli("stop")
    wait_for(lambda: not status()["owned"], "the operator's Web listener stop")
    with connected("manual-stop") as (browser, base, login):
        require(request(browser, base, "return", base.rstrip("/"))[0] == 409,
                "The Web owner bypassed an operator stop")
        if chromium:
            select_exact(base, login, chromium, "manual-stop", 409, lambda: not status()["owned"])
        require(not status()["owned"] and status().get("session_exit") is None,
                "Web return overrode the operator's listener stop")
    if chromium:
        print("DSH WEB OWNER: visible exact return, held background history, minimized browser and operator stop passed")
    require(requests.empty(), "The DSH Web lifecycle started unexpected model work")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=Path("target/debug/rb"))
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--enrolled", action="store_true", help="let host enrollment start the native supervisor")
    modes.add_argument("--retained-wake", action="store_true", help="verify recurring stock wakes after host recovery")
    modes.add_argument("--stopped-startup", dest="stop_phase", action="store_const", const="startup",
                       help="verify cancellation of a stalled ACP initialization")
    modes.add_argument("--stopped-wake", dest="stop_phase", action="store_const", const="wake",
                       help="verify worker shutdown during a stock DSH model turn")
    modes.add_argument("--coordinator-wake", action="store_true", help="verify native wake from a real coordinator grant")
    modes.add_argument("--owner-lifecycle", action="store_true", help="exercise adopted ACP close and return")
    modes.add_argument("--owner-interruption", action="store_true", help="inspect a paired ACP prompt failure and cancellation")
    modes.add_argument("--frontend-binding", action="store_true", help="verify the stock ACP frontend's wake scope")
    modes.add_argument("--web-owner-lifecycle", action="store_true", help="exercise the stock Web owner controls")
    modes.add_argument("--web-interruption", action="store_true", help="verify the paired Web owner's native failure report")
    modes.add_argument("--desktop-app", type=Path, help="exercise the owner menu in the verified macOS app")
    modes.add_argument("--desktop-interruption", type=Path, metavar="APP_BUNDLE",
                       help="verify the paired owner's native failure report in the macOS app")
    args = parser.parse_args()
    app_path = args.desktop_app or args.desktop_interruption
    desktop_app = desktop_bundle(app_path) if app_path else None
    owner_lifecycle = args.owner_lifecycle or args.owner_interruption
    enrolled = args.enrolled or owner_lifecycle or args.stop_phase is not None
    retained = args.retained_wake or args.coordinator_wake
    rb = (ROOT / args.rb).resolve(strict=True)
    require(rb.is_relative_to(ROOT) and os.access(rb, os.X_OK), "Use a checkout rb executable")
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target" if desktop_app else "target/dsh-host-mailbox-wake-probe")
    role, sender, tenant = f"rol_{uuid4()}", f"rol_{uuid4()}", f"ten_{uuid4()}"
    exchange = CoordinatorExchange(role, sender, tenant) if args.coordinator_wake else None
    history = Event()
    with (TemporaryDirectory(prefix="dl-" if desktop_app else "run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL,
                           hold_wake=args.stop_phase == "wake") as (port, requests, release_busy, _),
          mailbox_fixture(role, sender, enrollment=(ROLE, tenant) if enrolled or retained else None,
                          on_request=exchange.handle if exchange is not None else None) as (mailbox, arrive, _)):
        work = Path(scratch)
        probe(binary, rb, work, dsh_environment(work, port), mailbox, role, sender, tenant,
              requests, history, arrive, enrolled, owner_lifecycle, args.frontend_binding,
              args.web_owner_lifecycle or args.web_interruption, desktop_app, retained=retained,
              interruption=release_busy if args.owner_interruption else None, web_interruption=args.web_interruption,
              desktop_interruption=args.desktop_interruption is not None, exchange=exchange, stop_phase=args.stop_phase)
    if args.stop_phase:
        print(f"The DSH worker reaped its process group during {args.stop_phase} and the independent ACP session kept working.")
        return
    if args.desktop_interruption:
        print("DSH DESKTOP OWNER: the visible paired conversation's exact native refusal survived app exit")
        return
    if desktop_app:
        print("DSH DESKTOP OWNER: menu release, manual return, and automatic exact selection passed")
        return
    if args.web_owner_lifecycle:
        print("DSH WEB OWNER: authenticated departure stopped the exact supervisor gap and return restored queued mail")
        return
    if args.web_interruption:
        print("DSH WEB OWNER: the paired frontend retained its native refusal after process exit")
        return
    if args.frontend_binding:
        print("DSH ACP FRONTEND: profile held recovery until its client resumed the exact session, then woke it")
        return
    if args.owner_interruption:
        print("DSH ACP OWNER: exact refusal history and native outcomes survived close, EOF and a later launch")
        return
    if args.owner_lifecycle:
        print("DSH ACP OWNER: exact close released the listener, exact resume returned queued mail, and EOF preserved ownership")
        return
    if args.retained_wake:
        print("DSH HOST MAILBOX WAKE: one recovered listener settled two arrivals and returned the exact conversation")
        return
    if args.coordinator_wake:
        print("The original coordinator grant stayed queued during DSH terminal ownership and woke the conversation once on close.")
        return
    mode = "enrolled listener and restart" if args.enrolled else "private ACP supervisor"
    print(f"DSH HOST MAILBOX WAKE: {mode} woke the saved session, yielded ownership, and held approval")


if __name__ == "__main__":
    main()
