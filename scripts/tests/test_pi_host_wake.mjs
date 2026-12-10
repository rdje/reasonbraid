import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rename, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { delimiter, dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { test } from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { createMailboxWake, retainedOrdinaryIdle } from "../../crates/reasonbraid-cli/integrations/pi/wake.mjs";

const root = fileURLToPath(new URL("../../target/pi-host-wake-controls/", import.meta.url));
const role = "host-pi";
const roleId = "rol_018fa000-0000-7000-8000-000000000003";
const server = "http://127.0.0.1:4310";
const initialRegistration = "018fa000-0000-7000-8000-000000000011";
const resumedRegistration = "018fa000-0000-7000-8000-000000000012";
const supervisorGeneration = "018fa000-0000-7000-8000-000000000013";
const session = "fixture-pi-session";
const grant = {
    role,
    session,
    senders: ["fixture-sender"],
    kinds: ["question", "reply"],
    since: new Date(Date.now() - 60000).toISOString(),
    expiresAt: new Date(Date.now() + 600000).toISOString(),
};

const fakeRb = String.raw`
const fs = require("node:fs");
const args = process.argv.slice(2);
const statePath = process.env.RB_PI_HOST_CONTROL_STATE;
const state = JSON.parse(fs.readFileSync(statePath));
const listenerFile = statePath + ".listener";
const savedRole = ${JSON.stringify(role)};
const roleId = ${JSON.stringify(roleId)};
const server = ${JSON.stringify(server)};
const command = args.includes("--as") ? args.slice(4) : args.slice(2);
if (args[1] === "listener") {
    if (args[2] === "status") {
        const status = args.includes("--owner") && fs.existsSync(listenerFile)
            ? JSON.parse(fs.readFileSync(listenerFile))
            : {pi_wake: state.recovery ? {retained_phase: "held"} : null};
        console.log(JSON.stringify(status));
        return;
    }
    if (args[2] === "stop" || args[2] === "start") {
        const listener = JSON.parse(fs.readFileSync(listenerFile));
        const action = args[2];
        const selected = action === "stop" ? roleId : savedRole;
        if (args[args.indexOf("--as") + 1] !== selected || !args.includes("--server=" + server)) {
            throw new Error("Unpaired listener mutation");
        }
        if (args[args.indexOf("--native-session") + 1] !== "pi:" + ${JSON.stringify(session)}) {
            throw new Error("Unpaired native session");
        }
        let next;
        if (action === "stop") {
            if (!args.includes("--session-exit")) throw new Error("Expected a verified session exit");
            const option = name => args.includes(name) ? args[args.indexOf(name) + 1] : undefined;
            const worker = option("--if-registration");
            const generation = option("--if-supervisor-generation");
            if (worker) {
                if (generation || worker !== listener.owner?.worker?.registration) {
                    throw new Error("Expected a stop for the current worker registration");
                }
            } else if (!generation || generation !== listener.supervisor_gap?.generation
                || (option("--if-last-worker-registration") ?? null) !== listener.supervisor_gap.last_worker_registration) {
                throw new Error("Expected a stop for the current supervisor gap");
            }
            // The stop is recorded before the old owner finishes draining.
            next = {...listener, session_exit: {registration: worker ?? generation, native: {harness: "pi", session: ${JSON.stringify(session)}}}};
        } else {
            const registration = args[args.indexOf("--if-exit-registration") + 1];
            if ((!listener.owned && !listener.supervisor_gap) || registration !== listener.session_exit?.registration) {
                throw new Error("Expected a resume for the recorded exit registration");
            }
            next = {owned: true, managed: true, owner: {worker: {registration: ${JSON.stringify(resumedRegistration)}}}};
        }
        fs.writeFileSync(listenerFile, JSON.stringify(next));
        fs.appendFileSync(process.env.RB_PI_HOST_CONTROL_LOG, JSON.stringify(["listener-lifecycle", ...args]) + "\n");
        return;
    }
    if (args[2] !== "follow" || !args.includes("--events") || state.exitFollower) {
        process.exit(1);
    }
    let version = state.version;
    fs.appendFileSync(process.env.RB_PI_HOST_CONTROL_LOG, JSON.stringify(["follower-ready", version]) + "\n");
    console.log(JSON.stringify({event: "ready"}));
    setInterval(() => {
        const next = JSON.parse(fs.readFileSync(statePath));
        if (next.version !== version) {
            version = next.version;
            console.log(JSON.stringify({event: "mailbox_changed"}));
        }
    }, 30);
    return;
}
fs.appendFileSync(process.env.RB_PI_HOST_CONTROL_LOG, JSON.stringify(command) + "\n");
switch (command[0]) {
    case "pi-owner": {
        const reply = (state, closed_entry) => console.log(JSON.stringify({
            state, closed_entry, ...(state === "held" ? {role_id: roleId, server} : {}),
        }));
        if (!state.recovery || command[2] !== state.grant.session || command[4] !== state.recovery
            || command[6] !== String(process.ppid)) {
            process.exitCode = 1;
            break;
        }
        const ownerFile = statePath + ".pi-owner";
        try {
            fs.writeFileSync(ownerFile, String(process.ppid), {flag: "wx"});
            const last = JSON.parse(fs.readFileSync(state.recovery, "utf8").trimEnd().split("\n").at(-1));
            const closedEntry = last.type === "custom" && last.customType === "reasonbraid-mailbox-session-phase"
                && last.data?.session === state.grant.session && last.data.phase === "closed_idle"
                && last.data.ownerLease === true ? last.id : undefined;
            reply("held", closedEntry);
            process.stdin.resume();
            process.stdin.once("end", () => fs.unlinkSync(ownerFile));
        } catch (error) {
            if (error.code !== "EEXIST") throw error;
            reply("busy");
        }
        break;
    }
    case "pi-grant": {
        const reply = () => process.stdout.write(JSON.stringify(state.grant));
        if (state.pauseGrantQuery) setTimeout(reply, 2000);
        else reply();
        break;
    }
    case "candidates": {
        const calls = fs.readFileSync(process.env.RB_PI_HOST_CONTROL_LOG, "utf8").trim().split("\n").map(JSON.parse);
        const settled = calls.some((args) => args[3] === "settle" && args[4] === "receipt-" + state.message);
        process.stdout.write(JSON.stringify({message_ids: state.message && !settled ? [state.message] : [], next: null}));
        break;
    }
    case "receipt": {
        const action = command[3];
        if (action === "reserve" && state.revokeOnReserve) {
            state.grant = null;
            fs.writeFileSync(statePath, JSON.stringify(state));
        }
        process.stdout.write(JSON.stringify({
            status: action === "reserve" ? "reserved" : action === "settle" ? "settled" : "idle",
            receipt: action === "release" ? null : {id: "receipt-" + state.message},
        }));
        break;
    }
    default:
        process.exitCode = 1;
}
`;

async function mailboxFixture(state) {
    await mkdir(root, { recursive: true });
    const directory = await mkdtemp(join(root, "case-"));
    const statePath = join(directory, "state.json");
    const logPath = join(directory, "requests.jsonl");
    const publish = async (value) => {
        const next = join(directory, "state.next");
        await writeFile(next, JSON.stringify(value));
        await rename(next, statePath);
    };
    await publish(state);
    await writeFile(logPath, "");
    await writeFile(join(directory, "rb"), `#!${process.execPath}\n${fakeRb}`, { mode: 0o700 });
    const calls = async () => (await readFile(logPath, "utf8")).trim().split("\n")
        .filter(Boolean).map(JSON.parse);
    const env = {
        ...process.env,
        PATH: directory + delimiter + process.env.PATH,
        RB_PI_HOST_CONTROL_STATE: statePath,
        RB_PI_HOST_CONTROL_LOG: logPath,
    };
    return { directory, env, calls, publish };
}

async function fixture(t, state, inlineGrant) {
    const { directory, env, calls, publish } = await mailboxFixture(state);
    const events = new Map();
    const messages = [];
    const notices = [];
    const phases = [];
    const sessionFile = join(directory, "session.jsonl");
    await writeFile(sessionFile, "", { mode: 0o600 });
    const pi = {
        on: (event, handler) => events.set(event, handler),
        sendMessage: (message, options) => messages.push({ message, options }),
        appendEntry: (type, data) => phases.push({ type, ...data }),
    };
    const ctx = {
        cwd: directory,
        isProjectTrusted: () => true,
        isIdle: () => true,
        hasPendingMessages: () => false,
        sessionManager: { getSessionId: () => session, getSessionFile: () => sessionFile },
        ui: { notify: (message) => notices.push(message) },
    };
    const wake = createMailboxWake(pi, inlineGrant);
    t.after(async () => {
        wake.stop();
        await rm(directory, { recursive: true, force: true });
    });
    assert.equal(wake.start(ctx, inlineGrant?.role, env, true), true);
    const settle = async (message) => {
        if (message) {
            events.get("before_agent_start")({ messageType: "custom", message });
            events.get("agent_start")();
        }
        events.get("turn_end")({ outcome: "completed", message: { stopReason: "stop" } });
        await events.get("agent_settled")({ aborted: false });
    };
    return { wake, events, messages, notices, calls, phases, settle, publish };
}

async function waitFor(condition, timeout = 5000) {
    const deadline = Date.now() + timeout;
    while (!await condition()) {
        assert.ok(Date.now() < deadline, "Pi host wake did not reach the expected outcome");
        await delay(15);
    }
}

test("Pi checks its exact host grant before each managed wake", async (t) => {
    const { wake, messages, notices, calls, settle, publish } = await fixture(t, { grant, message: "first" });
    wake.observe("ready");
    assert.deepEqual(await calls(), []);
    await settle();
    await waitFor(() => messages.length === 1);
    const first = messages[0];
    assert.equal(first.message.details.receipt, "receipt-first");
    assert.equal(first.options.triggerTurn, true);
    assert.match(first.message.content, /Check the ReasonBraid mailbox/);
    assert.deepEqual((await calls()).map(([command]) => command), ["pi-grant", "candidates", "receipt", "pi-grant"]);

    await settle(first.message);
    await publish({ grant, message: "second" });
    wake.observe("mailbox_changed");
    await waitFor(() => messages.length === 2);
    assert.equal(messages[1].message.details.receipt, "receipt-second");
    assert.deepEqual(notices, []);
});

test("Pi releases an unused reservation when the host revokes the grant", async (t) => {
    const { wake, messages, calls, settle, publish } = await fixture(t, { grant, message: "first", revokeOnReserve: true });
    wake.observe("ready");
    await settle();
    await waitFor(async () => (await calls()).some((args) => args[3] === "release"));
    assert.deepEqual(messages, []);
    assert.deepEqual((await calls()).at(-1), ["receipt", "--session", session, "release", "receipt-first"]);
    await publish({ grant, message: "second" });
    wake.observe("mailbox_changed");
    await waitFor(() => messages.length === 1);
    assert.equal(messages[0].message.details.receipt, "receipt-second");
});

test("a trusted inline Pi grant retains its own wake path", async (t) => {
    const { wake, messages, calls, phases, settle } = await fixture(t, { grant: null, message: "first" }, grant);
    wake.observe("ready");
    await settle();
    await waitFor(() => messages.length === 1);
    assert.deepEqual((await calls()).map(([command]) => command), ["candidates", "receipt"]);
    assert.deepEqual(phases, []);
});

test("Pi keeps closure evidence held during prompts, turns and unresolved receipts", async (t) => {
    for (const hold of ["ui_prompt_start", "agent_start", "session_tree", "receipt"]) {
        const { wake, events, messages, phases, settle } = await fixture(t, { grant, message: "first" });
        await settle();
        if (hold === "receipt") {
            wake.observe("ready");
            await waitFor(() => messages.length === 1);
        } else {
            events.get(hold)();
        }
        wake.stop("quit");
        assert.deepEqual(phases.map((entry) => entry.phase), ["open"], hold);
    }
});

test("Pi records ordinary closure while cancelling a read-only mailbox lookup", async (t) => {
    const { wake, calls, phases, settle } = await fixture(t, { grant, pauseGrantQuery: true });
    await settle();
    wake.observe("ready");
    await waitFor(async () => (await calls()).some(([action]) => action === "pi-grant"));
    wake.stop("quit");
    assert.deepEqual(phases.map((entry) => entry.phase), ["open", "closed_idle"]);
});

test("Pi restores readiness only from the same owned close entry", () => {
    const leaf = { id: "close-id", type: "custom", customType: "reasonbraid-mailbox-session-phase",
        data: { version: 1, session, phase: "closed_idle", ownerLease: true } };
    const ctx = { sessionManager: { getLeafEntry: () => leaf, getSessionId: () => session } };
    assert.equal(retainedOrdinaryIdle(ctx, leaf.id), true);
    assert.equal(retainedOrdinaryIdle(ctx, "earlier-branch"), false);
    leaf.data.ownerLease = false;
    assert.equal(retainedOrdinaryIdle(ctx, leaf.id), false);
});

test("stock Pi follows arrivals and excludes a second managed native owner", {
    skip: process.env.REASONBRAID_TEST_STOCK_PI !== "1",
    timeout: 30000,
}, async (t) => {
    const { directory, env, calls, publish } = await mailboxFixture({ grant, version: 0 });
    const requests = [];
    const provider = createServer(async (request, response) => {
        if (request.url !== "/v1/chat/completions") {
            response.writeHead(404).end();
            return;
        }
        let body = "";
        for await (const chunk of request) {
            body += chunk;
        }
        requests.push(JSON.parse(body));
        response.writeHead(200, { "Content-Type": "text/event-stream" });
        const fields = { id: "chatcmpl-fixture", object: "chat.completion.chunk", model: "fixture" };
        for (const choice of [
            { index: 0, delta: { role: "assistant", content: "Fixture response." }, finish_reason: null },
            { index: 0, delta: {}, finish_reason: "stop" },
        ]) {
            response.write(`data: ${JSON.stringify({ ...fields, choices: [choice] })}\n\n`);
        }
        response.end("data: [DONE]\n\n");
    });
    let child;
    let exited;
    t.after(async () => {
        if (child) {
            child.stdin.end();
            const timeout = setTimeout(() => child.kill("SIGKILL"), 2000);
            await exited;
            clearTimeout(timeout);
        }
        await new Promise((resolve) => provider.close(resolve));
        await rm(directory, { recursive: true, force: true });
    });
    await new Promise((resolve, reject) => {
        provider.once("error", reject);
        provider.listen(0, "127.0.0.1", resolve);
    });
    const agentDir = join(directory, "agent");
    await mkdir(agentDir, { mode: 0o700 });
    await writeFile(join(agentDir, "models.json"), JSON.stringify({
        providers: {
            "rb-fixture": {
                baseUrl: `http://127.0.0.1:${provider.address().port}/v1`,
                api: "openai-completions", apiKey: "fixture", models: [{ id: "fixture" }],
            },
        },
    }));
    const extensions = join(directory, ".pi", "extensions");
    await mkdir(extensions, { recursive: true });
    const extension = join(extensions, "reasonbraid-mailbox.js");
    const mailbox = fileURLToPath(new URL("../../crates/reasonbraid-cli/integrations/pi/mailbox.mjs", import.meta.url));
    await writeFile(extension, `import mailbox from ${JSON.stringify(mailbox)};\nexport default (pi) => mailbox(pi, { role: ${JSON.stringify(role)}, follow: true });\n`);
    const settings = { defaultProvider: "rb-fixture", defaultModel: "fixture", defaultThinkingLevel: "off" };
    const projectTrust = (defaultProjectTrust) => writeFile(join(agentDir, "settings.json"),
        JSON.stringify({ ...settings, defaultProjectTrust }));
    await projectTrust("always");

    const records = [];
    let stderr = "";
    function launchPi(selection, binding) {
        const startup = binding
            ? ["--agent-dir", agentDir, "--session-dir", dirname(selection.at(-1)), ...selection]
            : ["--approve", "--no-extensions", "--no-mcp", "--no-tools", "--no-context-files",
                "--provider", "rb-fixture", "--model", "fixture", "--thinking", "off", ...selection,
                "--extension", extension];
        return spawn("pi", ["--mode", "rpc", "--offline", ...startup], {
            cwd: directory,
            env: {
                PATH: env.PATH,
                RB_PI_HOST_CONTROL_STATE: env.RB_PI_HOST_CONTROL_STATE,
                RB_PI_HOST_CONTROL_LOG: env.RB_PI_HOST_CONTROL_LOG,
                PI_CODING_AGENT_DIR: agentDir,
                TMPDIR: directory,
                TMP: directory,
                TEMP: directory,
                BUN_INSTALL_CACHE_DIR: join(directory, "bun-cache"),
                XDG_CACHE_HOME: join(directory, "cache"),
                NO_PROXY: "localhost,127.0.0.1",
                ...(binding ? { REASONBRAID_PI_SUPERVISOR_BINDING: JSON.stringify(binding) } : {}),
            },
            stdio: ["pipe", "pipe", "pipe"],
        });
    }
    function startPi(selection, binding) {
        records.length = 0;
        stderr = "";
        child = launchPi(selection, binding);
        child.stderr.setEncoding("utf8").on("data", (text) => { stderr += text; });
        const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
        lines.on("line", (line) => records.push(JSON.parse(line)));
        exited = new Promise((resolve) => {
            child.once("error", (error) => { stderr += error.message; resolve(); });
            child.once("close", resolve);
        });
    }
    const waitForPi = (condition) => waitFor(() => {
        assert.equal(child.exitCode, null, stderr);
        return condition();
    }, 10000);
    const rpc = (id, type, fields = {}) => child.stdin.write(JSON.stringify({ id, type, ...fields }) + "\n");
    const identity = () => records.find((record) => record.id === "identity");
    startPi(["--session-id", session]);
    rpc("identity", "get_state");
    await waitForPi(identity);
    assert.equal(identity().data?.sessionId, session, stderr);
    rpc("warmup", "prompt", { message: "Fixture ordinary turn." });
    await waitForPi(() => records.some((record) => record.type === "agent_settled"));
    assert.equal(requests.length, 1, stderr);

    for (const [index, message] of ["first", "second"].entries()) {
        await publish({ grant, message, version: index + 1 });
        await waitForPi(async () => (await calls()).some((args) => args[3] === "settle" && args[4] === `receipt-${message}`));
        assert.equal(requests.length, index + 2, stderr);
        assert.match(JSON.stringify(requests.at(-1)), /Check the ReasonBraid mailbox/);
    }
    rpc("end", "get_state");
    await waitForPi(() => records.some((record) => record.id === "end"));
    assert.equal(records.find((record) => record.id === "end").data?.sessionId, session, stderr);

    const sessionFile = identity().data.sessionFile;
    async function sessionEntries() {
        const text = await readFile(sessionFile, "utf8");
        return text.trim().split("\n").map(JSON.parse);
    }
    async function phases() {
        return (await sessionEntries())
            .filter((entry) => entry.customType === "reasonbraid-mailbox-session-phase")
            .map((entry) => entry.data);
    }
    async function managedLaunch(messageId) {
        return { role, roleId, session,
            workspace: directory, sessionFile, rb: join(directory, "rb"), server,
            closedEntry: (await sessionEntries()).at(-1).id, messageId };
    }
    child.stdin.end();
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "closed_idle" }, stderr);

    await publish({ grant, version: 3, recovery: sessionFile });
    const ownerFile = env.RB_PI_HOST_CONTROL_STATE + ".pi-owner";
    startPi(["--session", sessionFile]);
    rpc("identity", "get_state");
    await waitForPi(identity);
    assert.equal(identity().data?.sessionId, session, stderr);
    await waitForPi(async () => (await phases()).at(-1)?.ownerLease === true);
    assert.equal(await readFile(ownerFile, "utf8"), String(child.pid));

    const contender = launchPi(["--session", sessionFile]);
    contender.stdout.resume();
    contender.stderr.resume();
    contender.stdin.on("error", () => {});
    const rejected = new Promise((resolve) => contender.once("close", resolve));
    const forced = setTimeout(() => contender.kill("SIGKILL"), 8000);
    try {
        contender.stdin.write(JSON.stringify({ id: "competing", type: "prompt", message: "Competing prompt." }) + "\n");
        assert.equal(await rejected, 0, "The contender did not shut down on the lease refusal");
    } finally {
        clearTimeout(forced);
    }
    assert.equal(requests.length, 3, "The contender started a provider turn");
    assert.equal(await readFile(ownerFile, "utf8"), String(child.pid));

    rpc("owned-turn", "prompt", { message: "Ordinary turn with the managed lease." });
    await waitForPi(() => records.some((record) => record.type === "agent_settled"));
    child.stdin.end();
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "closed_idle", ownerLease: true }, stderr);
    assert.equal(existsSync(ownerFile), false);

    await publish({ grant, message: "third", version: 4, recovery: sessionFile });
    await projectTrust("ask");
    const withheldTrust = await managedLaunch("third");
    startPi(["--session", sessionFile], withheldTrust);
    rpc("identity", "get_state");
    await waitForPi(identity);
    child.stdin.end();
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.equal(requests.length, 4, "A launch without a project trust decision admitted model work");
    assert.equal(existsSync(ownerFile), false);
    assert.equal((await sessionEntries()).at(-1).id, withheldTrust.closedEntry, stderr);

    await projectTrust("always");
    const listenerFile = env.RB_PI_HOST_CONTROL_STATE + ".listener";
    await writeFile(listenerFile, JSON.stringify({
        owned: true, managed: true, owner: { worker: { registration: initialRegistration } },
    }));
    const lifecycle = async () => (await calls()).filter(([action]) => action === "listener-lifecycle");
    startPi(["--session", sessionFile], await managedLaunch("third"));
    const managedPid = child.pid;
    await waitFor(async () => (await calls()).some((args) => args[3] === "settle" && args[4] === "receipt-third"));
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.ok((await calls()).some((args) => args[0] === "pi-owner" && args[6] === String(managedPid)), stderr);
    assert.equal(requests.length, 5, stderr);
    assert.match(JSON.stringify(requests.at(-1)), /Check the ReasonBraid mailbox/);
    assert.match(JSON.stringify(requests.at(-1)), /Ordinary turn with the managed lease/);
    assert.equal(existsSync(ownerFile), false);
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "closed_idle", ownerLease: true }, stderr);
    assert.deepEqual(await lifecycle(), [], "A temporary managed Pi process changed the shared listener");

    await publish({ grant, message: "other-arrival", version: 5, recovery: sessionFile });
    const wrongBinding = await managedLaunch("other-arrival");
    wrongBinding.session = "other-session";
    startPi(["--session", sessionFile], wrongBinding);
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.equal(requests.length, 5, "A mismatched launch binding admitted model work");
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "closed_idle", ownerLease: true }, stderr);

    startPi(["--session", sessionFile], await managedLaunch("unavailable-target"));
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.equal(requests.length, 5, "A different arrival displaced the scoped target");
    assert.equal(existsSync(ownerFile), false);

    await publish({ grant, message: "lost-follower", version: 5, recovery: sessionFile, exitFollower: true });
    startPi(["--session", sessionFile], await managedLaunch("lost-follower"));
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.equal(requests.length, 5, "An unavailable follower admitted model work");
    assert.equal(existsSync(ownerFile), false);
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "closed_idle", ownerLease: true }, stderr);

    await publish({ grant, version: 6, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await phases()).at(-1)?.phase === "open");
    child.kill("SIGKILL");
    await exited;
    child = undefined;
    await waitFor(() => !existsSync(ownerFile));
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "open", ownerLease: true }, stderr);
    assert.deepEqual(await lifecycle(), [], "A killed Pi process recorded a quit");

    await publish({ grant, message: "held", version: 7, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await calls()).some(([action, version]) => action === "follower-ready" && version === 7));
    await delay(250);
    child.stdin.end();
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.equal(requests.length, 5, "An open record did not prove ordinary closure");
    assert.deepEqual((await phases()).at(-1), { version: 1, session, phase: "open", ownerLease: true }, stderr);
    assert.deepEqual(await lifecycle(), [[
        "listener-lifecycle", "mailbox", "listener", "stop", "--as", roleId, `--server=${server}`,
        "--if-registration", initialRegistration, "--session-exit", "--native-session", `pi:${session}`,
    ]], stderr);

    const matchingExit = JSON.parse(await readFile(listenerFile, "utf8"));
    await writeFile(listenerFile, JSON.stringify({
        ...matchingExit, session_exit: {...matchingExit.session_exit, native: {harness: "pi", session: "other-session"}},
    }));
    await publish({ grant, version: 8, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await calls()).some(([action, version]) => action === "follower-ready" && version === 8));
    assert.equal((await lifecycle()).length, 1, "A different native Pi session could resume the listener");
    child.kill("SIGKILL");
    await exited;
    child = undefined;
    await waitFor(() => !existsSync(ownerFile));

    await writeFile(listenerFile, JSON.stringify(matchingExit));
    await publish({ grant, version: 9, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await calls()).some(([action, version]) => action === "follower-ready" && version === 9));
    assert.deepEqual((await lifecycle())[1], [
        "listener-lifecycle", "mailbox", "listener", "start", "--as", role, `--server=${server}`,
        "--if-exit-registration", initialRegistration, "--native-session", `pi:${session}`,
    ], stderr);
    assert.equal(JSON.parse(await readFile(listenerFile, "utf8")).owner.worker.registration, resumedRegistration);
    assert.equal(requests.length, 5, "Listener resumption started a model turn");

    child.kill("SIGKILL");
    await exited;
    child = undefined;
    await waitFor(() => !existsSync(ownerFile));
    await writeFile(listenerFile, JSON.stringify({
        owned: false, managed: false, owner: null,
        supervisor_gap: {generation: supervisorGeneration, last_worker_registration: resumedRegistration},
    }));
    await publish({ grant, version: 10, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await calls()).some(([action, version]) => action === "follower-ready" && version === 10));
    child.stdin.end();
    assert.equal(await exited, 0, stderr);
    child = undefined;
    assert.deepEqual((await lifecycle())[2], [
        "listener-lifecycle", "mailbox", "listener", "stop", "--as", roleId, `--server=${server}`,
        "--if-supervisor-generation", supervisorGeneration, "--if-last-worker-registration", resumedRegistration,
        "--session-exit", "--native-session", `pi:${session}`,
    ], stderr);
    await publish({ grant, version: 11, recovery: sessionFile });
    startPi(["--session", sessionFile]);
    await waitForPi(async () => (await calls()).some(([action, version]) => action === "follower-ready" && version === 11));
    assert.deepEqual((await lifecycle())[3], [
        "listener-lifecycle", "mailbox", "listener", "start", "--as", role, `--server=${server}`,
        "--if-exit-registration", supervisorGeneration, "--native-session", `pi:${session}`,
    ], stderr);
    assert.equal(requests.length, 5, "The supervisor gap triggered unexpected model work");
});
