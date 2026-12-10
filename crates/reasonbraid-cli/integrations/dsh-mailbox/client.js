globalThis.__ModuleLoader__.load({
    id: "reasonbraid-dsh-mailbox",
    factory() {
        function mailboxUrl(sessionId) {
            const url = new URL("./api/reasonbraid-mailbox", document.baseURI);
            url.searchParams.set("session", sessionId);
            return url;
        }

        function submit(url, action, signal) {
            return fetch(url, {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ action }),
                signal: AbortSignal.any([signal, AbortSignal.timeout(25000)]),
            });
        }

        return {
            inject: ["contextMenus"],
            apply(ctx) {
                const desktop = location.protocol === "dsh-app:" && location.hostname === "app";
                if (!desktop && !["http:", "https:"].includes(location.protocol)) return;
                let selection;

                function observeReturn(ctx) {
                    const main = ctx.uiSession.adapter.current;
                    const panel = ctx.layout.panelInfo;

                    function considerReturn() {
                        if (!selection || selection.requested || document.visibilityState !== "visible"
                            || panel.getSnapshot().activePanelId !== null) return;
                        const snapshot = selection.session.getSnapshot();
                        if (snapshot.openState !== "open" || snapshot.removed || snapshot.subagent) return;
                        selection.requested = true;
                        void submit(mailboxUrl(snapshot.sessionId), "return", selection.abort.signal)
                            .then(response => response.body?.cancel())
                            .catch(() => {
                                // The explicit mailbox controls remain available if the request cannot settle.
                            });
                    }

                    function updateSelection() {
                        const id = main.getSnapshot().key;
                        const session = typeof id === "string" ? ctx.sessions.binding(id)?.session : undefined;
                        if (selection?.session !== session) {
                            selection?.abort.abort();
                            selection?.unsubscribe();
                            selection = session && {
                                session, abort: new AbortController(), requested: false,
                                unsubscribe: session.subscribe(considerReturn),
                            };
                        }
                        considerReturn();
                    }

                    const unsubscribeMain = main.subscribe(updateSelection);
                    const unsubscribePanel = panel.subscribe(considerReturn);
                    document.addEventListener("visibilitychange", considerReturn);
                    updateSelection();
                    return () => {
                        unsubscribeMain();
                        unsubscribePanel();
                        document.removeEventListener("visibilitychange", considerReturn);
                        selection?.abort.abort();
                        selection?.unsubscribe();
                        selection = undefined;
                    };
                }

                ctx.inject(["sessions", "uiSession", "layout"], (browser) => {
                    browser.effect(() => observeReturn(browser));
                });
                if (!desktop) return;

                const menus = ctx.contextMenus;
                const lifetime = new AbortController();
                ctx.effect(() => () => lifetime.abort());

                async function change(url, action) {
                    if (action === "leave" && selection?.session.getSnapshot().sessionId === url.searchParams.get("session")) {
                        selection.requested = true;
                        selection.abort.abort();
                    }
                    try {
                        const response = await submit(url, action, lifetime.signal);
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
                        const url = mailboxUrl(sessionId);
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
