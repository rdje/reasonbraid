#!/usr/bin/env python3
"""Observe the public lifecycle callbacks of the official macOS DSH Desktop app."""

import argparse
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
from tempfile import TemporaryDirectory

from probe_claude_cli_mailbox_wake import wait_for
from probe_claude_mailbox_wake import ROOT, local_directory, require
from probe_codex_mailbox_wake import process
from probe_dsh_mailbox_wake import acp, dsh_environment


OBSERVER = '''import { appendFileSync } from "node:fs";
export const inject = ["agents", "agentLoop"];
export function apply(ctx, { session, audit }) {
    function note(event, fields = {}) {
        appendFileSync(audit, JSON.stringify({ event, ...fields }) + "\\n", { mode: 0o600 });
    }
    ctx.on("agent/created", ({ agent, source }) => {
        if (agent.session.id === session) note("agent/created", { source });
    });
    ctx.on("agent/disposed", ({ agent, ...details }) => {
        if (agent.session.id === session) note("agent/disposed", { fields: Object.keys(details) });
    });
    ctx.on("exit", signal => note("exit", { signal }));
    ctx.effect(() => () => note("plugin-dispose"));
    void ctx.agents.resume({ resumeSessionId: session }).then(() => note("ready"))
        .catch(error => note("failed", { message: error.message }));
}
'''

ACTION = '''ObjC.import('AppKit');
function run(args) {
    const [pid, expectedBundle, action] = args;
    const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(pid));
    if (!app || ObjC.unwrap(app.bundleIdentifier) !== 'com.deepseek.dsh'
        || ObjC.unwrap(app.bundleURL.path) !== expectedBundle) throw new Error('Desktop fixture identity mismatch.');
    if (action === 'hidden') return String(Boolean(app.hidden));
    if (action === 'hide') return String(Boolean(app.hide));
    if (action === 'quit') return String(Boolean(app.terminate));
    throw new Error('Unsupported fixture action.');
}
'''


def probe(binary, bundle, work):
    env = dsh_environment(work, 1)
    empty = work / "initial.patch.yml"
    empty.write_text("[]\n")
    with acp(binary, work, env, empty, "seed-desktop") as native:
        session = native.call("session/new", {"cwd": str(work / "workspace"), "mcpServers": []})["sessionId"]
        native.call("session/close", {"sessionId": session})

    module = work / "desktop-observer.mjs"
    module.write_text(OBSERVER, encoding="utf-8")
    controller = work / "desktop-owner-action.js"
    controller.write_text(ACTION, encoding="utf-8")
    audit = work / "desktop-events.jsonl"
    settings = {"session": session, "audit": str(audit)}
    profile = work / "profile/profiles/desktop"
    profile.mkdir(parents=True, mode=0o700)
    (profile / "cordis.patch.yml").write_text(f"- insert:\n    - id: rb-desktop-owner-observer\n"
                                              f"      name: {json.dumps(module.as_uri())}\n"
                                              f"      config: {json.dumps(settings)}\n")
    executable, version = desktop_executable(bundle)

    def recorded():
        return [json.loads(row) for row in audit.read_text().splitlines()] if audit.is_file() else []

    def appkit(child, action):
        result = subprocess.run(["osascript", "-l", "JavaScript", controller, str(child.pid), bundle, action],
                                cwd=work, text=True, capture_output=True, timeout=5, check=True)
        return result.stdout.strip() == "true"

    def hide_app(child):
        if not appkit(child, "hidden"):
            appkit(child, "hide")
        return appkit(child, "hidden")

    def trial(label, *, graceful):
        audit.unlink(missing_ok=True)
        with desktop_process(executable, env, work, label) as child:
            event = wait_for(lambda: next((row for row in recorded() if row["event"] in {"ready", "failed"}), None),
                             "the native Desktop Host to load the exact session", timeout=25)
            require(event["event"] == "ready", event.get("message", "The Desktop session could not be loaded"))
            if graceful:
                before = recorded()
                wait_for(lambda: hide_app(child), "the application to enter its hidden state", timeout=6)
                require(recorded() == before and child.poll() is None,
                        "The hidden app changed its current native session")
                require(appkit(child, "quit"), "AppKit did not accept the Desktop quit request")
                require(child.wait(timeout=12) == 0, "The native app did not quit normally")
            else:
                child.terminate()
                child.wait(timeout=12)
        return recorded()

    first = trial("native-quit", graceful=True)
    second = trial("process-signal", graceful=False)
    ready = [{"event": "agent/created", "source": "resume"}, {"event": "ready"}]
    require(first[:2] == second[:2] == ready, "The Desktop fixture did not resume its exact native session twice")
    print(f"Stock DSH Desktop {version} resumed the exact session on both isolated launches.")
    print("Normal quit callbacks:", json.dumps(first[2:]))
    print("Process signal callbacks:", json.dumps(second[2:]))
    print("Hiding the application preserved its active native session.")


def desktop_bundle(path):
    require(not path.is_absolute(), "Supply the app path relative to the project root")
    bundle = (ROOT / path).resolve(strict=True)
    require(bundle.is_relative_to(ROOT) and bundle.stat().st_dev == ROOT.stat().st_dev,
            "Keep the verified Desktop test app on the repository volume")
    return bundle


def desktop_executable(bundle):
    with (bundle / "Contents/Info.plist").open("rb") as source:
        plist = plistlib.load(source)
    require(plist["CFBundleIdentifier"] == "com.deepseek.dsh", "Use the official Desktop application")
    return bundle / "Contents/MacOS" / plist["CFBundleExecutable"], plist["CFBundleShortVersionString"]


def desktop_process(executable, env, work, label):
    electron = work / f"electron-{label}"
    electron.mkdir(mode=0o700)
    case_env = dict(env, DSH_DESKTOP_USER_DATA_DIR=str(electron), DSH_DESKTOP_OPEN_DEVTOOLS="0",
                    TMPDIR=str(work), TMP=str(work), TEMP=str(work))
    args = [executable, f"--user-data-dir={electron}", "--no-first-run", "--disable-background-networking"]
    return process(args, case_env, work / f"{label}.log", cwd=work)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", required=True, type=Path, help="verified unpacked app path relative to the worktree")
    args = parser.parse_args()
    bundle = desktop_bundle(args.app)
    binary = shutil.which("dsh")
    require(binary, "Install the matching DSH CLI for the isolated seed session")
    with TemporaryDirectory(prefix="dt-", dir=local_directory(ROOT, "target")) as scratch:
        probe(binary, bundle, Path(scratch))


if __name__ == "__main__":
    main()
