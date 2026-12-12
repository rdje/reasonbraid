"""Exercise ReasonBraid's session menu in the stock DSH Desktop renderer."""

from contextlib import contextmanager
import json
from urllib.error import HTTPError
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, urlopen

from probe_claude_cli_mailbox_wake import wait_for
from probe_claude_mailbox_wake import no_provider_request, provider_request, require
from probe_dsh_desktop_lifecycle import desktop_executable, desktop_process
from probe_dsh_mailbox_pairing import PAIRING


PACKAGE = "reasonbraid-dsh-desktop-owner-fixture"
HOST = '''import { appendFileSync, existsSync } from "node:fs";
import { randomUUID } from "node:crypto";
export const inject = ["agents", "agentLoop", "connection", "webServer"];
export function apply(ctx, { audit, session, other, action, returnGate, cli }) {
    const note = value => appendFileSync(audit, JSON.stringify(value) + "\\n", { mode: 0o600 });
    const connection = ctx.connection;
    const path = '/api/reasonbraid-desktop-fixture';
    let ready = false;
    let actionCount = 0;
    let paired;
    let prompted = false;
    Object.assign(process.env, cli);
    if (action === 'native-interruption') {
        ctx.on('session/event', (native, event) => {
            if (native.id === session && event.type === 'turn/end' && event.data.reason.kind === 'error') {
                note({ event: 'native-end', turn: event.data.turn, code: event.data.reason.error.code });
            }
        });
    }
    ctx.on('connection/request', async (request, response, next) => {
        const url = new URL(request.url, 'http://localhost');
        await next();
        if (url.pathname === '/api/reasonbraid-mailbox' && request.method === 'POST'
            && url.searchParams.get('session') === session) {
            actionCount += 1;
            note({ event: 'action', status: response.statusCode });
        }
    });
    connection.fetch.register({
        path, methods: ['GET', 'POST'], requestBody: 'buffered',
        async fetch(request) {
            if (connection.admit(request).peer !== connection.browserPeer) return new Response(null, { status: 403 });
            if (!ready) return new Response(null, { status: 409 });
            if (request.method === 'POST' && action === 'automatic-return') {
                const info = await request.json();
                note(info);
                return new Response(null, { status: 204 });
            }
            if (request.method === 'POST' && action === 'native-interruption') {
                if (prompted) return new Response(null, { status: 409 });
                prompted = true;
                paired.followup({ id: randomUUID(), role: 'user', source: { kind: 'reasonbraid-desktop-fixture' },
                    content: [{ type: 'text', text: 'Read the fixture greeting.' }] });
                return new Response(null, { status: 204 });
            }
            return Response.json({ session, other, action, actionCount, selectExact: existsSync(returnGate) });
        },
    });
    void ctx.agents.resume({ resumeSessionId: session }).then(({ agent }) => {
        paired = agent;
        if (action === 'busy') {
            const id = randomUUID();
            agent.send({ id, role: 'user', source: { kind: 'reasonbraid-desktop-fixture' },
                content: [{ type: 'text', text: 'Pending native fixture input' }] }, 'next-turn', false);
            if (!agent.inbox.nextTurn.some(message => message.id === id)) {
                throw new Error('The exact native session did not retain the fixture input.');
            }
        }
        ready = true;
        note({ event: 'host', origin: ctx.webServer.getOrigin() });
    }).catch(error => note({ event: 'failure', message: error.message }));
}
'''

CLIENT = '''globalThis.__ModuleLoader__.load({
    id: 'reasonbraid-dsh-desktop-owner-fixture',
    factory() {
        const release = 'Take mailbox offline';
        const restore = 'Resume mailbox listener';
        const wait = () => new Promise(resolve => setTimeout(resolve, 125));
        async function until(find) {
            for (let attempt = 0; attempt < 120; attempt += 1) {
                const result = await find();
                if (result) return result;
                await wait();
            }
            throw new Error('The native mailbox menu fixture did not become ready.');
        }
        return {
            inject: ['contextMenus', 'sessions', 'uiWorkspace'],
            apply(ctx) {
                async function exercise() {
                    async function readConfig() {
                        const response = await fetch('./api/reasonbraid-desktop-fixture');
                        return response.ok ? response.json() : undefined;
                    }
                    const config = await until(readConfig);
                    if (config.action === 'native-interruption') {
                        await until(() => ctx.sessions.list.getSnapshot().byId[config.session]);
                        ctx.uiWorkspace.openSession(config.session);
                        await until(() => document.visibilityState === 'visible'
                            && ctx.sessions.binding(config.session)?.session.getSnapshot().openState === 'open');
                        const response = await fetch('./api/reasonbraid-desktop-fixture', { method: 'POST' });
                        if (!response.ok) throw new Error('The paired Desktop fixture prompt was rejected.');
                        return;
                    }
                    if (config.action === 'automatic-return') {
                        const report = info => fetch('./api/reasonbraid-desktop-fixture', {
                            method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(info),
                        });
                        try {
                            await until(() => {
                                const { byId } = ctx.sessions.list.getSnapshot();
                                return byId[config.session] && byId[config.other];
                            });
                            ctx.uiWorkspace.openSession(config.other);
                            const reference = ctx.sessions.retain(config.session, { source: 'workspaceOperation' });
                            try {
                                await reference.ready;
                                await report({ event: 'background-open' });
                                await until(() => document.visibilityState === 'visible'
                                    && ctx.sessions.binding(config.other)?.session.getSnapshot().openState === 'open');
                                await report({ event: 'background-ready' });
                                await until(async () => (await readConfig())?.selectExact);
                                ctx.uiWorkspace.openSession(config.session);
                            } finally {
                                reference.release();
                            }
                        } catch (error) {
                            await report({ event: 'failure', message: `${error.message} (${document.visibilityState}, `
                                + `${ctx.sessions.binding(config.other)?.session.getSnapshot().openState})` });
                        }
                        return;
                    }
                    if (['leave-again', 'manual-stop'].includes(config.action)) {
                        await until(() => ctx.sessions.list.getSnapshot().byId[config.session]);
                        ctx.uiWorkspace.openSession(config.session);
                        if (config.action === 'manual-stop') return;
                        await until(async () => (await readConfig())?.actionCount);
                    }
                    const target = sessionId => ({ kind: 'session', value: { sessionId, displayTitle: 'Mailbox fixture' } });
                    const unrelated = ctx.contextMenus.resolve(target('unrelated-fixture-session'));
                    try {
                        await unrelated.ready;
                        if (unrelated.source.getSnapshot().some(row => [release, restore].includes(row.label))) {
                            throw new Error('An unrelated session advertised the mailbox actions.');
                        }
                    } finally {
                        unrelated.dispose();
                    }
                    if (config.action === 'disconnect') return;
                    const label = config.action === 'return' ? restore : release;
                    ctx.contextMenus.open(target(config.session), { x: 120, y: 120 });
                    const row = await until(() => Array.from(document.querySelectorAll('[role="menuitem"]'))
                        .find(item => item.textContent.trim() === label));
                    row.click();
                }
                void exercise().catch(error => console.error('Desktop owner fixture:', error));
            },
        };
    },
});
'''


def probe_desktop_owner(bundle, work, env, config, policy_patch, other, cli, arrive, requests,
                        *, terminal_interruption=False):
    session = config["session"]
    require(other is not None and other != session, "The Desktop control needs a separate native session.")
    return_gate = work / "allow-exact-selection"
    executable, _ = desktop_executable(bundle)
    fixture = work / "desktop-owner-fixture"
    fixture.mkdir(mode=0o700)
    (fixture / "package.json").write_text(json.dumps({
        "name": PACKAGE, "version": "1.0.0", "type": "module",
        "exports": {".": "./host.mjs", "./client": "./client.js"},
        "dsh": {"client": {"platform": "web", "inject": ["@deepseek-ai/dsh-client-ui-context-menu"]}},
    }), encoding="utf-8")
    (fixture / "host.mjs").write_text(HOST, encoding="utf-8")
    (fixture / "client.js").write_text(CLIENT, encoding="utf-8")
    profile = work / "profile/profiles/desktop"
    profile.mkdir(parents=True, mode=0o700)

    def status():
        return json.loads(cli("status", "--owner", "--stream"))

    def registration():
        worker = (status().get("owner") or {}).get("worker") or {}
        return worker.get("registration")

    def released(previous):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": previous, "native": {"harness": "dsh", "session": session},
        }

    def from_audit(audit, event, occurrence=0):
        records = [json.loads(row) for row in audit.read_text().splitlines()] if audit.is_file() else []
        failure = next((row for row in records if row["event"] == "failure"), None)
        require(failure is None, failure["message"] if failure else "Desktop Host failed.")
        events = [row for row in records if row["event"] == event]
        return events[occurrence] if occurrence < len(events) else None

    @contextmanager
    def connected(action):
        audit = work / f"{action}.jsonl"
        fixture_config = {
            "session": session, "other": other, "audit": str(audit), "action": action, "returnGate": str(return_gate),
            "cli": {key: env[key] for key in ("PATH", "REASONBRAID_CLI_STATE", "REASONBRAID_SERVER")},
        }
        (profile / "cordis.patch.yml").write_text(policy_patch.read_text()
            + f"    - id: rb-desktop-pairing\n      name: {json.dumps(PAIRING.as_uri())}\n"
              f"      config: {json.dumps(config)}\n"
              f"    - id: rb-desktop-fixture\n      name: {json.dumps((fixture / 'host.mjs').as_uri())}\n"
              f"      config: {json.dumps(fixture_config)}\n", encoding="utf-8")
        with desktop_process(executable, env, work, action):
            boot = wait_for(lambda: from_audit(audit, "host"), "the enrolled DSH Desktop Host", timeout=26)
            origin = urlsplit(boot["origin"])
            require(origin.scheme == "http" and origin.hostname == "127.0.0.1" and origin.port is not None,
                    "The isolated Desktop Host must use loopback.")
            yield audit, boot["origin"]

    def assert_action(audit, status_code, occurrence=0):
        response = wait_for(lambda: from_audit(audit, "action", occurrence), "the real Desktop owner action", timeout=24)
        require(response["status"] == status_code, f"The Desktop menu returned HTTP {response['status']}.")

    if terminal_interruption:
        def interruption():
            return json.loads(cli("status", "--harness")).get("dsh_terminal", {}).get("last_native_interruption")

        def refusals():
            return json.loads(cli("dsh-refusals"))["alerts"]

        require(interruption() is None and refusals() == [],
                "A new Desktop mailbox already reports an interruption.")
        with connected("native-interruption") as (audit, _):
            provider_request(requests, "refusal")
            native = wait_for(lambda: from_audit(audit, "native-end"), "the exact native Desktop refusal")
            retained = wait_for(interruption, "the paired Desktop interruption report")
            require(native["code"] == "CONTENT_REFUSED"
                    and retained.keys() == {"outcome", "code", "turn", "source", "observed_at"}
                    and retained["outcome"] == "error" and retained["code"] == native["code"]
                    and retained["source"] == "turn/end" and retained["turn"] == native["turn"] > 0,
                    "The paired Desktop report did not match the exact native terminal turn.")
            alerts = refusals()
            require(len(alerts) == 1 and alerts[0]["session_id"] == session
                    and alerts[0]["turn"] == native["turn"] and alerts[0]["observed_at"] == retained["observed_at"],
                    "The paired Desktop refusal was not recorded in the shared history.")
        require(interruption() == retained and refusals() == alerts,
                "Closing Desktop changed the retained native interruption or alert.")
        no_provider_request(requests)
        return

    original = wait_for(registration, "the paired listener registration")
    with connected("disconnect") as (_, origin):
        outsider = Request(f"{origin}/api/reasonbraid-mailbox?{urlencode({'session': session})}",
                           data=b'{"action":"leave"}', headers={"Content-Type": "application/json"})
        try:
            with urlopen(outsider, timeout=6):
                raise RuntimeError("The Desktop route allowed an unauthenticated listener action.")
        except HTTPError as error:
            require(error.code == 401, "The Desktop route did not require a valid owner credential.")
    require(registration() == original, "Dropping the Desktop connection changed the listener.")

    with connected("leave") as (audit, _):
        assert_action(audit, 200)
        wait_for(lambda: released(original), "the retained intentional Desktop exit")
        queued = arrive()
        require(released(original), "Queued mail overrode the retained Desktop exit.")

    with connected("automatic-return") as (audit, _):
        wait_for(lambda: from_audit(audit, "background-ready"), "an unrelated visible selection and background history")
        require(released(original) and from_audit(audit, "action") is None,
                "A background history read restored the listener without selecting the paired conversation.")
        return_gate.touch()
        assert_action(audit, 200)
        require(registration() not in {None, original}, "Visible exact selection did not restore the Desktop listener.")

    replacement = registration()
    with connected("leave-again") as (audit, _):
        assert_action(audit, 409)
        assert_action(audit, 200, occurrence=1)
        wait_for(lambda: released(replacement), "the retained exit from the already selected conversation")
        require(from_audit(audit, "action", occurrence=2) is None,
                "An unchanged visible selection immediately returned its own listener.")
    with connected("return") as (audit, _):
        assert_action(audit, 200)
        require(registration() not in {None, replacement}, "The Desktop returned without a replacement listener.")
        require(queued in [item["message_id"] for item in json.loads(cli("--json", mailbox_command="inbox"))["messages"]],
                "The revived Desktop listener lost queued mail.")

    replacement = registration()
    with connected("busy") as (audit, _):
        assert_action(audit, 409)
        require(registration() == replacement, "The Desktop action displaced a listener while native input was queued.")

    cli("stop")
    wait_for(lambda: not status()["owned"], "the manual Desktop listener stop")
    with connected("manual-stop") as (audit, _):
        assert_action(audit, 409)
        require(not status()["owned"] and status().get("session_exit") is None,
                "The Desktop action overrode an operator stop.")
    require(requests.empty(), "The Desktop controls started unexpected model work.")
