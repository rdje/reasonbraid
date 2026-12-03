import { expect, test } from "claude-code/testing";

const options = { role: "reviewer", verbosity: "verbose" };

test("displays split listener output after the terminal starts", { options }, async ($, on) => {
    const cwd = ".";
    const startDelivery = Promise.withResolvers<void>();
    const displayedExit = Promise.withResolvers<void>();
    const lines: string[] = [];

    on("session.start", (_context, event) => ({ cwd: event.cwd }));
    on("process.spawn", async function* (_context, request) {
        expect(request.argv).toEqual([
            "rb", "mailbox", "listen", "--text", "--activity", "verbose", "--as", "reviewer",
        ]);
        expect(request.cwd).toEqual(cwd);
        expect(request.sandbox).toEqual(true);
        await startDelivery.promise;
        yield { stream: "stdout", text: "ReasonBraid mailbox " };
        yield { stream: "stderr", text: "Private diagnostic\n" };
        yield { stream: "stdout", text: "updated. 1 waiting.\n" };
        return { value: { code: 0, signal: null } };
    });
    on("ui.log", (_context, event) => {
        lines.push(event.text);
        if (lines.length === 2) {
            displayedExit.resolve();
        }
        return { value: undefined };
    });

    const started = await $.session.start({ cwd, surface: "terminal", isInteractive: true });
    expect(started.cwd).toEqual(cwd);
    expect(lines).toEqual([]);
    startDelivery.resolve();
    await displayedExit.promise;
    expect(lines).toEqual([
        "ReasonBraid mailbox updated. 1 waiting.",
        "ReasonBraid mailbox listener exited. Check the saved mailbox and listener status.",
    ]);
});
