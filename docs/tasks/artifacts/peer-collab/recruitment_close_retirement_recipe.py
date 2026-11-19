#!/usr/bin/env python3
"""Recover the five original close-principal retirement controls from R0734."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import between, replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_close_role_retirement_coordination.rs'
MODULE = 'recruitment_close_role_retirement_coordination'


def experiment_source(authored):
    text = replace_one(authored.decode(),
        '//! Closing-principal retirement controls, owned by PEER-COLLAB .18.2.\n',
        '//! Immutable closing-principal retirement baseline, owned by PEER-COLLAB .18.1.\n')
    text = replace_one(text, 'owned closing-principal control', 'owned closing-principal baseline')
    later = between(text,
        '/// Scope overflow still writes close admissions, so its bounded refusal context\n',
        '#[tokio::test]\nasync fn live_foreign_initiator_closes_with_two_admissions() {\n')
    return replace_one(text, later, '').encode()


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0280', authored_unit='REASONBRAID-REPAIR-0734',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append')


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
