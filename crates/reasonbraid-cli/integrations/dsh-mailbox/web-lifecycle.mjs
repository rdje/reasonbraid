const PANEL = "reasonbraid-mailbox";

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

export function enableWebLifecycle(ctx, owner, changeListener) {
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

        web.effect(() => web.webServer.register({
            kind: "exact",
            path: `/${PANEL}`,
            async handler(request, response) {
                const admission = web.connection.admit(request);
                if (!admission.peer || admission.peer !== web.connection.browserPeer
                    || admission.peer.principal.kind !== "owner") {
                    response.writeHead(admission.rejection ?? 403).end();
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
                const controller = new AbortController();
                const abort = () => controller.abort();
                response.once("close", abort);
                try {
                    const [status, message] = await changeListener(action, controller.signal);
                    if (!controller.signal.aborted) page(response, status, message);
                } finally {
                    response.off("close", abort);
                }
            },
        }));
    });
}
