const PATH = "/api/reasonbraid-mailbox";

function reply(status, message) {
    return Response.json({ message }, {
        status, headers: { "Cache-Control": "no-store" },
    });
}

export function enableDesktopLifecycle(ctx, binding, changeListener) {
    ctx.inject(["profileContext", "connection"], (desktop) => {
        if (desktop.profileContext.name !== "desktop") return;
        const connection = desktop.connection;
        connection.fetch.register({
            path: PATH,
            methods: ["GET", "POST"],
            requestBody: "buffered",
            async fetch(request) {
                const admission = connection.admit(request);
                if (!admission.peer || admission.peer !== connection.browserPeer
                    || admission.peer.principal.kind !== "owner") {
                    return reply(admission.rejection ?? 403, "Open the enrolled DSH Desktop window.");
                }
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
                const [status, message] = await changeListener(action, request.signal);
                return reply(status, message);
            },
        });
    });
}
