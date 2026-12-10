const PATH = "/api/reasonbraid-mailbox";

function reply(status, message) {
    return Response.json({ message }, {
        status, headers: { "Cache-Control": "no-store" },
    });
}

export function enableBrowserLifecycle(ctx, binding, changeListener) {
    ctx.inject(["profileContext", "connection"], (browser) => {
        const { name: profile } = browser.profileContext;
        const desktop = profile === "desktop";
        if (!desktop && profile !== "web") return;
        const connection = browser.connection;
        connection.fetch.register({
            path: PATH,
            methods: desktop ? ["GET", "POST"] : ["POST"],
            requestBody: "buffered",
            async fetch(request) {
                const admission = connection.admit(request);
                if (!admission.peer || admission.peer !== connection.browserPeer
                    || admission.peer.principal.kind !== "owner") {
                    return reply(admission.rejection ?? 403, "Open the enrolled DSH conversation.");
                }
                if (!desktop && !request.headers.get("origin")) return reply(403, "Open DSH Web in your browser.");
                const native = new URL(request.url).searchParams.get("session");
                if (native !== binding.session) return reply(404, "This DSH session has no paired mailbox.");
                if (request.method === "GET") return reply(200, "ReasonBraid mailbox controls are available.");
                if (request.headers.get("content-type")?.split(";", 1)[0].trim() !== "application/json") {
                    return reply(415, "Submit a ReasonBraid mailbox action as JSON.");
                }
                let action;
                try {
                    action = (await request.json())?.action;
                } catch {
                    return reply(400, "Choose a mailbox action.");
                }
                if (!desktop && action !== "return") return reply(400, "Use the DSH Web mailbox panel to go offline.");
                const [status, message] = await changeListener(action, request.signal);
                return reply(status, message);
            },
        });
    });
}
