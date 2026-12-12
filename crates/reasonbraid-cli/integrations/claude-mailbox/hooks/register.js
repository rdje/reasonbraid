import { completeWakeTurn, registerWake, startWake } from "./wake.js";

async function showMailboxActivity(host, cwd, options, wake, display) {
    const managed = options.source === "managed" || wake;
    const argv = managed ? ["rb", "mailbox", "listener", "follow"] : ["rb", "mailbox", "listen", "--text"];
    if (wake) argv.push("--events");
    argv.push("--activity", options.verbosity ?? "normal");
    const role = wake?.role || options.role;
    if (role) {
        argv.push("--as", role);
    }

    let pending = "";
    const limit = wake ? 8192 : 240;
    const child = host.spawn({ argv, cwd, sandbox: true });
    for await (const chunk of child) {
        if (chunk.stream !== "stdout") {
            continue;
        }
        const lines = (pending + chunk.text).split("\n");
        pending = lines.pop();
        for (const line of lines) {
            if (line.length === 0) {
                continue;
            }
            if (line.length > limit) throw new Error("Mailbox activity line exceeds the size limit");
            const notice = wake ? JSON.parse(line) : undefined;
            if (wake) wake.observe(notice.event);
            const activity = wake ? notice.activity?.text : line;
            if (typeof activity === "string" && activity.length <= 240 && !/\p{Cc}/u.test(activity)) {
                if (display) host.log(activity);
            } else if (activity !== undefined) {
                throw new Error("Invalid mailbox activity text");
            }
        }
        if (pending.length > limit) {
            throw new Error("Mailbox activity line exceeds the size limit");
        }
    }
    const component = managed ? "activity display" : "mailbox listener";
    if (display) host.log(`ReasonBraid ${component} exited. Check the saved mailbox and listener status.`);
}

export function register(on, options) {
    const state = options.wakeGrant ? { current: undefined, ordinaryIdle: true, status: "idle" } : undefined;
    if (state) registerWake(on, state);
    on("turn.complete", async ($, event, next) => {
        if (state) await completeWakeTurn(state, event);
        if (event.agentId === undefined && event.reason === "refusal" && !event.isAborted) {
            try {
                const cli = await $.env.get("REASONBRAID_CLAUDE_TERMINAL_RB");
                if (cli) {
                    const cwd = await $.session.cwd();
                    const notice = {
                        hook_event_name: "ReasonBraidTurnComplete", session_id: await $.session.id(),
                        cwd, turn_id: event.turnId, reason: event.reason,
                    };
                    const result = await $.process.run(
                        [cli, "mailbox", "listener", "claude-session-hook"],
                        { cwd, sandbox: true, stdin: JSON.stringify(notice), timeoutMs: 3000 },
                    );
                    if (result.exitCode !== 0) throw new Error("Could not record the turn outcome");
                }
            } catch {
                $.ui.log("ReasonBraid could not record the Claude Code refusal. Check the local listener status.");
            }
        }
        return next(event);
    });
    on("session.start", async ($, event, next) => {
        const started = await next(event);
        const display = event.isInteractive && event.surface === "terminal";
        if (display || state) {
            const host = {
                spawn: (request) => $.process.spawn(request),
                log: (line) => $.ui.log(line),
                now: () => $.clock.now(),
                id: () => $.session.id(),
                cwd: () => $.session.cwd(),
                worktree: async (path) => (await $.vcs.detect({ path }))?.root,
                read: (path) => $.fs.read(path),
                managedProfile: async () => await $.env.get("CLAUDE_CODE_DISABLE_AGENT_VIEW") === "1"
                    ? $.env.get("CLAUDE_CONFIG_DIR") : undefined,
                managedLaunch: () => $.env.get("REASONBRAID_CLAUDE_LAUNCH_ID"),
                readAdmission: (key) => $.store.get(key),
                writeAdmission: (key, value) => $.store.set(key, value),
                run: (argv, init) => $.process.run(argv, init),
                submit: (prompt) => $.prompt.submit(prompt),
            };
            const opening = state && startWake(host, state, options);
            if (state) state.opening = opening;
            void followMailbox(host, started.cwd, options, opening, display);
        }
        return started;
    });
}

async function followMailbox(host, cwd, options, opening, display) {
    let wake;
    try {
        wake = await opening;
        // Claude Code owns the child until its stream ends or the mod unloads.
        await showMailboxActivity(host, wake?.root ?? cwd, options, wake, display);
    } catch {
        host.log("ReasonBraid mailbox activity unavailable. Check rb, the saved mailbox and its wake grant.");
    } finally {
        wake?.observe("disconnected");
    }
}
