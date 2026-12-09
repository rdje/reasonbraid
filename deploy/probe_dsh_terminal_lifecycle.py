#!/usr/bin/env python3
"""Observe stock DSH owner lifecycle and the scoped Web command surface."""

import json
from pathlib import Path
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory

from probe_claude_mailbox_wake import ROOT, local_directory, provider_fixture, provider_request, require
from probe_claude_cli_mailbox_wake import wait_for
from probe_codex_mailbox_wake import process
from probe_dsh_mailbox_wake import acp, dsh_environment


def observer_patch(work, audit):
    module = work / "lifecycle-observer.mjs"
    module.write_text('''import { appendFileSync } from "node:fs";
export const inject = ["agents"];
export function apply(ctx, { audit }) {
    for (const event of ["agent/created", "agent/disposed"]) {
        ctx.on(event, ({ agent, ...details }) => {
            const row = { event, session: agent.session.id, fields: Object.keys(details).sort() };
            if (details.source !== undefined) row.source = details.source;
            appendFileSync(audit, JSON.stringify(row) + "\\n");
        });
    }
}
''', encoding="utf-8")
    settings = {"audit": str(audit)}
    patch = work / "lifecycle.patch.yml"
    patch.write_text(f"- insert:\n    - id: rb-fixture-lifecycle\n      name: {json.dumps(module.as_uri())}\n"
                     f"      config: {json.dumps(settings)}\n", encoding="utf-8")
    return patch


def probe(binary, work, env, requests):
    audit = work / "lifecycle.jsonl"
    patch = observer_patch(work, audit)
    workspace = work / "workspace"
    scope = {"cwd": str(workspace), "mcpServers": []}

    def events():
        return [json.loads(line) for line in audit.read_text().splitlines()]

    with acp(binary, work, env, patch, "explicit-close") as client:
        session = client.call("session/new", scope)["sessionId"]
        client.session = session
        request = client.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        client.completed(request)
        client.call("session/close", {"sessionId": session})
    before_resume = events()

    def resume(client):
        client.session = session
        client.call("session/resume", {**scope, "sessionId": session})

    with acp(binary, work, env, patch, "stdio-eof") as client:
        resume(client)
    after_eof = events()

    with acp(binary, work, env, patch, "killed-owner", exit_status=-signal.SIGKILL) as client:
        resume(client)
        client.child.kill()
    after_kill = events()

    with acp(binary, work, env, patch, "returned-owner") as client:
        resume(client)
        client.call("session/close", {"sessionId": session})

    def created(source):
        return {"event": "agent/created", "session": session, "source": source, "fields": ["signal", "source"]}

    disposed = {"event": "agent/disposed", "session": session, "fields": []}
    require(before_resume == [created("startup"), disposed], "Unexpected explicit ACP close callbacks")
    require(after_eof[len(before_resume):] == [created("resume"), disposed], "Transport EOF changed disposal")
    require(after_kill[len(after_eof):] == [created("resume")], "Abrupt loss emitted an unexpected callback")
    require(events()[len(after_kill):] == [created("resume"), disposed], "Failed exact return after abrupt loss")
    require(requests.empty(), "DSH started unexpected model work while reopening the saved session")
    print("ACP close and stdio EOF produced identical disposal callbacks. Abrupt loss produced none.")
    print("Exact same-session resume published agent/created(resume) without starting a turn.")
    return session


def web_commands(binary, work, env, session):
    module = work / "command-observer.mjs"
    module.write_text('''import { renameSync, writeFileSync } from "node:fs";
export const inject = ["agents", "agentLoop", "commands"];
export function apply(ctx, { session, cwd, audit }) {
    const name = "rb-owner-test";
    const calls = [];
    const commands = {
        inject: ["commands"],
        apply(commandCtx) {
            commandCtx.commands.register({
                name,
                description: "Test a direct command to the enrolled DSH session",
                handler({ agent, signal }) {
                    signal.throwIfAborted();
                    calls.push(agent.session.id);
                    return { kind: "success", text: "Exact owner command accepted" };
                },
            });
        },
    };
    ctx.on("agent/created", ({ agent, source }) => {
        if (source === "resume" && agent.session.id === session && agent.session.header.cwd === cwd) {
            agent.ctx.plugin(commands);
        }
    });

    function run(agent, signal = new AbortController().signal) {
        return ctx.commands.execute(agent, `/${name}`, [], signal);
    }

    async function withExactOwner(test) {
        const handle = await ctx.agents.resume({ resumeSessionId: session });
        try {
            return await test(handle.agent);
        } finally {
            await handle.dispose();
        }
    }

    async function observe() {
        const first = await withExactOwner(async (agent) => {
            const names = ctx.commands.list(agent).map(({ name }) => name);
            const other = await ctx.agents.create({ meta: { cwd } });
            try {
                const unrelated = ctx.commands.find(other.agent, name) === undefined
                    && await run(other.agent) === undefined;
                const cancelled = await run(agent, AbortSignal.abort()).catch(() => undefined);
                const result = await run(agent);
                return {
                    names,
                    unrelated,
                    cancelled: cancelled?.result.kind !== "success",
                    admitted: result?.result.kind,
                };
            } finally {
                await other.dispose();
            }
        });
        const released = ctx.agents.get(session) === undefined;
        const returned = await withExactOwner(async (agent) => (await run(agent))?.result.kind);
        return { ...first, released, returned, calls };
    }
    void observe().catch((error) => ({ error: String(error) })).then((result) => {
        const temporary = `${audit}.next`;
        writeFileSync(temporary, JSON.stringify(result) + "\\n");
        renameSync(temporary, audit);
    });
}
''', encoding="utf-8")
    audit = work / "commands.json"
    settings = {"audit": str(audit), "session": session, "cwd": str(work / "workspace")}
    patch = work / "web.patch.yml"
    patch.write_text(f"- insert:\n    - id: rb-fixture-commands\n      name: {json.dumps(module.as_uri())}\n"
                     f"      config: {json.dumps(settings)}\n", encoding="utf-8")
    args = [binary, "--profile", "web", "--patch", str(patch), "--host", "127.0.0.1", "--port", "0", "--no-open"]
    with process(args, env, work / "web.log", cwd=work / "workspace"):
        registry = wait_for(lambda: json.loads(audit.read_text()) if audit.is_file() else None,
                            "the live stock DSH web command registry")
        require("names" in registry, f"Could not inspect the stock DSH Web registry: {registry.get('error')}")
        names = set(registry["names"])
        require(names - {"rb-owner-test"} and not {"exit", "quit"} & names,
                "The stock DSH Web exit commands changed")
        require("rb-owner-test" in names and registry["admitted"] == "success",
                "The exact session's Web command was not dispatched")
        require(registry["unrelated"] and registry["cancelled"], "An unrelated or cancelled command was admitted")
        require(registry["released"] and registry["returned"] == "success",
                "The command was not scoped to the reopened session owner")
        require(registry["calls"] == [session, session], "Unexpected command handler invocation")
    print("The stock DSH web command registry exposes neither /exit nor /quit.")
    print("The Web profile dispatched a scoped command only to the exact saved session, including after native reacquisition.")


def main():
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    with (TemporaryDirectory(prefix="dsh-lifecycle-", dir=local_directory(ROOT, "target")) as scratch,
          provider_fixture() as (port, requests, _, _)):
        work = Path(scratch)
        env = dsh_environment(work, port)
        version = subprocess.run([binary, "--version"], cwd=work / "workspace", env=env,
                                 check=True, capture_output=True, text=True, timeout=10).stdout.strip()
        tui = subprocess.run([binary, "--profile", "tui", "--help"], cwd=work / "workspace", env=env,
                             stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=10)
        require(tui.returncode != 0 and 'profile "tui" does not exist' in tui.stderr,
                "The stock DSH terminal profile changed")
        print(f"Stock DSH {version} has no installed tui profile.")
        session = probe(binary, work, env, requests)
        web_commands(binary, work, env, session)
        require(requests.empty(), "The Web command inventory started unexpected model work")


if __name__ == "__main__":
    main()
