const PLUGIN_FRAME = "The reasonbraid-mailbox plugin sent a message:\n";
const INBOX_CHECK =
    "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";

function nonemptyStrings(values) {
    return Array.isArray(values) && values.length > 0
        && values.every((value) => typeof value === "string" && value.trim().length > 0);
}

function relativePath(path) {
    return typeof path === "string" && path.split("/").every((part) =>
        part.length > 0 && part !== "." && part !== ".." && !part.includes("\\") && !/\p{Cc}/u.test(part));
}

async function readGrant(host, binding) {
    const raw = await host.read(`${binding.root}/${binding.path}`);
    const grant = JSON.parse(raw);
    const since = typeof grant?.since === "string" ? Date.parse(grant.since) : NaN;
    const expires = typeof grant?.expiresAt === "string" ? Date.parse(grant.expiresAt) : NaN;
    if (grant?.session !== binding.id || typeof grant.role !== "string" || !grant.role.trim()
        || (binding.role && grant.role !== binding.role)
        || !nonemptyStrings(grant.senders) || !nonemptyStrings(grant.kinds)
        || (grant.paused !== undefined && typeof grant.paused !== "boolean")
        || !Number.isFinite(since) || !Number.isFinite(expires) || since >= expires) {
        throw new Error("ReasonBraid wake needs a grant for this exact Claude Code session and role.");
    }
    return { ...grant, raw, since, expires };
}

async function isActive(host, grant) {
    const now = await host.now();
    return grant.paused !== true && grant.since <= now && now < grant.expires;
}

async function mailboxWake(host, session, args) {
    const argv = ["rb", "mailbox", "wake", "--as", session.role, ...args];
    const result = await host.run(argv, { cwd: session.root, sandbox: true });
    if (result.exitCode !== 0 || result.stdout.length > 128 * 1024) {
        throw new Error("ReasonBraid could not complete its mailbox wake check.");
    }
    return JSON.parse(result.stdout);
}

function receiptArgs(session, ...args) {
    return ["receipt", "--harness", "claude", "--session", session.id, ...args];
}

function isIdle(state, session) {
    return state.current === session && state.ordinaryIdle && session.online && state.status === "idle"
        && (!session.admission || session.admission.idle);
}

async function paired(host, session) {
    return await host.id() === session.id && await host.cwd() === session.cwd;
}

async function resolve(host, session, attempt, action, expectedStatus) {
    const result = await mailboxWake(host, session, receiptArgs(session, action, attempt.id));
    if (result.status !== expectedStatus) {
        throw new Error("ReasonBraid could not confirm the wake receipt outcome.");
    }
    if (session.pending === attempt) {
        session.pending = undefined;
    }
}

async function submit(host, state, session, grant, message) {
    const reservation = await mailboxWake(host, session, receiptArgs(session, "reserve", message));
    if (reservation.status === "settled") {
        return false;
    }
    if (reservation.status !== "reserved") {
        return true;
    }
    const id = reservation.receipt.id;
    const attempt = { id, grant: grant.raw, text: `${INBOX_CHECK}\n\nReasonBraid wake reference ${id}.` };
    session.pending = attempt;
    if (!await authorized(host, state, session, attempt) || !isIdle(state, session)) {
        session.dirty ||= !isIdle(state, session);
        await resolve(host, session, attempt, "release", "idle");
        return true;
    }

    attempt.submitted = true;
    const result = await host.submit({ text: attempt.text });
    if (result?.drop && !attempt.turn && session.pending === attempt) {
        // The native host confirmed it did not start this prompt.
        state.ordinaryIdle = false;
        session.dirty = true;
        await resolve(host, session, attempt, "release", "idle");
    }
    return true;
}

async function check(host, state, session) {
    if (!isIdle(state, session) || !session.dirty || session.pending || session.checking) {
        return;
    }
    session.checking = true;
    session.dirty = false;
    try {
        const grant = await readGrant(host, session);
        if (!await isActive(host, grant) || !await paired(host, session)) {
            return;
        }
        const args = ["candidates", "--since", new Date(grant.since).toISOString(), "--limit", "200"];
        for (const sender of grant.senders) args.push("--sender", sender);
        for (const kind of grant.kinds) args.push("--kind", kind);
        const cursors = new Set();
        let after;
        do {
            if (!isIdle(state, session)) {
                session.dirty = true;
                return;
            }
            const page = await mailboxWake(host, session, after ? [...args, "--after", after] : args);
            for (const message of page.message_ids) {
                if (!isIdle(state, session)) {
                    session.dirty = true;
                    return;
                }
                if (!await isActive(host, grant) || await submit(host, state, session, grant, message)) {
                    return;
                }
            }
            after = page.next;
            if (after && cursors.has(after)) throw new Error("Repeated mailbox cursor");
            cursors.add(after);
        } while (after);
    } catch {
        if (state.current === session) {
            host.log("ReasonBraid could not finish the wake check. Check the saved wake grant and receipt.");
        }
    } finally {
        session.checking = false;
        if (isIdle(state, session) && session.dirty && !session.pending) {
            void check(host, state, session);
        }
    }
}

async function authorized(host, state, session, attempt) {
    try {
        if (state.current !== session || !session.online || !await paired(host, session)) return false;
        const grant = await readGrant(host, session);
        return await isActive(host, grant) && state.current === session && session.online
            && session.pending === attempt && attempt.grant === grant.raw;
    } catch {
        return false;
    }
}

async function complete(host, state, session, event) {
    const attempt = session.pending;
    if (attempt?.turn && attempt.turn === event.turnId) {
        try {
            if (attempt.suppressed && event.reason === "answer") {
                await resolve(host, session, attempt, "release", "idle");
            } else {
                await resolve(host, session, attempt, "settle", "settled");
            }
            session.dirty = true;
        } catch {
            host.log("ReasonBraid kept the wake receipt pending. Check its local status.");
        }
    }
    void check(host, state, session);
}

async function openAdmission(host, session) {
    const profile = await host.managedProfile();
    const prefix = `${session.root}/`;
    if (typeof profile !== "string" || !profile.startsWith(prefix)
        || !relativePath(profile.slice(prefix.length))) return undefined;

    const result = await host.run(
        ["rb", "mailbox", "listener", "status", "--harness", "--as", session.role],
        { cwd: session.root, sandbox: true },
    );
    if (result.exitCode !== 0 || result.stdout.length > 128 * 1024) {
        throw new Error("ReasonBraid could not verify the Claude Code terminal owner.");
    }
    const owner = JSON.parse(result.stdout).claude_terminal;
    if (!owner) return undefined;
    if (owner.session_id !== session.id || !["launching", "running"].includes(owner.state)) {
        throw new Error("ReasonBraid could not verify this Claude Code session owner.");
    }

    const key = `mailbox-wake-admission:${JSON.stringify([session.role, session.id])}`;
    const launch = await host.managedLaunch();
    const phases = ["idle", "working", "held"];
    const record = async (value) => {
        const args = ["claude-admission", "--session", session.id, "--launch", launch];
        if (value) args.push("--phase", value);
        const { phase } = await mailboxWake(host, session, args);
        if ((phase !== null && !phases.includes(phase)) || (value && phase !== value)) {
            throw new Error("ReasonBraid could not confirm the stored Claude Code admission.");
        }
        return phase;
    };
    const initial = launch ? await record() ?? await host.readAdmission(key) : await host.readAdmission(key);
    const active = phases.includes(initial) ? initial : "held";
    if (launch) await record(active);

    let activeWrite = Promise.resolve();
    const admission = {
        idle: active === "idle",
        async write(value) {
            admission.idle = false;
            const write = activeWrite.catch(() => {}).then(async () => {
                if (!await paired(host, session)) {
                    throw new Error("ReasonBraid could not save admission for a changed Claude Code session.");
                }
                if (launch) await record(value);
                else await host.writeAdmission(key, value);
            });
            activeWrite = write;
            await write;
            if (activeWrite === write) admission.idle = value === "idle";
        },
    };
    return admission;
}

export function registerWake(on, state) {
    on("turn.start", (_context, event, next) => {
        const session = state.current;
        if (event.agentId === undefined) {
            state.ordinaryIdle = false;
            state.turn = { id: event.turnId, stopped: false };
            const attempt = session?.pending;
            // The native frame and local receipt tie this turn to our pending submission.
            if (attempt?.submitted && !attempt.turn && event.text.startsWith(`${PLUGIN_FRAME}${attempt.text}\n\n`)) {
                attempt.turn = event.turnId;
            }
        }
        return next(event);
    });
    on("turn.step", async function* (_context, event, next) {
        if (event.agentId === undefined && event.index === 0) {
            await state.opening?.catch(() => undefined);
            await state.current?.admission?.write("working");
        }
        const session = state.current;
        const attempt = session?.pending;
        if (event.agentId !== undefined || event.index !== 0 || attempt?.turn !== event.turnId
            || await authorized(session.host, state, session, attempt)) {
            return yield* next(event);
        }
        attempt.suppressed = true;
        const answer = "ReasonBraid skipped the inbox check because the wake grant changed or expired.";
        yield { kind: "text", index: 0, text: answer };
        yield { kind: "stop", stopReason: "end_turn", usage: null };
        return { turnId: event.turnId, index: event.index, answer, toolUses: [], stopReason: "end_turn", usage: null };
    });
    on("turn.complete", (_context, event, next) => {
        const session = state.current;
        if (event.agentId === undefined) {
            const exact = state.turn?.id === event.turnId;
            if (exact) {
                state.ordinaryIdle = event.reason === "answer" && !event.isAborted && !state.turn.stopped;
                state.turn = undefined;
            }
            if (session) {
                if (exact && session.admission) {
                    const phase = state.ordinaryIdle ? "idle" : "held";
                    return session.admission.write(phase).catch(() => {
                        session.host.log("ReasonBraid kept Claude Code wake held because it could not save admission.");
                    }).then(() => {
                        void complete(session.host, state, session, event);
                        return next(event);
                    });
                }
                void complete(session.host, state, session, event);
            }
        }
        return next(event);
    });
    on("session.state", (_context, event, next) => {
        state.status = event.status;
        if (state.current && event.status === "idle") void check(state.current.host, state, state.current);
        return next(event);
    });
    on("session.stop", async (_context, event, next) => {
        state.ordinaryIdle = false;
        if (state.turn) state.turn.stopped = true;
        await state.opening?.catch(() => undefined);
        await state.current?.admission?.write("held");
        return next(event);
    });
    on("session.end", (_context, event, next) => {
        state.current = undefined;
        return next(event);
    });

}

export async function startWake(host, state, options) {
    const cwd = await host.cwd();
    const root = await host.worktree(cwd);
    if (!root || !relativePath(options.wakeGrant)) {
        throw new Error("ReasonBraid needs a worktree-relative wake grant path.");
    }
    const binding = { cwd, root, id: await host.id(), role: options.role, path: options.wakeGrant };
    const grant = await readGrant(host, binding);
    const session = { ...binding, host, role: grant.role, online: false, dirty: false, checking: false };
    session.admission = await openAdmission(host, session);
    state.current = session;
    return {
        root: session.root,
        role: session.role,
        observe(event) {
            if (state.current !== session) return;
            if (event === "disconnected" || event === "unavailable") {
                session.online = false;
            } else if (event === "ready" || event === "mailbox_changed" || event === "unread_reminder") {
                session.online = true;
                session.dirty = true;
                void check(host, state, session);
            }
        },
    };
}
