#!/usr/bin/env python3
"""Recover the four original R0737 foreign-administrator retirement controls."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/retirement.rs'
FIXTURE = 'crates/reasonbraid-server/tests/support/admin_role_retirement.rs'
MODULE = 'admin_role_retirement_baseline'


def experiment_source(authored):
    text = replace_one(authored.decode(),
        '//! Ordinary public privileged-caller controls, promoted by PEER-COLLAB .20.2.\n'
        '//! The immutable R0737 producer remains archived at its named baseline.\n',
        '//! Temporary public privileged-caller baseline, owned by PEER-COLLAB .20.1.\n')
    for checked, original in (
            ('            &[(tenant, tenant_transaction::GuardMode::Shared)],\n',
             '            &[(tenant, tenant_transaction::GuardMode::Exclusive)],\n'),
            ('.fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Shared)?)',
             '.fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Exclusive)?)')):
        text = replace_one(text, checked, original)
    later = '\n/// The principal and target scopes coincide: Exclusive must remain the final\n'
    if text.count(later) != 1:
        raise ValueError('one exact later self-retirement/reason control boundary required')
    return text[:text.index(later)].encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0736', authored_unit='REASONBRAID-REPAIR-0738',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=False, main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
