#!/usr/bin/env python3
"""Recover DOC0293's original possible-duplicate replay experiment source."""
from pathlib import Path
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_duplicate_replay_retirement.rs'
MODULE = 'admin_duplicate_replay_retirement'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later duplicate-replay Shared-holder boundary required')
    text = text[:text.index(terminal)]
    for call, count in (('breaker(&client, &base, path, &b.role, body)', 1),
                        ('spawn_request(&client, &base, path, &b.role, body)', 2)):
        if text.count(call) != count:
            raise ValueError('exact three original request-borrow restoration sites required')
        text = text.replace(call, call.replace('base, path', 'base, &path'))
    return text.encode()


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0292', authored_unit='REASONBRAID-REPAIR-0756',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
