import { execFileSync } from "node:child_process";
import { realpathSync, statSync } from "node:fs";
import { resolve } from "node:path";

export const inject = ["agents"];

const INBOX_CHECK =
    "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";
const RECEIPT_ID = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;

function name(value) {
    return typeof value === "string" && value.length > 0 && value.length <= 256
        && value === value.trim() && !/\p{Cc}/u.test(value);
}

function workspaceRoot(cwd) {
    const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")));
    return realpathSync(execFileSync("git", ["rev-parse", "--show-toplevel"], {
        cwd, env, encoding: "utf8", timeout: 3000, maxBuffer: 4096,
    }).trimEnd());
}

function pairing(config) {
    const { role, session, workspace = "." } = config ?? {};
    if (!name(role) || !name(session) || !name(workspace) || (workspace !== "."
        && workspace.split("/").some((part) => !part || [".", "..", ".git"].includes(part) || part.includes("\\")))) {
        throw new Error("Supply the exact saved role, DSH session and worktree-relative directory.");
    }
    const root = workspaceRoot(process.cwd());
    const cwd = resolve(root, workspace);
    const metadata = statSync(cwd);
    if (!metadata.isDirectory() || realpathSync(cwd) !== cwd
        || metadata.dev !== statSync(root).dev || workspaceRoot(cwd) !== root) {
        throw new Error("The DSH mailbox pairing must use this worktree's physical directory.");
    }
    return { role, session, cwd };
}

export function apply(ctx, config) {
    const binding = pairing(config);
    let owner;
    let approvals = 0;
    let ordinaryIdle = false;

    function attach(agent, source) {
        if (agent?.id !== binding.session || agent.session.id !== binding.session
            || agent.session.header.cwd !== binding.cwd || agent.session.header.origin === "subagent"
            || agent === owner) {
            return;
        }
        owner = agent;
        approvals = 0;
        ordinaryIdle = source === "startup" && !agent.session.header.isSeeded;
    }

    function state(role, session) {
        if (!owner || role !== binding.role || session !== binding.session
            || ctx.agents.get(binding.session) !== owner) {
            return "unpaired";
        }
        if (approvals > 0) return "approval";
        if (owner.status !== "idle" || owner.inbox.nextTurn.length || owner.inbox.nextStep.length) return "busy";
        return ordinaryIdle ? "idle" : "held";
    }

    ctx.on("agent/created", ({ agent, source }) => {
        attach(agent, source);
    });
    ctx.on("agent/disposed", ({ agent }) => {
        if (owner === agent) owner = undefined;
    });
    ctx.on("session/event", (session, event) => {
        if (session !== owner?.session) return;
        switch (event.type) {
        case "turn/start":
            ordinaryIdle = false;
            break;
        case "turn/end":
            approvals = 0;
            ordinaryIdle = event.data.reason.kind === "completed";
            break;
        case "approval/asked":
            approvals += 1;
            break;
        case "approval/decided":
            approvals = Math.max(0, approvals - 1);
            break;
        }
    });
    attach(ctx.agents.get(binding.session));

    ctx.provide("reasonbraidMailboxPairing", Object.freeze({
        state,
        submit(role, session, receipt) {
            if (typeof receipt !== "string" || !RECEIPT_ID.test(receipt)) return "invalid_receipt";
            const phase = state(role, session);
            if (phase !== "idle") return phase;
            ordinaryIdle = false;
            owner.followup({
                id: receipt,
                role: "user",
                source: { kind: "reasonbraid-mailbox" },
                content: [{ type: "text", text: `${INBOX_CHECK}\n\nReasonBraid wake reference ${receipt}.` }],
            });
            return "submitted";
        },
    }));
}
