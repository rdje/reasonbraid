async function showMailboxActivity($, cwd, options) {
    const managed = options.source === "managed";
    const argv = managed ? ["rb", "mailbox", "listener", "follow"] : ["rb", "mailbox", "listen", "--text"];
    argv.push("--activity", options.verbosity ?? "normal");
    if (options.role) {
        argv.push("--as", options.role);
    }

    let pending = "";
    const child = $.process.spawn({ argv, cwd, sandbox: true });
    for await (const chunk of child) {
        if (chunk.stream !== "stdout") {
            continue;
        }
        const lines = (pending + chunk.text).split("\n");
        pending = lines.pop();
        for (const line of lines) {
            if (line.length === 0) {
                continue;
            }
            if (line.length > 240 || /\p{Cc}/u.test(line)) {
                throw new Error("Invalid mailbox activity text");
            }
            $.ui.log(line);
        }
        if (pending.length > 240) {
            throw new Error("Mailbox activity line exceeds the size limit");
        }
    }
    const component = managed ? "activity display" : "mailbox listener";
    $.ui.log(`ReasonBraid ${component} exited. Check the saved mailbox and listener status.`);
}

export function register(on, options) {
    on("session.start", async ($, event, next) => {
        const started = await next(event);
        if (event.isInteractive && event.surface === "terminal") {
            // Claude Code owns the child until its stream ends or the mod unloads.
            void showMailboxActivity($, started.cwd, options).catch(() => {
                $.ui.log("ReasonBraid mailbox activity unavailable. Check rb and the saved mailbox.");
            });
        }
        return started;
    });
}
