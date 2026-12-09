// Exercise the two DSH mailbox buttons with the project-pinned browser.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp } from "node:fs/promises";
import { text } from "node:stream/consumers";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const [browser, scratch] = process.argv.slice(2);
const { login, panel, action } = JSON.parse(await text(process.stdin));
if (!["leave", "return"].includes(action) || new URL(login).origin !== new URL(panel).origin) {
    throw new Error("Supply the same fixture origin and one listener action.");
}
const profile = await mkdtemp(join(scratch, "chrome-owner-"));
const child = spawn(browser, ["--headless", "--remote-debugging-pipe", "--disable-background-networking",
    "--disable-breakpad", "--no-first-run", `--user-data-dir=${profile}`, "about:blank"], {
    cwd: profile, stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"],
});
const done = once(child, "exit");
const pending = new Map();
const [sendPipe, receivePipe] = child.stdio.slice(3);
let id = 0;
let data = "";
receivePipe.setEncoding("utf8");
receivePipe.on("data", chunk => {
    data += chunk;
    const frames = data.split("\0");
    data = frames.pop();
    for (const frame of frames) {
        const { id, result, error } = JSON.parse(frame);
        const record = pending.get(id);
        if (!record) continue;
        pending.delete(id);
        if (error) record.reject(new Error(error.message));
        else record.resolve(result);
    }
});
function closePipe() {
    for (const { reject } of pending.values()) reject(new Error("The test browser disconnected."));
    pending.clear();
}
receivePipe.once("close", closePipe);
sendPipe.on("error", closePipe);
function send(method, params = {}, sessionId) {
    const request = ++id;
    return new Promise((resolve, reject) => {
        pending.set(request, { resolve, reject });
        sendPipe.write(`${JSON.stringify({ id: request, method, params, sessionId })}\0`);
    });
}
const stop = setTimeout(() => child.kill("SIGTERM"), 24_000);
try {
    const { targetId } = await send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    const page = (method, params) => send(method, params, sessionId);
    async function evaluate(expression) {
        const result = await page("Runtime.evaluate", { expression, returnByValue: true });
        return result.result.value;
    }
    async function waitFor(expression, awaited) {
        for (let attempt = 0; attempt < 100; attempt += 1) {
            if (await evaluate(expression)) return;
            await delay(50);
        }
        throw new Error(awaited);
    }
    const navigated = await page("Page.navigate", { url: login });
    if (navigated.errorText) throw new Error(`DSH login navigation: ${navigated.errorText}`);
    await waitFor(`location.href === ${JSON.stringify(new URL(".", panel).href)} && document.readyState === 'complete'`,
        "The browser did not complete DSH login");
    await page("Page.navigate", { url: panel });
    const control = `button[formaction="?action=${action}"]`;
    await waitFor(`Boolean(document.querySelector(${JSON.stringify(control)}))`, "The browser did not render the mailbox control");
    await evaluate(`document.querySelector(${JSON.stringify(control)}).click()`);
    const expected = action === "leave" ? "taking this mailbox listener offline" : "listener is online";
    await waitFor(`document.body?.textContent.includes(${JSON.stringify(expected)})`, "The browser did not render the listener change result");
    process.stdout.write("Verified the authenticated mailbox button.\n");
} finally {
    if (child.exitCode === null && child.signalCode === null) {
        void send("Browser.close").catch(() => {});
        if (!await Promise.race([done.then(() => true), delay(3000, false, { ref: false })])) {
            child.kill("SIGTERM");
        }
    }
    clearTimeout(stop);
    await done;
}
