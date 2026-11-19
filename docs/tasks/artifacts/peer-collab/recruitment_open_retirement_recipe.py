#!/usr/bin/env python3
"""Recover the original trusted-service open role-retirement experiment."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_open_role_retirement_coordination.rs'
MODULE = 'recruitment_open_role_retirement_baseline'


def experiment_source(authored):
    text = authored.decode()
    for checked, original in (
            ('//! Ordinary guarded-open controls adapted from the immutable historical producer.\n',
             '//! Temporary trusted-service baseline for a principal routed from another tenant.\n'),
            ('use super::recruitment_guards::tenant_transaction;\n',
             '#[allow(dead_code)]\n#[path = "../../src/authority/transaction.rs"]\nmod tenant_transaction;\n'),
            ('pub(super) async fn issue_for_foreign_role(', 'async fn issue_for_foreign_role('),
            ('format!("grt_open_role_route_{}_{role}", call.thread_id)',
             'format!("grt_open_role_route_{}", call.thread_id)'),
            ('owned cross-tenant role coordination', 'owned cross-tenant role baseline'),
            ('open role retirement coordination', 'open role retirement baseline'),
            ('            assert!(\n                during.invitations.is_empty(),\n'
             '                "provisional admission is not visible"\n            );\n',
             '            assert_invitation(&during, &grant, &actor);\n')):
        text = replace_one(text, checked, original)
    return text.encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0727', authored_unit='REASONBRAID-REPAIR-0730',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
