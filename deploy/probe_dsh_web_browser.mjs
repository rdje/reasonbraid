// Exercise the DSH mailbox controls and exact return in the project-pinned browser.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync } from "node:fs";
import { mkdtemp, writeFile } from "node:fs/promises";
import { text } from "node:stream/consumers";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const [browser, scratch] = process.argv.slice(2);
const { login, panel, action, session, other, ready, gate, status } = JSON.parse(await text(process.stdin));
if (!["leave", "return", "select"].includes(action) || new URL(login).origin !== new URL(panel).origin) {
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
const stop = setTimeout(() => child.kill("SIGTERM"), 30_000);
try {
    const { targetId } = await send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    const page = (method, params) => send(method, params, sessionId);
    async function evaluate(expression) {
        const result = await page("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
        if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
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
    if (action === "select") {
        const fixture = "globalThis.reasonbraidWebFixture";
        const exact = JSON.stringify(session);
        const unrelated = JSON.stringify(other);
        await waitFor(`${fixture}?.available(${exact}) && ${fixture}.available(${unrelated})`,
            "The Web session catalog did not load both fixture conversations");
        await evaluate(`${fixture}.open(${unrelated})`);
        await evaluate(`${fixture}.background(${exact})`);
        await waitFor(`document.visibilityState === 'visible' && ${fixture}.ready(${unrelated})`,
            "The unrelated conversation did not open in the visible Web client");
        const returnUrl = new URL("api/reasonbraid-mailbox", panel);
        returnUrl.searchParams.set("session", session);
        const entries = `performance.getEntriesByName(${JSON.stringify(returnUrl.href)})`;
        if (await evaluate(`${entries}.length`)) throw new Error("Background history requested listener return.");
        await writeFile(ready, "", { mode: 0o600 });
        while (!existsSync(gate)) {
            if (child.exitCode !== null || child.signalCode !== null) throw new Error("The test browser disconnected.");
            await delay(50);
        }
        const { windowId } = await send("Browser.getWindowForTarget", { targetId });
        await send("Browser.setWindowBounds", { windowId, bounds: { windowState: "minimized" } });
        await waitFor("document.visibilityState === 'hidden'", "The minimized browser did not hide the page");
        await evaluate(`${fixture}.open(${exact})`);
        await waitFor(`${fixture}.ready(${exact})`, "The hidden Web conversation did not finish opening");
        if (await evaluate(`${entries}.length`)) throw new Error("The minimized browser requested listener return.");
        await send("Browser.setWindowBounds", { windowId, bounds: { windowState: "normal" } });
        await page("Page.bringToFront");
        await waitFor(`document.visibilityState === 'visible' && ${entries}.some(entry => entry.responseStatus === ${status})`,
            "Showing the exact Web conversation did not give the expected listener response");
    } else {
        await page("Page.navigate", { url: panel });
        const control = `button[formaction="?action=${action}"]`;
        await waitFor(`Boolean(document.querySelector(${JSON.stringify(control)}))`, "The browser did not render the mailbox control");
        await evaluate(`document.querySelector(${JSON.stringify(control)}).click()`);
        const expected = action === "leave" ? "taking this mailbox listener offline" : "listener is online";
        await waitFor(`document.body?.textContent.includes(${JSON.stringify(expected)})`, "The browser did not render the listener change result");
    }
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
