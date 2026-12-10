"""Exercise ReasonBraid's session menu in the stock DSH Desktop renderer."""

from contextlib import contextmanager
import json
from urllib.error import HTTPError
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, urlopen

from probe_claude_cli_mailbox_wake import wait_for
from probe_claude_mailbox_wake import require
from probe_dsh_desktop_lifecycle import desktop_executable, desktop_process
from probe_dsh_mailbox_pairing import PAIRING


PACKAGE = "reasonbraid-dsh-desktop-owner-fixture"
HOST = '''import { appendFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
export const inject = ["agents", "agentLoop", "connection", "webServer"];
export function apply(ctx, { audit, session, action, cli }) {
    const note = value => appendFileSync(audit, JSON.stringify(value) + "\\n", { mode: 0o600 });
    const connection = ctx.connection;
    const path = '/api/reasonbraid-desktop-fixture';
    let ready = false;
    Object.assign(process.env, cli);
    ctx.on('connection/request', async (request, response, next) => {
        const url = new URL(request.url, 'http://localhost');
        await next();
        if (url.pathname === '/api/reasonbraid-mailbox' && request.method === 'POST'
            && url.searchParams.get('session') === session) {
            note({ event: 'action', status: response.statusCode });
        }
    });
    connection.fetch.register({
        path, methods: ['GET'], requestBody: 'buffered',
        async fetch(request) {
            if (connection.admit(request).peer !== connection.browserPeer) return new Response(null, { status: 403 });
            if (!ready) return new Response(null, { status: 409 });
            return Response.json({ session, action });
        },
    });
    void ctx.agents.resume({ resumeSessionId: session }).then(({ agent }) => {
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
            inject: ['contextMenus'],
            apply(ctx) {
                async function exercise() {
                    const config = await until(async () => {
                        const response = await fetch('./api/reasonbraid-desktop-fixture');
                        return response.ok ? response.json() : undefined;
                    });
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
                    const label = ['return', 'manual-stop'].includes(config.action) ? restore : release;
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


def probe_desktop_owner(bundle, work, env, config, policy_patch, cli, arrive, requests):
    session = config["session"]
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

    def from_audit(audit, event):
        records = [json.loads(row) for row in audit.read_text().splitlines()] if audit.is_file() else []
        failure = next((row for row in records if row["event"] == "failure"), None)
        require(failure is None, failure["message"] if failure else "Desktop Host failed.")
        return next((row for row in records if row["event"] == event), None)

    @contextmanager
    def connected(action):
        audit = work / f"{action}.jsonl"
        fixture_config = {
            "session": session, "audit": str(audit), "action": action,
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

    def assert_action(audit, status_code):
        response = wait_for(lambda: from_audit(audit, "action"), "the real Desktop menu action", timeout=24)
        require(response["status"] == status_code, f"The Desktop menu returned HTTP {response['status']}.")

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

    with connected("return") as (audit, _):
        assert_action(audit, 200)
        require(registration() not in {None, original}, "The Desktop returned without a replacement listener.")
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
