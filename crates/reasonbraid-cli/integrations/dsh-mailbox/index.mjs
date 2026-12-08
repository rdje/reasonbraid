import { execFileSync } from "node:child_process";
import { realpathSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { watchMailbox } from "./listener.mjs";

export const inject = ["agents", "sessions", "sessionPersistence"];

const INBOX_CHECK =
    "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";
const RECEIPT_ID = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;

function name(value) {
    return typeof value === "string" && value.length > 0 && value.length <= 256
        && value === value.trim() && !/\p{Cc}/u.test(value);
}

function relativePath(value) {
    return name(value) && value.split("/").every((part) =>
        part && ![".", "..", ".git"].includes(part) && !part.includes("\\"));
}

function workspaceRoot(cwd) {
    const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")));
    return realpathSync(execFileSync("git", ["rev-parse", "--show-toplevel"], {
        cwd, env, encoding: "utf8", timeout: 3000, maxBuffer: 4096,
    }).trimEnd());
}

function pairing(config) {
    const { role, session, workspace = "." } = config ?? {};
    if (!name(role) || !name(session) || (workspace !== "." && !relativePath(workspace))) {
        throw new Error("Supply the exact saved role, DSH session and worktree-relative directory.");
    }
    const root = workspaceRoot(process.cwd());
    const cwd = resolve(root, workspace);
    const metadata = statSync(cwd);
    if (!metadata.isDirectory() || realpathSync(cwd) !== cwd
        || metadata.dev !== statSync(root).dev || workspaceRoot(cwd) !== root) {
        throw new Error("The DSH mailbox pairing must use this worktree's physical directory.");
    }
    return { role, session, cwd, root };
}

async function* retainedEvents(ctx, session) {
    let end = session.seq;
    await ctx.sessions.flush(session);
    const log = await ctx.sessionPersistence.open(session.id, "read");
    try {
        const inherited = log.inheritedEventCount;
        while (end > inherited) {
            const start = Math.max(inherited, end - 64);
            const { events } = await log.read(start, end - start);
            if (events.length !== end - start) throw new Error("DSH did not return the full durable event range.");
            for (let index = events.length - 1; index >= 0; index -= 1) {
                yield events[index];
            }
            end = start;
        }
    } finally {
        await log.close();
    }
}

async function retainedOrdinaryIdle(ctx, session) {
    for await (const event of retainedEvents(ctx, session)) {
        if (event.type === "turn/end") return event.data.reason.kind === "completed";
        if (event.type === "turn/start" || event.type === "approval/asked") return false;
    }
    return false;
}

async function retainedWakeCompleted(ctx, session, receipt) {
    let end;
    let matched = false;
    for await (const event of retainedEvents(ctx, session)) {
        switch (event.type) {
        case "turn/end":
            if (matched) return false;
            end = event.data;
            break;
        case "user/message":
            if (event.data.id === receipt && event.data.source?.kind === "reasonbraid-mailbox") {
                if (end?.reason.kind !== "completed") return false;
                matched = true;
            }
            break;
        case "turn/start":
            if (matched) return end.turn === event.data.turn;
            end = undefined;
            break;
        }
    }
    return false;
}

export function apply(ctx, config) {
    const binding = pairing(config);
    const logger = ctx.logger("reasonbraid-mailbox");
    let owner;
    let approvals = 0;
    let admissionRevision = 0;
    let ordinaryIdle = false;
    let turn;
    let wake;

    function attach(agent, source) {
        if (agent?.id !== binding.session || agent.session.id !== binding.session
            || agent.session.header.cwd !== binding.cwd || agent.session.header.origin === "subagent"
            || agent === owner) {
            return;
        }
        owner = agent;
        approvals = 0;
        ordinaryIdle = source === "startup" && !agent.session.header.isSeeded;
        turn = undefined;
        wake = undefined;
        if (!ordinaryIdle) {
            const revision = admissionRevision;
            void retainedOrdinaryIdle(ctx, agent.session).then((idle) => {
                if (owner === agent && revision === admissionRevision && idle) ordinaryIdle = true;
            }).catch(() => {
                if (owner === agent && revision === admissionRevision) {
                    logger.warn("ReasonBraid could not confirm the retained DSH session's idle state.");
                }
            });
        }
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
            admissionRevision += 1;
            ordinaryIdle = false;
            turn = event.data.turn;
            break;
        case "user/message":
            if (wake && event.data.id === wake.receipt && event.data.source?.kind === "reasonbraid-mailbox") {
                wake.turn = turn;
            }
            break;
        case "turn/end":
            admissionRevision += 1;
            approvals = 0;
            ordinaryIdle = event.data.reason.kind === "completed";
            if (wake && wake.turn === event.data.turn) wake.outcome = event.data.reason.kind;
            turn = undefined;
            break;
        case "approval/asked":
            admissionRevision += 1;
            approvals += 1;
            break;
        case "approval/decided":
            admissionRevision += 1;
            approvals = Math.max(0, approvals - 1);
            break;
        }
    });
    attach(ctx.agents.get(binding.session));

    const service = Object.freeze({
        state,
        submit(role, session, receipt) {
            if (typeof receipt !== "string" || !RECEIPT_ID.test(receipt)) return "invalid_receipt";
            const phase = state(role, session);
            if (phase !== "idle") return phase;
            if (wake) return "receipt_pending";
            ordinaryIdle = false;
            wake = { receipt };
            owner.followup({
                id: receipt,
                role: "user",
                source: { kind: "reasonbraid-mailbox" },
                content: [{ type: "text", text: `${INBOX_CHECK}\n\nReasonBraid wake reference ${receipt}.` }],
            });
            return "submitted";
        },
        async outcome(role, session, receipt) {
            const phase = state(role, session);
            if (phase === "unpaired" || typeof receipt !== "string" || !RECEIPT_ID.test(receipt)
                || (wake && wake.receipt !== receipt)) return "unconfirmed";
            if (phase === "busy" || phase === "approval") return "pending";
            if (!wake) {
                const agent = owner;
                const completed = await retainedWakeCompleted(ctx, agent.session, receipt);
                if (!completed || owner !== agent || wake || state(role, session) === "unpaired") return "unconfirmed";
                wake = { receipt, outcome: "completed", durable: true };
            }
            if (wake.outcome !== "completed") return "unconfirmed";
            if (wake.durable) return "completed";

            const recorded = wake;
            await ctx.sessions.flush(owner.session);
            if (wake !== recorded || state(role, session) === "unpaired") return "unconfirmed";
            recorded.durable = true;
            return "completed";
        },
        confirmSettlement(role, session, receipt) {
            if (state(role, session) === "unpaired" || !wake || wake.receipt !== receipt || !wake.durable) {
                return "unconfirmed";
            }
            wake = undefined;
            return "settled";
        },
    });
    ctx.provide("reasonbraidMailboxPairing", service);
    if (config.grant !== undefined) {
        if (!relativePath(config.grant)) throw new Error("Supply a worktree-relative DSH wake grant path.");
        if (!process.env.DSH_HOME || workspaceRoot(process.env.DSH_HOME) !== binding.root) {
            throw new Error("Use a private worktree DSH profile for automatic mailbox wake.");
        }
        watchMailbox(ctx, binding, service, config.grant);
    }
}
