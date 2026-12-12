import { execFile, spawn } from "node:child_process";
import { isAbsolute } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";
import { createMailboxWake, recordSessionPhase, retainedOrdinaryIdle } from "./wake.mjs";

const WIDGET_KEY = "reasonbraid-mailbox";
const RECENT_NOTICE_LIMIT = 4;

function readNotice(line) {
    if (line.length > 8192) {
        throw new Error("Mailbox notice exceeds the size limit");
    }
    const { activity, event } = JSON.parse(line);
    if (activity === undefined) {
        return { event };
    }
    const { severity, text } = activity;
    if (
        (severity !== "info" && severity !== "warning") ||
        typeof text !== "string" ||
        text.length === 0 ||
        text.length > 240 ||
        /\p{Cc}/u.test(text)
    ) {
        throw new Error("Invalid mailbox activity");
    }
    return { event, activity };
}

const exec = promisify(execFile);

function supervisorBinding(ctx, role) {
    const raw = process.env.REASONBRAID_PI_SUPERVISOR_BINDING;
    if (raw === undefined) return;
    const binding = JSON.parse(raw);
    if (!binding || ![binding.role, binding.roleId, binding.rb, binding.server,
        binding.closedEntry, binding.messageId].every((value) => typeof value === "string" && value.trim())
        || !isAbsolute(binding.rb) || binding.workspace !== ctx.cwd
        || binding.session !== ctx.sessionManager.getSessionId()
        || binding.sessionFile !== ctx.sessionManager.getSessionFile()
        || (role && role !== binding.role && role !== binding.roleId)) {
        throw new Error("The Pi process does not match the managed recovery binding.");
    }
    return binding;
}

async function recoveryConfigured(cwd, env, roleArgs) {
    try {
        const { stdout } = await exec("rb", ["mailbox", "listener", "status", "--harness", ...roleArgs], {
            cwd, env, timeout: 3000, maxBuffer: 16 * 1024,
        });
        const wake = JSON.parse(stdout).pi_wake;
        return wake != null && Object.hasOwn(wake, "retained_phase");
    } catch {
        // Existing followers using a CLI without a recovery binding retain their normal path.
        return false;
    }
}

function readClaim(child) {
    const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
    return new Promise((resolve) => {
        const timeout = setTimeout(() => finish({ state: "unavailable" }), 5000);
        function finish(claim) {
            clearTimeout(timeout);
            lines.close();
            resolve(claim);
        }
        child.once("error", () => finish({ state: "unavailable" }));
        child.once("close", () => finish({ state: "unavailable" }));
        lines.once("line", (line) => {
            try {
                const { state, closed_entry: closedEntry, role_id: roleId, server } =
                    line.length <= 8192 ? JSON.parse(line) : {};
                finish(["held", "busy", "unconfigured"].includes(state)
                    ? { state, closedEntry, roleId, server } : { state: "unavailable" });
            } catch {
                finish({ state: "unavailable" });
            }
        });
    });
}

async function acquireOwner(ctx, role, env, onLost, launch) {
    const cwd = ctx.cwd;
    const file = ctx.sessionManager.getSessionFile();
    const session = ctx.sessionManager.getSessionId();
    const actor = launch?.roleId ?? role;
    const roleArgs = actor ? ["--as", actor] : [];
    const serverArgs = launch ? [`--server=${launch.server}`] : [];
    if (!file || (!launch && !await recoveryConfigured(ctx.cwd, env, roleArgs))) {
        return { state: "unconfigured" };
    }

    const child = spawn(launch?.rb ?? "rb", ["mailbox", "wake", ...roleArgs, "pi-owner",
        "--session", session, "--session-file", file, "--owner-pid", String(process.pid), ...serverArgs], {
        cwd: ctx.cwd, env, stdio: ["pipe", "pipe", "ignore"],
    });
    let held = false;
    let stopping = false;
    child.stdin.on("error", () => {});
    const closed = new Promise((resolve) => child.once("close", () => {
        resolve();
        if (held && !stopping) onLost();
    }));
    const release = async () => {
        stopping = true;
        child.stdin.end();
        const timeout = setTimeout(() => child.kill("SIGKILL"), 1500);
        try {
            await closed;
        } finally {
            clearTimeout(timeout);
        }
    };

    const { state, closedEntry, roleId, server } = await readClaim(child);
    if (state === "held" && child.exitCode === null && child.signalCode === null
        && ctx.cwd === cwd && ctx.sessionManager.getSessionId() === session
        && ctx.sessionManager.getSessionFile() === file) {
        held = true;
        const binding = !launch && typeof roleId === "string" && roleId.startsWith("rol_")
            && typeof server === "string" && server.trim()
            ? { roleId, server, savedRole: role === roleId ? undefined : role }
            : undefined;
        const isCurrent = (current) => !stopping && child.exitCode === null && child.signalCode === null
            && current.cwd === cwd && current.sessionManager.getSessionId() === session
            && current.sessionManager.getSessionFile() === file;
        const recordInterruption = (current, outcome) => {
            if (isCurrent(current) && child.stdin.writable) {
                child.stdin.write(`${outcome}\n`);
            }
        };
        return { state, closedEntry, release, binding, isCurrent, recordInterruption, env };
    }
    await release();
    return { state: state === "held" ? "unavailable" : state };
}

async function updateManagedListener(owner, ctx, action) {
    if (!owner?.binding || !owner.isCurrent(ctx)) return;
    const { roleId, server } = owner.binding;
    const session = ctx.sessionManager.getSessionId();
    const nativeSession = `pi:${session}`;
    const bindingArgs = ["--as", roleId, `--server=${server}`];
    const options = { cwd: ctx.cwd, env: owner.env, timeout: 3000, maxBuffer: 16 * 1024 };
    try {
        const { stdout } = await exec("rb", ["mailbox", "listener", "status", "--stream", "--owner", ...bindingArgs], options);
        const status = JSON.parse(stdout);
        if (!owner.isCurrent(ctx)) return;
        if (action === "stop") {
            const registration = status.owner?.worker?.registration;
            const gap = status.supervisor_gap;
            let guard;
            if (status.managed && status.owned && typeof registration === "string") {
                guard = ["--if-registration", registration];
            } else if (typeof gap?.generation === "string"
                && (gap.last_worker_registration === null || typeof gap.last_worker_registration === "string")) {
                guard = ["--if-supervisor-generation", gap.generation];
                if (gap.last_worker_registration !== null) {
                    guard.push("--if-last-worker-registration", gap.last_worker_registration);
                }
            }
            if (!guard) return;
            await exec("rb", ["mailbox", "listener", "stop", ...bindingArgs,
                ...guard, "--session-exit", "--native-session", nativeSession], options);
        } else {
            const exit = status.session_exit;
            if (typeof exit?.registration === "string" && exit.native?.harness === "pi" && exit.native.session === session) {
                const startRole = owner.binding.savedRole ?? roleId;
                await exec("rb", ["mailbox", "listener", "start", "--as", startRole, `--server=${server}`,
                    "--if-exit-registration", exit.registration, "--native-session", nativeSession], { ...options, timeout: 12000 });
            }
        }
    } catch {
        ctx.ui.notify(`ReasonBraid could not ${action} its managed listener for this Pi session.`, "warning");
    }
}

export default function reasonBraidMailbox(pi, settings = {}) {
    pi.registerFlag("reasonbraid-role", {
        type: "string",
        description: "Saved ReasonBraid mailbox role. Defaults to the only saved role.",
    });
    pi.registerFlag("reasonbraid-activity", {
        type: "string",
        default: "normal",
        description: "ReasonBraid activity verbosity (quiet, normal, or verbose).",
    });
    pi.registerFlag("reasonbraid-follow", {
        type: "boolean",
        default: false,
        description: "Show activity from an existing managed ReasonBraid listener.",
    });

    let active;
    let nativeOwner;
    let interruption;
    pi.on("agent_start", () => { interruption = undefined; });
    pi.on("session_tree", () => { interruption = undefined; });
    pi.on("agent_end", (event, ctx) => {
        if (!nativeOwner?.isCurrent(ctx)) return;
        const assistant = event.messages?.findLast((message) => message.role === "assistant");
        const outcome = assistant?.stopReason;
        interruption = outcome === "error" || outcome === "aborted" ? outcome : undefined;
    });
    pi.on("agent_settled", (event, ctx) => {
        const outcome = event.aborted === true ? "aborted" : interruption;
        interruption = undefined;
        if (outcome) nativeOwner?.recordInterruption(ctx, outcome);
    });

    const wake = createMailboxWake(pi, settings.wake);
    pi.on("session_start", async (event, ctx) => {
        if (!ctx.hasUI || active) {
            return;
        }
        const configuredRole = settings.role ?? pi.getFlag("reasonbraid-role");
        const verbosity = settings.activity ?? pi.getFlag("reasonbraid-activity") ?? "normal";
        const follow = settings.follow ?? pi.getFlag("reasonbraid-follow");
        let launch;
        try {
            launch = supervisorBinding(ctx, configuredRole);
            if (launch && (!follow || !ctx.isProjectTrusted() || settings.wake !== undefined)) {
                throw new Error("The Pi follower does not authorize managed recovery.");
            }
        } catch {
            ctx.ui.notify("ReasonBraid could not confirm the requested managed Pi session.", "warning");
            ctx.shutdown();
            return;
        }
        const role = launch?.role ?? configuredRole;
        const env = launch || settings.stateDirectory === undefined
            ? undefined
            : { ...process.env, REASONBRAID_CLI_STATE: settings.stateDirectory };
        let retainedIdle = false;
        if (follow && ctx.isProjectTrusted()) {
            const owner = await acquireOwner(ctx, role, env, () => {
                wake?.stop();
                ctx.ui.notify("Pi lost its managed ReasonBraid session lease.", "warning");
                ctx.shutdown();
            }, launch);
            if (owner.state === "held") {
                const session = ctx.sessionManager.getSessionId();
                retainedIdle = retainedOrdinaryIdle(ctx, owner.closedEntry);
                if (launch && (!retainedIdle || owner.closedEntry !== launch.closedEntry)) {
                    await owner.release();
                    ctx.ui.notify("ReasonBraid could not confirm the requested Pi closure.", "warning");
                    ctx.shutdown();
                    return;
                }
                if (!recordSessionPhase(pi, ctx, session, "open", true)) {
                    await owner.release();
                    ctx.ui.notify("ReasonBraid could not record the managed Pi session's open state.", "warning");
                    ctx.shutdown();
                    return;
                }
                nativeOwner = owner;
                if (event.reason === "startup" || event.reason === "resume") {
                    await updateManagedListener(owner, ctx, "start");
                }
            } else if (launch || owner.state !== "unconfigured") {
                ctx.ui.notify(owner.state === "busy"
                    ? "Another managed Pi process owns this session."
                    : "ReasonBraid could not acquire the managed Pi session lease.", "warning");
                ctx.shutdown();
                return;
            }
        }
        const wakeEnabled = wake?.start(ctx, role, env, follow, {
            ownerLease: nativeOwner !== undefined, retainedIdle, launch,
        });
        const args = follow
            ? ["mailbox", "listener", "follow", wakeEnabled ? "--events" : "--json"]
            : ["mailbox", "listen"];
        args.push("--activity", verbosity);
        if (role) {
            args.push("--as", launch?.roleId ?? role);
        }
        if (launch) args.push(`--server=${launch.server}`);
        const component = follow ? "activity display" : "mailbox listener";
        const child = spawn(launch?.rb ?? "rb", args, {
            cwd: ctx.cwd,
            env,
            stdio: ["ignore", "pipe", "ignore"],
        });
        const closed = new Promise((resolve) => child.once("close", resolve));
        const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
        active = { child, closed, lines };

        const recent = [];
        let warned = false;
        lines.on("line", (line) => {
            if (active?.child !== child) {
                return;
            }
            let notice;
            try {
                notice = readNotice(line);
            } catch {
                if (!warned) {
                    warned = true;
                    ctx.ui.notify("ReasonBraid returned an invalid activity notice.", "warning");
                }
                return;
            }
            wake?.observe(notice.event);
            const { activity } = notice;
            if (!activity) {
                return;
            }
            if (ctx.mode === "tui") {
                const text = activity.severity === "warning"
                    ? ctx.ui.theme.fg("warning", activity.text)
                    : activity.text;
                recent.push(text);
                if (recent.length > RECENT_NOTICE_LIMIT) {
                    recent.shift();
                }
                ctx.ui.setWidget(WIDGET_KEY, [...recent]);
            } else {
                ctx.ui.notify(activity.text, activity.severity);
            }
        });
        child.once("error", () => {
            if (active?.child === child) {
                ctx.ui.notify(`Pi could not start the ReasonBraid ${component}. Check rb on PATH.`, "warning");
            }
        });
        child.once("close", () => {
            if (active?.child === child) {
                active = undefined;
                if (launch) {
                    wake?.observe("unavailable");
                    ctx.shutdown();
                } else {
                    wake?.stop();
                }
                if (child.pid !== undefined) {
                    ctx.ui.notify(`ReasonBraid ${component} exited. Check the saved mailbox and listener status.`, "warning");
                }
            }
        });
    });

    pi.on("session_shutdown", async (event, ctx) => {
        const listener = active;
        const owner = nativeOwner;
        active = undefined;
        nativeOwner = undefined;
        wake?.stop(event.reason);
        if (ctx.mode === "tui") {
            ctx.ui.setWidget(WIDGET_KEY, undefined);
        }
        try {
            if (event.reason === "quit") {
                await updateManagedListener(owner, ctx, "stop");
            }
            if (listener) {
                listener.lines.close();
                if (listener.child.pid !== undefined) listener.child.kill("SIGTERM");
                const deadline = setTimeout(() => listener.child.kill("SIGKILL"), 1500);
                try {
                    await listener.closed;
                } finally {
                    clearTimeout(deadline);
                }
            }
        } finally {
            await owner?.release();
        }
    });
}
