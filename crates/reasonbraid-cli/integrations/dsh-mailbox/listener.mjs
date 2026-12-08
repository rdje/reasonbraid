import { execFile, spawn } from "node:child_process";
import { closeSync, constants, fstatSync, openSync, readSync, realpathSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";

const exec = promisify(execFile);
const KINDS = ["question", "bug_report", "feature_request", "reply", "other"];
const MAX_GRANT = 16 * 1024;

function readGrant(binding, path) {
    let fd;
    try {
        if (realpathSync(dirname(path)) !== dirname(path)) return;
        fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
        const info = fstatSync(fd);
        if (!info.isFile() || (info.mode & 0o077) !== 0 || info.uid !== process.getuid()
            || info.dev !== statSync(binding.root).dev) return;
        const bytes = Buffer.alloc(MAX_GRANT + 1);
        const count = readSync(fd, bytes, 0, bytes.length, 0);
        if (count > MAX_GRANT || count !== info.size) return;
        const raw = bytes.subarray(0, count).toString();
        const grant = JSON.parse(raw);
        const since = typeof grant.since === "string" ? Date.parse(grant.since) : NaN;
        const expires = typeof grant.expiresAt === "string" ? Date.parse(grant.expiresAt) : NaN;
        if (grant.role !== binding.role || grant.session !== binding.session || !(since < expires)
            || !Array.isArray(grant.senders) || !grant.senders.length
            || !grant.senders.every((sender) => typeof sender === "string" && sender.trim())
            || !Array.isArray(grant.kinds) || !grant.kinds.length || !grant.kinds.every((kind) => KINDS.includes(kind))
            || (grant.paused !== undefined && typeof grant.paused !== "boolean")) return;
        return { ...grant, raw, since, expires };
    } catch {
        return;
    } finally {
        if (fd !== undefined) closeSync(fd);
    }
}

function isActive(grant) {
    const now = Date.now();
    return grant && !grant.paused && grant.since <= now && now < grant.expires;
}

export function watchMailbox(ctx, binding, pairing, grantPath) {
    const home = process.env.DSH_HOME;
    const physical = home && realpathSync(home);
    const profile = physical && statSync(physical);
    if (!profile || !physical.startsWith(`${binding.root}/`) || !profile.isDirectory()
        || profile.dev !== statSync(binding.root).dev || profile.uid !== process.getuid()
        || (profile.mode & 0o077) !== 0) {
        throw new Error("Use a private worktree DSH profile for automatic mailbox wake.");
    }
    const path = resolve(binding.root, grantPath);
    const abort = new AbortController();
    const logger = ctx.logger("reasonbraid-mailbox");
    const { role, session } = binding;
    const wake = async (args) => {
        const { stdout } = await exec("rb", ["mailbox", "wake", "--as", role, ...args], {
            cwd: binding.cwd, signal: abort.signal, timeout: 10000, maxBuffer: 128 * 1024,
        });
        return JSON.parse(stdout);
    };
    const receipt = (...args) => wake(["receipt", "--harness", "dsh", "--session", session, ...args]);

    let online = false;
    let dirty = false;
    let checking = false;
    let revision;
    let pending;
    let follower;
    let warned = false;

    function eligible(grant) {
        const fresh = readGrant(binding, path);
        return online && !abort.signal.aborted && isActive(fresh) && fresh.raw === grant.raw
            && pairing.state(role, session) === "idle";
    }

    async function reserve(grant) {
        const query = ["candidates", "--since", new Date(grant.since).toISOString(), "--limit", "200"];
        for (const sender of grant.senders) query.push("--sender", sender);
        for (const kind of grant.kinds) query.push("--kind", kind);
        const seen = new Set();
        let after;
        do {
            const page = await wake(after ? [...query, "--after", after] : query);
            for (const message of page.message_ids) {
                if (!eligible(grant)) {
                    dirty = true;
                    return;
                }
                const result = await receipt("reserve", message);
                if (result.status === "settled") continue;
                if (result.status === "pending" || result.status === "busy") {
                    dirty = true;
                    return;
                }
                if (result.status !== "reserved") throw new Error("Invalid DSH wake receipt state.");
                if (result.receipt?.message_id !== message || typeof result.receipt.id !== "string") {
                    throw new Error("Invalid DSH wake receipt.");
                }
                return result.receipt.id;
            }
            after = page.next;
            if (after && seen.has(after)) throw new Error("Repeated mailbox candidate cursor.");
            seen.add(after);
        } while (after);
    }

    async function settleWake(id) {
        const result = await receipt("settle", id);
        if (result.status !== "settled" || result.receipt?.id !== id) {
            throw new Error("Could not confirm the DSH wake settlement.");
        }
        pairing.confirmSettlement(role, session, id);
        pending = undefined;
        dirty = true;
    }

    async function prepareNextWake() {
        const stored = await receipt("status");
        if (stored.status === "idle") return true;
        const id = stored.receipt?.id;
        if (stored.status !== "pending" || typeof id !== "string") {
            throw new Error("Invalid outstanding DSH wake receipt.");
        }
        if (stored.receipt.dispatch_started === false) {
            const released = await receipt("release-unused", id);
            return released.status === "idle";
        }
        if (await pairing.outcome(role, session, id) !== "completed") return false;
        pending = id;
        await settleWake(id);
        return true;
    }

    async function check() {
        if (checking || abort.signal.aborted) return;
        checking = true;
        try {
            if (pending) {
                if (await pairing.outcome(role, session, pending) !== "completed") return;
                await settleWake(pending);
            }
            if (!online || pairing.state(role, session) !== "idle") return;
            const grant = readGrant(binding, path);
            if (grant?.raw !== revision) {
                revision = grant?.raw;
                dirty = true;
            }
            if (!dirty || !isActive(grant)) return;
            dirty = false;
            if (!await prepareNextWake()) return;
            const reserved = await reserve(grant);
            warned = false;
            if (!reserved) return;
            if (eligible(grant)) {
                const started = await receipt("start-dispatch", reserved);
                if (started.status !== "started" || started.receipt?.id !== reserved
                    || started.receipt.dispatch_started !== true) {
                    throw new Error("Could not record the DSH wake dispatch.");
                }
                if (eligible(grant) && pairing.submit(role, session, reserved) === "submitted") {
                    pending = reserved;
                    return;
                }
            }
            const result = await receipt("release", reserved);
            if (result.status !== "idle") throw new Error("Could not release the unused DSH wake receipt.");
            dirty = true;
        } catch {
            dirty = true;
            if (!abort.signal.aborted && !warned) {
                warned = true;
                logger.warn("ReasonBraid could not finish the DSH mailbox wake check. Retrying.");
            }
        } finally {
            checking = false;
        }
    }

    function connect() {
        if (follower || abort.signal.aborted) return;
        const child = spawn("rb", ["mailbox", "listener", "follow", "--events", "--activity", "quiet", "--as", role], {
            cwd: binding.cwd, stdio: ["ignore", "pipe", "ignore"],
        });
        follower = child;
        const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
        lines.on("line", (line) => {
            if (abort.signal.aborted || follower !== child) return;
            try {
                if (line.length > 8192) throw new Error("Mailbox notice exceeds the size limit.");
                const { event } = JSON.parse(line);
                if (["unavailable", "disconnected"].includes(event)) online = false;
                if (["ready", "mailbox_changed", "unread_reminder"].includes(event)) {
                    online = true;
                    dirty = true;
                    void check();
                }
            } catch {
                online = false;
                child.kill();
            }
        });
        child.once("error", () => { online = false; });
        child.once("close", () => {
            lines.close();
            follower = undefined;
            online = false;
        });
    }

    ctx.on("agent/status", ({ agent, status }) => {
        if (agent.id === session && status === "idle") void check();
    });
    ctx.effect(() => {
        connect();
        const timer = setInterval(() => {
            connect();
            void check();
        }, 2000);
        return () => {
            abort.abort();
            clearInterval(timer);
            follower?.kill();
        };
    });
}
