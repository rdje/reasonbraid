import { execFile } from "node:child_process";
import { promisify } from "node:util";

const exec = promisify(execFile);
const PANEL = "reasonbraid-mailbox";
const REGISTRATION = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;
const BUSY = "Finish the current DSH turn or approval before going offline.";
const OPEN_SESSION = "Open the enrolled DSH session first.";

function page(response, status, message = "Choose what the mailbox listener should do for this DSH session.") {
    response.writeHead(status, {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
        "Content-Security-Policy": "default-src 'none'; form-action 'self'; frame-ancestors 'none'",
        "X-Content-Type-Options": "nosniff",
    });
    response.end(`<!doctype html>
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ReasonBraid mailbox</title>
<main>
<h1>ReasonBraid mailbox</h1>
<p>${message}</p>
<form method="post">
  <button formaction="?action=leave">Take mailbox offline</button>
  <button formaction="?action=return">Resume mailbox listener</button>
</form>
<p><a href=".">Back to DSH</a></p>
</main>`);
}

export function enableWebLifecycle(ctx, binding, owner) {
    const { cwd, role, session } = binding;
    const native = ["--native-session", `dsh:${session}`];
    function listener(command, args, signal) {
        return exec("rb", ["mailbox", "listener", command, "--as", role, ...args], {
            cwd, signal, timeout: 10000, maxBuffer: 128 * 1024,
        });
    }
    async function status(signal) {
        const { stdout } = await listener("status", ["--owner", "--stream"], signal);
        return JSON.parse(stdout);
    }

    ctx.inject(["connection", "webServer", "webApp"], (web) => {
        function panelUrl() {
            const base = web.webApp.getAdvertisedUrl();
            return new URL(PANEL, base.endsWith("/") ? base : `${base}/`).toString();
        }
        const discovery = {
            inject: ["commands"],
            apply(commandCtx) {
                commandCtx.commands.register({
                    name: PANEL,
                    description: "Find the ReasonBraid mailbox controls for this session",
                    handler: () => ({ kind: "success", text: `Open ${panelUrl()} to manage the mailbox listener.` }),
                });
            },
        };
        web.on("agent/created", ({ agent }) => {
            if (owner.current() === agent) agent.ctx.plugin(discovery);
        });
        owner.current()?.ctx.plugin(discovery);

        let changing = false;
        web.effect(() => web.webServer.register({
            kind: "exact",
            path: `/${PANEL}`,
            async handler(request, response) {
                const admission = web.connection.admit(request);
                if (!admission.peer || admission.peer !== web.connection.browserPeer
                    || admission.peer.principal.kind !== "owner") {
                    response.writeHead(admission.status ?? 403).end();
                    return;
                }
                if (request.method === "GET") {
                    page(response, 200);
                    return;
                }
                if (request.method !== "POST") {
                    response.writeHead(405, { Allow: "GET, POST" }).end();
                    return;
                }
                if (!request.headers.origin) {
                    response.writeHead(403).end();
                    return;
                }
                const action = new URL(request.url, "http://localhost").searchParams.get("action");
                if (action !== "leave" && action !== "return") {
                    page(response, 400, "Choose a mailbox action.");
                    return;
                }
                if (changing) {
                    page(response, 409, "A mailbox listener change is in progress.");
                    return;
                }
                const agent = owner.current();
                if (!agent) {
                    page(response, 409, OPEN_SESSION);
                    return;
                }
                const controller = new AbortController();
                const abort = () => controller.abort();
                response.once("close", abort);
                changing = true;
                try {
                    const report = await status(controller.signal);
                    controller.signal.throwIfAborted();
                    if (agent !== owner.current()) {
                        page(response, 409, OPEN_SESSION);
                        return;
                    }
                    if (action === "leave") {
                        const phase = owner.phase();
                        if (phase === "busy" || phase === "approval") {
                            page(response, 409, BUSY);
                            return;
                        }
                        const registration = report.owner?.worker?.registration;
                        if (!REGISTRATION.test(registration ?? "")) {
                            page(response, 409, "The enrolled mailbox has no current listener worker.");
                            return;
                        }
                        const { stdout } = await listener("stop", ["--session-exit", "--if-registration",
                            registration, ...native], controller.signal);
                        const requested = JSON.parse(stdout).stop_requested;
                        page(response, requested ? 200 : 409, requested
                            ? "ReasonBraid is taking this mailbox listener offline."
                            : "The listener changed before the request. Check its current state and retry.");
                    } else {
                        const exit = report.session_exit;
                        if (!REGISTRATION.test(exit?.registration ?? "") || exit.native?.harness !== "dsh"
                            || exit.native.session !== session) {
                            page(response, 409, "There is no matching intentional exit to resume.");
                            return;
                        }
                        await listener("start", ["--if-exit-registration", exit.registration, ...native],
                            controller.signal);
                        const current = await status(controller.signal);
                        const resumed = current.stream === "ready" && current.owned && !current.session_exit;
                        page(response, resumed ? 200 : 409, resumed
                            ? "The ReasonBraid mailbox listener is online."
                            : "The listener could not resume from this exit.");
                    }
                } catch {
                    if (!controller.signal.aborted) page(response, 503, "ReasonBraid could not finish the listener change.");
                } finally {
                    changing = false;
                    response.off("close", abort);
                }
            },
        }));
    });
}
