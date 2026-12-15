import { execFileSync } from "node:child_process";
import { fstatSync, realpathSync, statSync, writeSync } from "node:fs";
import { isAbsolute, resolve } from "node:path";
import { enableBrowserLifecycle } from "./browser-lifecycle.mjs";
import { listenerLifecycle } from "./lifecycle.mjs";
import { watchMailbox } from "./listener.mjs";
import { enableWebLifecycle } from "./web-lifecycle.mjs";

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

function requirePrivateProfile(binding) {
    const home = process.env.DSH_HOME;
    const physical = home && realpathSync(home);
    const profile = physical && statSync(physical);
    if (!profile || !physical.startsWith(`${binding.root}/`) || !profile.isDirectory()
        || profile.dev !== statSync(binding.root).dev || profile.uid !== process.getuid()
        || (profile.mode & 0o077) !== 0 || workspaceRoot(physical) !== binding.root) {
        throw new Error("Use a private worktree DSH profile for automatic mailbox wake.");
    }
}

function supervisorBinding(binding, config, recover) {
    const raw = process.env.REASONBRAID_DSH_SUPERVISOR_BINDING;
    if (raw === undefined) return;
    const enrolled = JSON.parse(raw);
    if (!recover || enrolled?.role !== binding.role || enrolled.session !== binding.session
        || enrolled.cwd !== binding.cwd || !relativePath(config.grant) || enrolled.grant !== config.grant
        || !name(enrolled.roleId) || !name(enrolled.server)
        || typeof enrolled.rb !== "string" || !isAbsolute(enrolled.rb)
        || (enrolled.interactive !== undefined && typeof enrolled.interactive !== "boolean")) {
        throw new Error("The DSH overlay does not match the enrolled supervisor binding.");
    }
    return enrolled;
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
    const recover = config.managedRecovery ?? false;
    if (typeof recover !== "boolean") throw new Error("The DSH managedRecovery setting must be a boolean.");
    const supervisor = supervisorBinding(binding, config, recover);
    if (recover || config.grant !== undefined) requirePrivateProfile(binding);
    const logger = ctx.logger("reasonbraid-mailbox");
    const nativeEvents = supervisor ? Number(process.env.REASONBRAID_DSH_ACP_EVENTS_FD) : NaN;
    if (supervisor) delete process.env.REASONBRAID_DSH_ACP_EVENTS_FD;
    const canReport = Number.isSafeInteger(nativeEvents) && nativeEvents >= 3;
    const reportToOwner = supervisor?.interactive && canReport;
    const reportFromFrontend = !recover && relativePath(config.grant);
    let owner;
    let managedOwner;
    let opening = false;
    let approvals = 0;
    let admissionRevision = 0;
    let ordinaryIdle = false;
    let turn;
    let wake;
    let pairingReported = false;

    function reportPairingReady() {
        if (pairingReported || !canReport || supervisor.interactive) return;
        try {
            if (!fstatSync(nativeEvents).isSocket()) return;
            writeSync(nativeEvents, JSON.stringify({
                event: "pairing_ready", role_id: supervisor.roleId, session: binding.session,
            }));
            pairingReported = true;
        } catch {
            logger.warn("ReasonBraid could not confirm the DSH mailbox pairing.");
        }
    }

    function reportNativeInterruption({ turn, reason }) {
        if ((!reportToOwner && !reportFromFrontend) || !Number.isSafeInteger(turn) || turn < 1) return;
        let outcome;
        if (reason.kind === "aborted") outcome = "aborted";
        if (reason.kind === "error") {
            if (reason.error?.code === "CONTENT_REFUSED") outcome = "content_refused";
            if (reason.error?.code === "INVALID_REQUEST") outcome = "invalid_request";
        }
        if (!outcome) return;
        const event = JSON.stringify({ session: binding.session, turn, outcome });
        try {
            if (reportToOwner) {
                if (fstatSync(nativeEvents).isSocket()) writeSync(nativeEvents, event);
            } else {
                execFileSync("rb", ["mailbox", "listener", "dsh-frontend-event", "--as", binding.role,
                    "--grant", config.grant, "--owner-pid", String(process.pid)], {
                    cwd: binding.cwd, input: event, timeout: 3000, stdio: ["pipe", "ignore", "ignore"],
                });
            }
        } catch {
            logger.warn("ReasonBraid could not report the DSH terminal interruption.");
        }
    }

    function matchesAgent(agent) {
        return agent?.id === binding.session && agent.session.id === binding.session
            && agent.session.header.cwd === binding.cwd && agent.session.header.origin !== "subagent";
    }

    function attach(agent, source) {
        if (!matchesAgent(agent) || agent === owner) return;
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
        if (managedOwner?.agent === agent) managedOwner = undefined;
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
            reportNativeInterruption(event.data);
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
        async reopen(role, session) {
            if (!recover || role !== binding.role || session !== binding.session) return "unpaired";
            if (ctx.agents.get(session)) return "owned";
            if (opening || managedOwner) return "pending";

            opening = true;
            let refusal = "unavailable";
            const revision = admissionRevision;
            try {
                managedOwner = await ctx.agents.resume({
                    resumeSessionId: session,
                    async setup(_agentCtx, agent) {
                        if (!matchesAgent(agent)) {
                            refusal = "unpaired";
                            throw new Error("The saved DSH session no longer matches the pairing.");
                        }
                        if (!await retainedOrdinaryIdle(ctx, agent.session)
                            || agent.inbox.nextTurn.length || agent.inbox.nextStep.length) {
                            refusal = "held";
                            throw new Error("The saved DSH session is waiting on native work.");
                        }
                    },
                });
                if (owner === managedOwner.agent && revision === admissionRevision) ordinaryIdle = true;
                return "opened";
            } catch {
                return refusal;
            } finally {
                opening = false;
            }
        },
        async release(role, session) {
            if (!managedOwner || managedOwner.agent !== owner) return "unpaired";
            const phase = state(role, session);
            if (phase === "unpaired" || phase === "busy" || phase === "approval") return phase;
            if (wake && (!wake.outcome || wake.outcome === "completed")) return "receipt_pending";
            await managedOwner.dispose();
            return "released";
        },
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
        watchMailbox(ctx, binding, service, config.grant, recover && !supervisor?.interactive, supervisor,
            reportPairingReady);
        if (!recover) {
            const lifecycleOwner = {
                current: () => owner === ctx.agents.get(binding.session) ? owner : undefined,
                phase: () => state(binding.role, binding.session),
            };
            const changeListener = listenerLifecycle(binding, lifecycleOwner);
            enableWebLifecycle(ctx, lifecycleOwner, changeListener);
            enableBrowserLifecycle(ctx, binding, changeListener);
        }
    }
}
