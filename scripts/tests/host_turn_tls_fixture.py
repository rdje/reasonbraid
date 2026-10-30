"""Fixed synthetic TLS fixture owned by the Rust host-turn integration test.

Only the fixture's loopback port and sanitized request/cleanup facts leave this
process. Its original stdin EOF owns shutdown; no detached server or raw secret
output. Material uses the public installed tool through existing monitored APIs.
"""
from pathlib import Path
import json
import os
import sys
import threading

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_inference_broker import strict_json
from harness_provider_credentials import ValidatedRequest
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_dependencies import PublicCommandCleanupPending
from harness_runtime_profile import relative_path
from probe_harness_provider_fixture import server
from probe_harness_provider_tls import material


def run(relative, mode):
    if mode not in ('positive', 'held', 'held-armed', 'actions', 'network-actions', 'redirect-canary', 'configuration-actions', 'unsupported-mcp', 'missing-task-answer', 'distinct-task-answers'):
        raise store.Refused('fixed TLS fixture mode required')
    relative_path(relative)
    with store.Directory.root() as root, root.walk(relative, private=True) as fixture:
        os.mkdir('tls', 0o700, dir_fd=fixture.fd)
        with fixture.walk('tls', private=True) as tls, \
                fixture.walk('attempts/worker', private=True) as work:
            try:
                material(tls)
            except monitor.CleanupPending as pending:
                # Keep original material/work custody until its exact child is
                # consumed, including a failed generation path. No PID fallback.
                PublicCommandCleanupPending(pending.child, tls).finish_before_unwind()
                raise store.Refused('fixture material cleanup was uncertain') from None
            work.create_file('certificate.pem', tls.read_file('certificate.pem', maximum=4096), maximum=4096)
            with QualifiedProviderProfile(relative+'/provider.json') as profile, \
                    fixture.walk('secrets', private=True) as secrets:
                raw = work.read_file('request.json', maximum=8192)
                request = ValidatedRequest(profile, json.dumps({
                    'version': 1, 'method': 'POST', 'path': '/v1/responses',
                    'body': strict_json(raw),
                }).encode())
                if request.encoded != raw:
                    raise store.Refused('canonical fixture request required')
                credential = strict_json(secrets.read_file('api-key.json', maximum=4096))
                value = credential['value']
                if type(value) is not str or not value.startswith('synthetic-node-'):
                    raise store.Refused('synthetic fixture credential required')
                arrival = threading.Event() if mode not in ('positive', 'actions', 'network-actions', 'redirect-canary', 'configuration-actions', 'unsupported-mcp', 'missing-task-answer', 'distinct-task-answers') else None
                release = threading.Event() if mode not in ('positive', 'actions', 'network-actions', 'redirect-canary', 'configuration-actions', 'unsupported-mcp', 'missing-task-answer', 'distinct-task-answers') else None
                redirect_port = None
                if mode == 'redirect-canary':
                    from probe_harness_action_fixture import read_canary_port
                    redirect_port = read_canary_port(work)
                action_mode = {'actions': 'filesystem', 'network-actions': 'network',
                               'configuration-actions': 'configuration', 'unsupported-mcp': 'unsupported-mcp'}.get(mode)
                with server(work, request, value, 'redirect' if mode == 'redirect-canary' else 'positive',
                            tls_directory=tls, redirect_port=redirect_port,
                            arrival=arrival, release=release, action_mode=action_mode,
                            missing_task_answer=mode == 'missing-task-answer',
                            distinct_task_answers=mode == 'distinct-task-answers') as (port, state):
                    print(json.dumps({'phase': 'ready', 'port': port}), flush=True)
                    try:
                        # VM startup precedes source Ready. The original caller
                        # arms only this fixed test phase; arrival/hold bounds
                        # remain3s/1s and EOF still releases on every failure.
                        if mode == 'held-armed' and sys.stdin.buffer.read(1) != b'A':
                            raise store.Refused('fixed fixture arm byte required')
                        if arrival is not None:
                            if not arrival.wait(3):
                                raise store.Refused('bounded actual POST arrival required')
                            print(json.dumps({'phase': 'post_arrived'}), flush=True)
                        if sys.stdin.buffer.read(1):
                            raise store.Refused('fixture shutdown requires EOF')
                    finally:
                        if release is not None:
                            release.set()
                print(json.dumps({'phase': 'stopped', 'state': state}), flush=True)


if __name__ == '__main__':
    try:
        if len(sys.argv) != 3 or not sys.flags.isolated or not sys.flags.no_site:
            raise store.Refused('fixed isolated fixture invocation required')
        run(sys.argv[1], sys.argv[2])
    except Exception as error:
        # Static type only: credential/request/OS diagnostics never enter logs.
        print(json.dumps({'phase': 'refused', 'error_type': type(error).__name__}), flush=True)
        raise SystemExit(1) from None
