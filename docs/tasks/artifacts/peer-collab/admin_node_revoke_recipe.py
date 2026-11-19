#!/usr/bin/env python3
"""Recover the four original R0749 node-revocation experiment cases."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import between, replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_node_revoke_retirement.rs'
MODULE = 'admin_node_revoke_retirement'


def experiment_source(authored):
    text = authored.decode()
    terminal = '// A live Shared target holder must block the final revocation for a Human and\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later guard-mode control boundary required')
    text = text[:text.index(terminal)]
    for checked, original in (
            ('#[derive(Debug, serde::Serialize)]\nstruct Wait', '#[derive(Debug)]\nstruct Wait'),
            ('#[derive(Debug, PartialEq, serde::Serialize)]\nstruct Snapshot',
             '#[derive(Debug, PartialEq)]\nstruct Snapshot')):
        text = replace_one(text, checked, original)
    observation = between(text, '    eprintln!(\n        "ADMIN_NODE_REVOKE_JSON {}",\n',
                          '    assert_eq!(\n        after.source, before.source,\n')
    return replace_one(text, observation, '').encode()


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0282', authored_unit='REASONBRAID-REPAIR-0749',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
