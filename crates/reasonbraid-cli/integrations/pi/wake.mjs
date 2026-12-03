import { execFile } from "node:child_process";
import { promisify } from "node:util";

const exec = promisify(execFile);
const WAKE_TYPE = "reasonbraid-inbox-check";
const INBOX_CHECK =
    "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";

function listOfStrings(value) {
    return Array.isArray(value) && value.length > 0
        && value.every((item) => typeof item === "string" && item.trim().length > 0);
}

function parseGrant(grant, ctx, role) {
    const since = typeof grant.since === "string" ? Date.parse(grant.since) : NaN;
    const expiresAt = typeof grant.expiresAt === "string" ? Date.parse(grant.expiresAt) : NaN;
    if (!ctx.isProjectTrusted() || typeof role !== "string" || grant.role !== role
        || grant.session !== ctx.sessionManager.getSessionId()
        || !listOfStrings(grant.senders) || !listOfStrings(grant.kinds)
        || !(Number.isFinite(since) && Number.isFinite(expiresAt) && since < expiresAt)) {
        return;
    }
    return { ...grant, since, expiresAt };
}

async function mailboxWake(session, args) {
    const { stdout } = await exec("rb", ["mailbox", "wake", "--as", session.grant.role, ...args], {
        cwd: session.ctx.cwd,
        env: session.env,
        signal: session.abort.signal,
        timeout: 10000,
        maxBuffer: 128 * 1024,
    });
    return JSON.parse(stdout);
}

const receiptArgs = (session) => ["receipt", "--session", session.grant.session];

export function createMailboxWake(pi, grant) {
    if (!grant || grant.enabled === false) {
        return;
    }
    let active;

    function mayRequest(session) {
        const now = Date.now();
        return active === session && session.online && session.ordinaryIdle && !session.uiBlocked
            && !session.receipt && now >= session.grant.since && now < session.grant.expiresAt
            && session.ctx.sessionManager.getSessionId() === session.grant.session
            && session.ctx.isIdle() && !session.ctx.hasPendingMessages();
    }

    async function check(session) {
        if (session.checking || !session.dirty || !mayRequest(session)) {
            return;
        }
        session.checking = true;
        session.dirty = false;
        try {
            const args = ["candidates", "--since", new Date(session.grant.since).toISOString(),
                "--limit", "200"];
            for (const sender of session.grant.senders) {
                args.push("--sender", sender);
            }
            for (const kind of session.grant.kinds) {
                args.push("--kind", kind);
            }
            const cursors = new Set();
            let after;
            do {
                if (!mayRequest(session)) {
                    session.dirty = true;
                    return;
                }
                const page = await mailboxWake(session, after ? [...args, "--after", after] : args);
                for (const message of page.message_ids) {
                    if (!mayRequest(session)) {
                        session.dirty = true;
                        return;
                    }
                    const result = await mailboxWake(session, [...receiptArgs(session), "reserve", message]);
                    if (result.status === "settled") {
                        continue;
                    }
                    if (result.status !== "reserved") {
                        return;
                    }
                    if (!mayRequest(session)) {
                        if (active === session) {
                            session.receipt = result.receipt.id;
                            session.ctx.ui.notify(
                                "ReasonBraid kept a pending wake receipt after Pi's state changed.",
                                "warning",
                            );
                        }
                        return;
                    }
                    session.receipt = result.receipt.id;
                    await pi.sendMessage({
                        customType: WAKE_TYPE,
                        content: INBOX_CHECK,
                        display: true,
                        details: { receipt: session.receipt },
                    }, { triggerTurn: true });
                    return;
                }
                after = page.next;
                if (after && cursors.has(after)) {
                    throw new Error("Repeated mailbox cursor");
                }
                cursors.add(after);
            } while (after);
        } catch {
            if (active === session) {
                session.ctx.ui.notify("ReasonBraid could not finish checking a mailbox wake.", "warning");
            }
        } finally {
            session.checking = false;
            if (session.dirty && mayRequest(session)) {
                void check(session);
            }
        }
    }

    pi.on("before_agent_start", (event) => {
        if (active) {
            active.startedReceipt = event.messageType === "custom" && event.message?.customType === WAKE_TYPE
                && event.message.details?.receipt === active.receipt;
        }
    });
    pi.on("agent_start", () => {
        if (active) {
            active.ordinaryIdle = false;
            active.turnCompleted = false;
        }
    });
    pi.on("turn_end", (event) => {
        if (active) {
            active.turnCompleted = event.outcome === "completed" && event.message.stopReason === "stop";
        }
    });
    pi.on("agent_settled", async (event) => {
        const session = active;
        if (!session) {
            return;
        }
        session.ordinaryIdle = !event.aborted && session.turnCompleted;
        if (session.ordinaryIdle && session.startedReceipt && session.receipt) {
            try {
                await mailboxWake(session, [...receiptArgs(session), "settle", session.receipt]);
                session.receipt = undefined;
            } catch {
                if (active === session) {
                    session.ctx.ui.notify("ReasonBraid could not settle the mailbox wake receipt.", "warning");
                }
            }
        }
        void check(session);
    });
    pi.on("ui_prompt_start", () => {
        if (active) {
            active.uiBlocked = true;
        }
    });
    pi.on("ui_prompt_end", () => {
        if (active) {
            active.uiBlocked = false;
            void check(active);
        }
    });

    return {
        start(ctx, role, env) {
            const parsed = parseGrant(grant, ctx, role);
            if (!parsed) {
                ctx.ui.notify(
                    "ReasonBraid mailbox wake needs a trusted grant for this exact role and Pi session.",
                    "warning",
                );
                return false;
            }
            active = {
                ctx,
                env,
                grant: parsed,
                abort: new AbortController(),
                online: false,
                ordinaryIdle: false,
                turnCompleted: false,
                uiBlocked: false,
                dirty: false,
                checking: false,
            };
            return true;
        },
        observe(event) {
            if (!active) {
                return;
            }
            if (event === "disconnected" || event === "unavailable") {
                active.online = false;
            } else if (event === "ready" || event === "mailbox_changed") {
                active.online = true;
                active.dirty = true;
                void check(active);
            }
        },
        stop() {
            const session = active;
            active = undefined;
            session?.abort.abort();
        },
    };
}
