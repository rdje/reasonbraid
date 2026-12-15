import { execFile, execFileSync } from "node:child_process";
import { realpathSync, statSync } from "node:fs";
import { dirname, isAbsolute, relative, sep } from "node:path";
import { promisify } from "node:util";

const exec = promisify(execFile);
const WAKE_TYPE = "reasonbraid-inbox-check";
const SESSION_PHASE = "reasonbraid-mailbox-session-phase";
const MANAGED_START_WAIT_MS = 30000;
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
    return { role, session: grant.session, senders: grant.senders, kinds: grant.kinds, since, expiresAt };
}

async function mailboxWake(session, args) {
    const actor = session.launch?.roleId ?? session.role;
    const roleArgs = actor === undefined ? [] : ["--as", actor];
    const serverArgs = session.launch ? [`--server=${session.launch.server}`] : [];
    const { stdout } = await exec(session.launch?.rb ?? "rb", ["mailbox", "wake", ...roleArgs, ...args, ...serverArgs], {
        cwd: session.ctx.cwd,
        env: session.env,
        signal: session.abort.signal,
        timeout: 10000,
        maxBuffer: 128 * 1024,
    });
    return JSON.parse(stdout);
}

const receiptArgs = (session) => ["receipt", "--session", session.id];

function activeGrant(grant) {
    const now = Date.now();
    return grant && now >= grant.since && now < grant.expiresAt;
}

async function currentGrant(session) {
    if (session.inlineGrant) {
        return session.inlineGrant;
    }
    try {
        const grant = await mailboxWake(session, ["pi-grant", "--session", session.id]);
        return grant && parseGrant(grant, session.ctx, session.role ?? grant.role);
    } catch {
        // An older CLI or a missing host profile leaves the display usable.
        return undefined;
    }
}

export function retainedOrdinaryIdle(ctx, closedEntry) {
    if (typeof closedEntry !== "string") return false;
    const current = ctx.sessionManager.getLeafEntry();
    return current?.id === closedEntry && current.type === "custom" && current.customType === SESSION_PHASE
        && current.data?.version === 1 && current.data.session === ctx.sessionManager.getSessionId()
        && current.data.phase === "closed_idle" && current.data.ownerLease === true;
}

export function recordSessionPhase(pi, ctx, id, phase, ownerLease = false) {
    if (!ctx.isProjectTrusted() || ctx.sessionManager.getSessionId() !== id) {
        return false;
    }
    const file = ctx.sessionManager.getSessionFile();
    if (!file || !isAbsolute(file)) return false;
    try {
        const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")));
        const git = (cwd, args) => execFileSync("git", args, {
            cwd, env, encoding: "utf8", timeout: 3000, maxBuffer: 4096, stdio: ["ignore", "pipe", "ignore"],
        }).trimEnd();
        const root = git(ctx.cwd, ["rev-parse", "--show-toplevel"]);
        const path = relative(root, file);
        if (!path || isAbsolute(path) || path.split(sep).some((part) => part === ".." || part === ".git")
            || realpathSync(file) !== file) {
            return false;
        }
        const metadata = statSync(file);
        if (!metadata.isFile()
            || metadata.uid !== process.getuid() || metadata.dev !== statSync(root).dev
            || git(dirname(file), ["rev-parse", "--show-toplevel"]) !== root) {
            return false;
        }
        git(root, ["check-ignore", "-q", "--", path]);
        const data = { version: 1, session: id, phase };
        if (ownerLease) data.ownerLease = true;
        pi.appendEntry(SESSION_PHASE, data);
        return true;
    } catch {
        // A missing, non-local or unavailable native session supplies no close evidence.
        return false;
    }
}

export function createMailboxWake(pi, inlineGrant) {
    if (inlineGrant !== undefined && (!inlineGrant || inlineGrant.enabled === false)) {
        return;
    }
    let active;

    function mayRequest(session, grant) {
        return active === session && !session.finishing && session.online && session.ordinaryIdle && !session.uiBlocked
            && !session.receipt && (!grant || activeGrant(grant))
            && session.ctx.sessionManager.getSessionId() === session.id
            && session.ctx.isIdle() && !session.ctx.hasPendingMessages();
    }

    function finishManaged(session) {
        if (active === session) {
            session.finishing = true;
            session.ctx.shutdown();
        }
    }

    async function check(session) {
        if (session.checking || !session.dirty || !mayRequest(session)) {
            return;
        }
        session.checking = true;
        session.dirty = false;
        let dispatched = false;
        try {
            const grant = await currentGrant(session);
            if (!activeGrant(grant)) {
                return;
            }
            if (!mayRequest(session)) {
                session.dirty = true;
                return;
            }
            session.role = grant.role;
            const args = ["candidates", "--since", new Date(grant.since).toISOString(),
                "--limit", "200"];
            for (const sender of grant.senders) {
                args.push("--sender", sender);
            }
            for (const kind of grant.kinds) {
                args.push("--kind", kind);
            }
            const cursors = new Set();
            let after;
            do {
                if (!mayRequest(session, grant)) {
                    session.dirty = true;
                    return;
                }
                const page = await mailboxWake(session, after ? [...args, "--after", after] : args);
                for (const message of page.message_ids) {
                    if (session.launch && message !== session.launch.messageId) continue;
                    if (!mayRequest(session, grant)) {
                        session.dirty = true;
                        return;
                    }
                    session.reserving = true;
                    const result = await mailboxWake(session, [...receiptArgs(session), "reserve", message]);
                    // Pending, busy and uncertain replies can all leave a durable reservation.
                    session.reserving = result.status !== "settled";
                    if (result.status === "settled") {
                        continue;
                    }
                    if (result.status !== "reserved") {
                        return;
                    }
                    if (!session.inlineGrant
                        && JSON.stringify(await currentGrant(session)) !== JSON.stringify(grant)) {
                        if (active === session) {
                            session.receipt = result.receipt.id;
                            session.reserving = false;
                            const released = await mailboxWake(session, [...receiptArgs(session), "release", session.receipt]);
                            if (released.status === "idle") {
                                session.receipt = undefined;
                            }
                        }
                        return;
                    }
                    if (!mayRequest(session, grant)) {
                        if (active === session) {
                            session.receipt = result.receipt.id;
                            session.reserving = false;
                            session.ctx.ui.notify(
                                "ReasonBraid kept a pending wake receipt after Pi's state changed.",
                                "warning",
                            );
                        }
                        return;
                    }
                    session.receipt = result.receipt.id;
                    session.reserving = false;
                    await pi.sendMessage({
                        customType: WAKE_TYPE,
                        content: `${INBOX_CHECK}\nRead the current inbox now, even when an earlier wake already checked it.\n`
                            + `Wake receipt: ${session.receipt}`,
                        display: true,
                        details: { receipt: session.receipt },
                    }, { triggerTurn: true });
                    dispatched = true;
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
            if (session.launch && !dispatched) {
                finishManaged(session);
            } else if (session.dirty && mayRequest(session)) {
                void check(session);
            }
        }
    }

    pi.on("before_agent_start", (event) => {
        if (active) {
            active.startedReceipt = event.messageType === "custom" && event.message?.customType === WAKE_TYPE
                && event.message.details?.receipt === active.receipt;
            if (active.startedReceipt) clearTimeout(active.startupDeadline);
        }
    });
    pi.on("agent_start", () => {
        if (active) {
            active.ordinaryIdle = false;
            active.turnCompleted = false;
        }
    });
    pi.on("session_tree", () => {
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
        if (session.launch && session.startedReceipt) {
            finishManaged(session);
            return;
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
        start(ctx, role, env, follow, { ownerLease = false, retainedIdle = false, launch } = {}) {
            if (inlineGrant === undefined && (!follow || !ctx.isProjectTrusted())) {
                return false;
            }
            const parsed = inlineGrant && parseGrant(inlineGrant, ctx, role);
            if (inlineGrant && !parsed) {
                ctx.ui.notify(
                    "ReasonBraid mailbox wake needs a trusted grant for this exact role and Pi session.",
                    "warning",
                );
                return false;
            }
            active = {
                ctx,
                env,
                role,
                id: ctx.sessionManager.getSessionId(),
                inlineGrant: parsed,
                ownerLease,
                launch,
                abort: new AbortController(),
                online: false,
                ordinaryIdle: ownerLease && retainedIdle && !parsed,
                turnCompleted: false,
                uiBlocked: false,
                dirty: false,
                checking: false,
                reserving: false,
                finishing: false,
            };
            const session = active;
            if (launch) {
                session.startupDeadline = setTimeout(() => finishManaged(session), MANAGED_START_WAIT_MS);
                session.startupDeadline.unref();
            }
            if (!parsed && !ownerLease) recordSessionPhase(pi, ctx, active.id, "open");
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
        stop(reason) {
            const session = active;
            active = undefined;
            clearTimeout(session?.startupDeadline);
            session?.abort.abort();
            if (reason === "quit" && session?.ordinaryIdle && !session.inlineGrant && !session.uiBlocked
                && !session.reserving && !session.receipt
                && session.ctx.isIdle() && !session.ctx.hasPendingMessages()) {
                recordSessionPhase(pi, session.ctx, session.id, "closed_idle", session.ownerLease);
            }
        },
    };
}
