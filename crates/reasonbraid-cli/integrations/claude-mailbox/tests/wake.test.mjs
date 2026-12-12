import assert from "node:assert/strict";
import { setImmediate } from "node:timers/promises";
import { test } from "node:test";
import { register } from "../hooks/register.js";

const id = "e5662c04-b0bb-4b54-a133-ec4413b85563";
const launchId = "019a42ce-3242-74e0-af16-7060d016036e";
const root = "/owned/worktree";
const grantPath = "target/wake.json";
const prompt = "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";

test("reports only a settled main-session refusal under the owned terminal", async () => {
    const calls = [];
    const logs = [];
    let owner;
    let complete;
    register((name, handler) => {
        if (name === "turn.complete") complete = handler;
    }, {});
    const $ = {
        env: { get: async (name) => {
            assert.equal(name, "REASONBRAID_CLAUDE_TERMINAL_RB");
            return owner;
        } },
        session: { id: async () => id, cwd: async () => root },
        process: { run: async (...args) => {
            calls.push(args);
            return { exitCode: 0 };
        } },
        ui: { log: (message) => logs.push(message) },
    };
    const refusal = { reason: "refusal", turnId: "turn-9", answer: "fixture text" };
    assert.equal(await complete($, refusal, (event) => event), refusal);
    owner = `${root}/target/rb`;
    for (const event of [
        { ...refusal, agentId: "subagent" }, { ...refusal, isAborted: true },
        { ...refusal, reason: "error" }, { ...refusal, reason: "answer" },
    ]) {
        assert.equal(await complete($, event, (value) => value), event);
    }
    assert.deepEqual(calls, []);
    assert.equal(await complete($, refusal, (event) => event), refusal);
    assert.deepEqual(calls, [[
        [owner, "mailbox", "listener", "claude-session-hook"],
        { cwd: root, sandbox: true, timeoutMs: 3000, stdin: JSON.stringify({
            hook_event_name: "ReasonBraidTurnComplete", session_id: id, cwd: root, turn_id: "turn-9", reason: "refusal",
        }) },
    ]]);
    assert.deepEqual(logs, []);
});

async function fixture(store, hostAdmission) {
    const hooks = new Map();
    const calls = [];
    const prompts = [];
    const settled = new Set();
    const lines = [];
    const grant = {
        role: "reviewer", session: id, senders: ["role_director"], kinds: ["question"],
        since: new Date(Date.now() - 60000).toISOString(),
        expiresAt: new Date(Date.now() + 60000).toISOString(),
    };
    let messages = [];
    let pending;
    let nextChunk;
    let admission = "accept";
    let serial = 0;
    const response = (value) => ({ exitCode: 0, stdout: JSON.stringify(value) });
    const emit = (name, event) => hooks.get(name)($, event, (value) => value);
    const startWake = (turnId) => emit("turn.start", {
        text: `The reasonbraid-mailbox plugin sent a message:\n${prompts.at(-1)}\n\nFixture framing.`, turnId,
    });
    const $ = {
        clock: { now: async () => Date.now() },
        env: { get: async (name) => ({
            CLAUDE_CODE_DISABLE_AGENT_VIEW: store && "1",
            CLAUDE_CONFIG_DIR: store && `${root}/target/profile`,
            REASONBRAID_CLAUDE_LAUNCH_ID: hostAdmission && launchId,
        })[name] },
        store: { get: async (key) => store.get(key), set: async (key, value) => store.set(key, value) },
        session: { id: async () => id, cwd: async () => `${root}/src` },
        vcs: { detect: async () => ({ root, mainRoot: "/owned/main" }) },
        fs: { read: async (path) => {
            assert.equal(path, `${root}/${grantPath}`);
            return JSON.stringify(grant);
        } },
        ui: { log: (line) => lines.push(line) },
        process: {
            async *spawn(request) {
                assert.deepEqual(request, { argv: ["rb", "mailbox", "listener", "follow", "--events",
                    "--activity", "normal", "--as", "reviewer"], cwd: root, sandbox: true });
                for (;;) {
                    const chunk = await new Promise((resolve) => { nextChunk = resolve; });
                    if (chunk === undefined) return;
                    yield { stream: "stdout", text: chunk };
                }
            },
            async run(argv, { cwd, sandbox }) {
                assert.equal(cwd, root);
                assert.equal(sandbox, true);
                if (store && argv[2] === "listener") {
                    assert.deepEqual(argv, ["rb", "mailbox", "listener", "status", "--harness", "--as", "reviewer"]);
                    return response({ claude_terminal: { session_id: id, state: "running" } });
                }
                assert.deepEqual(argv.slice(0, 5), ["rb", "mailbox", "wake", "--as", "reviewer"]);
                if (argv[5] === "claude-admission") {
                    assert.ok(hostAdmission);
                    assert.deepEqual(argv.slice(6, 10), ["--session", id, "--launch", launchId]);
                    if (argv.length > 10) {
                        assert.equal(argv[10], "--phase");
                        hostAdmission.phase = argv[11];
                        hostAdmission.writes.push(argv[11]);
                    }
                    return response({ phase: hostAdmission.phase });
                }
                if (argv[5] === "candidates") {
                    assert.deepEqual(argv.slice(6), ["--since", grant.since, "--limit", "200",
                        "--sender", "role_director", "--kind", "question"]);
                    return response({ message_ids: messages, next: null });
                }
                assert.deepEqual(argv.slice(5, 10), ["receipt", "--harness", "claude", "--session", id]);
                const [action, value] = argv.slice(10);
                calls.push([action, value]);
                if (action === "reserve") {
                    if (settled.has(value)) return response({ status: "settled" });
                    if (pending) return response({ status: "pending", receipt: pending });
                    pending = { id: `receipt-${++serial}`, message: value };
                    return response({ status: "reserved", receipt: pending });
                }
                assert.equal(value, pending.id);
                if (action === "settle") settled.add(pending.message);
                pending = undefined;
                return response({ status: action === "settle" ? "settled" : "idle" });
            },
        },
        prompt: { async submit({ text }) {
            assert.equal(text, `${prompt}\n\nReasonBraid wake reference ${pending.id}.`);
            prompts.push(text);
            if (admission === "uncertain") throw new Error("Unavailable result");
            if (admission === "expire") {
                grant.expiresAt = new Date(Date.now() - 1000).toISOString();
                startWake("expired-wake");
                const step = hooks.get("turn.step")($, { turnId: "expired-wake", index: 0 }, async function* () {
                    assert.fail("An expired wake reached the model step");
                });
                const result = await step.next();
                assert.match(result.value.text, /skipped the inbox check/);
                for await (const chunk of step) assert.equal(chunk.stopReason, "end_turn");
                emit("turn.complete", { turnId: "expired-wake", reason: "answer", isAborted: false });
            }
            return { text };
        } },
    };
    register((name, handler) => {
        assert.ok(!hooks.has(name), `native Claude Code requires one hook for ${name}`);
        hooks.set(name, handler);
    }, { wakeGrant: grantPath });
    await emit("session.start", { cwd: root, isInteractive: false, surface: null });
    await setImmediate();
    return {
        calls, emit, grant, lines, prompts, settled, startWake,
        choose(value) { admission = value; },
        async arrival(event, ...ids) {
            messages = ids;
            nextChunk(`${JSON.stringify({ event })}\n`);
            await setImmediate();
        },
        async finish(turnId, reason = "answer") {
            await emit("turn.complete", { turnId, reason, isAborted: reason === "aborted" });
            await setImmediate();
        },
        async ordinary(turnId) {
            await emit("turn.start", { text: "Ordinary recovery", turnId });
            const step = hooks.get("turn.step")($, { turnId, index: 0 }, async function* () {});
            await step.next();
            await emit("turn.complete", { turnId, reason: "answer", isAborted: false });
            await setImmediate();
        },
        close() { nextChunk(undefined); },
    };
}

test("wakes on ready and later arrivals, keeping holds and matching terminal receipts", async () => {
    const f = await fixture();
    try {
        f.emit("session.state", { status: "waiting" });
        await f.arrival("ready", "msg_first");
        assert.equal(f.prompts.length, 0);
        await f.arrival("disconnected", "msg_first");
        f.emit("session.state", { status: "idle" });
        await setImmediate();
        assert.equal(f.prompts.length, 0);
        await f.arrival("ready", "msg_first");
        assert.equal(f.prompts.length, 1);
        await f.startWake("wake-first");
        await f.finish("unrelated");
        assert.deepEqual([...f.settled], []);
        await f.finish("wake-first", "aborted");
        assert.deepEqual([...f.settled], ["msg_first"]);
        await f.arrival("mailbox_changed", "msg_first", "msg_second");
        assert.equal(f.prompts.length, 1);
        f.emit("turn.start", { text: "Ordinary recovery", turnId: "ordinary-recovery" });
        await f.finish("ordinary-recovery");
        assert.equal(f.prompts.length, 2);
        await f.startWake("wake-second");
        await f.finish("wake-second");
        await f.arrival("ready", "msg_first", "msg_second");
        assert.equal(f.prompts.length, 2);
        assert.deepEqual([...f.settled], ["msg_first", "msg_second"]);
        f.emit("session.stop", { source: "user" });
        await f.arrival("mailbox_changed", "msg_third");
        assert.equal(f.prompts.length, 2);
    } finally {
        f.close();
    }
});

test("releases a revoked admission and leaves an uncertain submission pending", async () => {
    const f = await fixture();
    try {
        f.choose("expire");
        await f.arrival("ready", "msg_first");
        assert.deepEqual(f.calls, [["reserve", "msg_first"], ["release", "receipt-1"]]);
        f.grant.expiresAt = new Date(Date.now() + 60000).toISOString();
        f.choose("uncertain");
        await f.arrival("mailbox_changed", "msg_first");
        await f.arrival("ready", "msg_first");
        assert.deepEqual(f.calls.at(-1), ["reserve", "msg_first"]);
        assert.equal(f.calls.length, 3);
        assert.equal(f.prompts.length, 2);
        assert.match(f.lines.at(-1), /could not finish the wake check/);
    } finally {
        f.close();
    }
});

test("keeps an explicit Claude Code stop after reopening the exact managed session", async () => {
    const store = new Map();
    const first = await fixture(store);
    try {
        await first.arrival("ready", "msg_waiting");
        assert.equal(first.prompts.length, 0);
        await first.ordinary("first-ordinary");
        assert.equal(first.prompts.length, 1);
        await first.startWake("first-wake");
        await first.finish("first-wake");
        await first.emit("session.stop", { source: "user" });
        assert.deepEqual([...store.values()], ["held"]);
    } finally {
        first.close();
    }
    const resumed = await fixture(store);
    try {
        await resumed.arrival("ready", "msg_after_stop");
        assert.equal(resumed.prompts.length, 0);
        await resumed.ordinary("resumed-ordinary");
        assert.equal(resumed.prompts.length, 1);
    } finally {
        resumed.close();
    }
});

test("uses the exact host owner's admission ahead of the old profile state", async () => {
    const store = new Map([[`mailbox-wake-admission:${JSON.stringify(["reviewer", id])}`, "idle"]]);
    const admission = { phase: "working", writes: [] };
    const resumed = await fixture(store, admission);
    try {
        await resumed.arrival("ready", "msg_held_for_owner");
        assert.equal(resumed.prompts.length, 0);
        await resumed.ordinary("clears-host-hold");
        assert.equal(resumed.prompts.length, 1);
        await resumed.emit("session.stop", { source: "user" });
        assert.deepEqual(admission.writes, ["working", "working", "idle", "held"]);
    } finally {
        resumed.close();
    }
});
