globalThis.__ModuleLoader__.load({
    id: "reasonbraid-dsh-mailbox",
    factory() {
        return {
            inject: ["contextMenus"],
            apply(ctx) {
                if (location.protocol !== "dsh-app:" || location.hostname !== "app") return;
                const menus = ctx.contextMenus;
                const lifetime = new AbortController();
                ctx.effect(() => () => lifetime.abort());

                async function change(url, action) {
                    const signal = AbortSignal.any([lifetime.signal, AbortSignal.timeout(25000)]);
                    try {
                        const response = await fetch(url, {
                            method: "POST",
                            headers: { "Content-Type": "application/json" },
                            body: JSON.stringify({ action }),
                            signal,
                        });
                        const result = await response.json();
                        if (!lifetime.signal.aborted) menus.notify(result.message, response.ok);
                    } catch {
                        if (!lifetime.signal.aborted) {
                            menus.notify("ReasonBraid could not confirm the listener change.", false);
                        }
                    }
                }

                ctx.effect(() => menus.register({
                    id: "reasonbraid.mailbox",
                    target: "session",
                    order: 550,
                    async resolve({ sessionId }, signal) {
                        const url = new URL("./api/reasonbraid-mailbox", document.baseURI);
                        url.searchParams.set("session", sessionId);
                        const response = await fetch(url, { signal });
                        if (!response.ok) return [];
                        return [
                            { id: "leave", label: "Take mailbox offline", run: () => change(url, "leave") },
                            { id: "return", label: "Resume mailbox listener", run: () => change(url, "return") },
                        ];
                    },
                }));
            },
        };
    },
});
