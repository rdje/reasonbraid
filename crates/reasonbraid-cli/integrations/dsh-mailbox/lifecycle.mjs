import { execFile } from "node:child_process";
import { promisify } from "node:util";

const exec = promisify(execFile);
const REGISTRATION = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;
const OPEN_SESSION = "Open the enrolled DSH session first.";

export function listenerLifecycle(binding, owner) {
    const { cwd, role, session } = binding;
    const native = ["--native-session", `dsh:${session}`];
    let changing = false;

    function listener(command, args, signal) {
        return exec("rb", ["mailbox", "listener", command, "--as", role, ...args], {
            cwd, signal, timeout: 10000, maxBuffer: 128 * 1024,
        });
    }

    async function status(signal) {
        const { stdout } = await listener("status", ["--owner", "--stream"], signal);
        return JSON.parse(stdout);
    }

    return async (action, signal) => {
        if (action !== "leave" && action !== "return") return [400, "Choose a mailbox action."];
        if (changing) return [409, "A mailbox listener change is in progress."];
        const agent = owner.current();
        if (!agent) return [409, OPEN_SESSION];
        changing = true;
        try {
            const report = await status(signal);
            signal.throwIfAborted();
            if (agent !== owner.current()) return [409, OPEN_SESSION];
            if (action === "leave") {
                const phase = owner.phase();
                if (phase === "busy" || phase === "approval") {
                    return [409, "Finish the current DSH turn or approval before going offline."];
                }
                const registration = report.owner?.worker?.registration;
                const gap = report.supervisor_gap;
                let guard;
                if (REGISTRATION.test(registration ?? "")) {
                    guard = ["--if-registration", registration];
                } else if (REGISTRATION.test(gap?.generation ?? "")
                    && (gap.last_worker_registration === null || REGISTRATION.test(gap.last_worker_registration ?? ""))) {
                    guard = ["--if-supervisor-generation", gap.generation];
                    if (gap.last_worker_registration !== null) {
                        guard.push("--if-last-worker-registration", gap.last_worker_registration);
                    }
                } else {
                    return [409, "The enrolled mailbox has no current listener worker or supervisor to stop."];
                }
                const { stdout } = await listener("stop", ["--session-exit", ...guard, ...native], signal);
                return JSON.parse(stdout).stop_requested
                    ? [200, "ReasonBraid is taking this mailbox listener offline."]
                    : [409, "The listener changed before the request. Check its current state and retry."];
            }
            const exit = report.session_exit;
            if (!REGISTRATION.test(exit?.registration ?? "") || exit.native?.harness !== "dsh"
                || exit.native.session !== session) {
                return [409, "There is no matching intentional exit to resume."];
            }
            await listener("start", ["--if-exit-registration", exit.registration, ...native], signal);
            const current = await status(signal);
            return current.stream === "ready" && current.owned && !current.session_exit
                ? [200, "The ReasonBraid mailbox listener is online."]
                : [409, "The listener could not resume from this exit."];
        } catch {
            return [503, "ReasonBraid could not finish the listener change."];
        } finally {
            changing = false;
        }
    };
}
