import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { createMailboxWake } from "./wake.mjs";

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

    const wake = createMailboxWake(pi, settings.wake);
    let active;
    pi.on("session_start", (_event, ctx) => {
        if (!ctx.hasUI || active) {
            return;
        }
        const role = settings.role ?? pi.getFlag("reasonbraid-role");
        const verbosity = settings.activity ?? pi.getFlag("reasonbraid-activity") ?? "normal";
        const follow = settings.follow ?? pi.getFlag("reasonbraid-follow");
        const env = settings.stateDirectory === undefined
            ? undefined
            : { ...process.env, REASONBRAID_CLI_STATE: settings.stateDirectory };
        const wakeEnabled = wake?.start(ctx, role, env, follow);
        const args = follow
            ? ["mailbox", "listener", "follow", wakeEnabled ? "--events" : "--json"]
            : ["mailbox", "listen"];
        args.push("--activity", verbosity);
        if (role) {
            args.push("--as", role);
        }
        const component = follow ? "activity display" : "mailbox listener";
        const child = spawn("rb", args, {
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
                wake?.stop();
                if (child.pid !== undefined) {
                    ctx.ui.notify(`ReasonBraid ${component} exited. Check the saved mailbox and listener status.`, "warning");
                }
            }
        });
    });

    pi.on("session_shutdown", async (event, ctx) => {
        const listener = active;
        active = undefined;
        wake?.stop(event.reason);
        if (ctx.mode === "tui") {
            ctx.ui.setWidget(WIDGET_KEY, undefined);
        }
        if (!listener) {
            return;
        }
        listener.lines.close();
        if (listener.child.pid !== undefined) {
            listener.child.kill("SIGTERM");
        }
        const deadline = setTimeout(() => listener.child.kill("SIGKILL"), 1500);
        try {
            await listener.closed;
        } finally {
            clearTimeout(deadline);
        }
    });
}
