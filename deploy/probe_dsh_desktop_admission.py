#!/usr/bin/env python3
"""Verify a harmless owner-only route from the official macOS DSH Desktop renderer."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from probe_claude_cli_mailbox_wake import wait_for
from probe_claude_mailbox_wake import ROOT, local_directory, require
from probe_dsh_desktop_lifecycle import desktop_bundle, desktop_executable, desktop_process
from probe_dsh_mailbox_wake import dsh_environment


PACKAGE = "reasonbraid-dsh-desktop-admission-fixture"
HOST = '''import { appendFileSync } from "node:fs";
export const inject = ["connection", "webServer"];
export function apply(ctx, { audit }) {
    const note = value => appendFileSync(audit, JSON.stringify(value) + "\\n", { mode: 0o600 });
    const route = '/api/reasonbraid-admission-fixture';
    const connection = ctx.connection;

    async function checkOtherCallers() {
        const url = new URL(route, ctx.webServer.getOrigin());
        if (url.protocol !== 'http:' || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) {
            throw new Error('The isolated Desktop Host must use loopback.');
        }
        const connect = new URL(connection.authenticatedUrl(url.origin));
        connect.pathname = '/connect';
        const grant = await fetch(connect, { redirect: 'manual', signal: AbortSignal.timeout(3000) });
        const cookie = grant.headers.get('set-cookie')?.split(';', 1)[0];
        if (grant.status !== 302 || !cookie) throw new Error('The independent API caller could not authenticate.');
        const headers = { host: url.host, cookie };
        const apiOwner = connection.admit({ headers }).peer;
        const callers = await Promise.all([
            fetch(url, { method: 'POST', signal: AbortSignal.timeout(3000) }),
            fetch(url, { method: 'POST', signal: AbortSignal.timeout(3000), headers }),
        ]);
        note({ event: 'controls', unauthenticated: callers[0].status, api: callers[1].status,
            apiIsIndependentOwner: apiOwner?.principal.kind === 'owner' && apiOwner !== connection.browserPeer });
    }

    connection.fetch.register({
        path: route,
        methods: ['POST'],
        requestBody: 'buffered',
        async fetch(request) {
            const { peer } = connection.admit(request);
            if (!peer || peer !== connection.browserPeer || peer.principal.kind !== 'owner') {
                return new Response(null, { status: 403 });
            }
            const { observation } = await request.json();
            if (observation !== 'desktop-renderer') return new Response(null, { status: 400 });
            note({ event: 'accepted', observation });
            void checkOtherCallers().catch(error => note({ event: 'failure', message: error.message }));
            return Response.json({ accepted: true });
        },
    });
}
'''

CLIENT = '''globalThis.__ModuleLoader__.load({
    id: 'reasonbraid-dsh-desktop-admission-fixture',
    factory() {
        return {
            inject: ['connection'],
            apply() {
                const target = new URL('./api/reasonbraid-admission-fixture', document.baseURI);
                void fetch(target, {
                    method: 'POST', headers: { 'content-type': 'application/json' },
                    body: JSON.stringify({ observation: 'desktop-renderer' }),
                    signal: AbortSignal.timeout(6000),
                }).then(response => {
                    if (!response.ok) console.error('Desktop admission fixture failed', response.status);
                }).catch(error => console.error('Desktop admission fixture failed', error));
            },
        };
    },
});
'''


def probe(bundle, work):
    env = dsh_environment(work, 1)
    fixture = work / "plugin"
    fixture.mkdir(mode=0o700)
    manifest = {
        "name": PACKAGE,
        "version": "1.0.0",
        "type": "module",
        "exports": {".": "./host.mjs", "./client": "./client.js"},
        "dsh": {"client": {"platform": "web", "inject": ["@deepseek-ai/dsh-client-connection"]}},
    }
    (fixture / "package.json").write_text(json.dumps(manifest), encoding="utf-8")
    (fixture / "host.mjs").write_text(HOST, encoding="utf-8")
    (fixture / "client.js").write_text(CLIENT, encoding="utf-8")
    audit = work / "admission.jsonl"
    settings = {"audit": str(audit)}
    profile = work / "profile/profiles/desktop"
    profile.mkdir(parents=True, mode=0o700)
    (profile / "cordis.patch.yml").write_text(
        f"- insert:\n    - id: rb-desktop-admission-fixture\n"
        f"      name: {json.dumps((fixture / 'host.mjs').as_uri())}\n"
        f"      config: {json.dumps(settings)}\n", encoding="utf-8",
    )

    def recorded():
        return [json.loads(row) for row in audit.read_text().splitlines()] if audit.is_file() else []

    def control_result():
        return next((row for row in recorded() if row["event"] in {"controls", "failure"}), None)

    executable, version = desktop_executable(bundle)
    with desktop_process(executable, env, work, "admission"):
        result = wait_for(control_result, "the Desktop renderer and the two independent callers", timeout=25)
        require(result.get("event") != "failure", result.get("message", "The control failed."))
        require([row for row in recorded() if row["event"] == "accepted"] == [
            {"event": "accepted", "observation": "desktop-renderer"},
        ], "Only the stock renderer's request should have reached the fixture action.")
        require(result == {"event": "controls", "unauthenticated": 401, "api": 403,
                           "apiIsIndependentOwner": True}, f"Unexpected Desktop admission results: {result}")
    print(f"Stock DSH Desktop {version} authenticated its renderer through the public Host Fetch route.")
    print("The same route refused an unauthenticated caller (401) and a separate authenticated API owner (403).")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", required=True, type=Path, help="verified unpacked app path relative to the worktree")
    args = parser.parse_args()
    bundle = desktop_bundle(args.app)
    with TemporaryDirectory(prefix="da-", dir=local_directory(ROOT, "target")) as scratch:
        probe(bundle, Path(scratch))


if __name__ == "__main__":
    main()
