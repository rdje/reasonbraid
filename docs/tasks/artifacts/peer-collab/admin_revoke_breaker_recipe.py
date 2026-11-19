#!/usr/bin/env python3
"""Compose the original R0744 four-verb fixture from authored repair sources."""
from pathlib import Path
import sys
import textwrap

from recruitment_close_guard_recipe import between, replace_one
import admin_revoke_breaker_inputs as inputs
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
REVOCATION = driver.SUPPORT + 'admin_revocation_retirement.rs'
BREAKER = driver.SUPPORT + 'admin_breaker_retirement.rs'
MODULE = 'admin_revoke_breaker_retirement'


def experiment_source(authored, additional):
    if set(additional) != {BREAKER}:
        raise ValueError('exact authored breaker companion required')
    text, breaker = authored.decode(), additional[BREAKER].decode()
    breaker_terminal = '\n#[tokio::test]\nasync fn i_same_tenant_role_keeps_exclusive_arm_and_reset_ordering() {'
    if breaker.count(breaker_terminal) != 1:
        raise ValueError('exact later breaker control boundary required')
    breaker = breaker[:breaker.index(breaker_terminal)].rstrip() + '\n'
    terminal = '\n#[tokio::test]\nasync fn i_self_revocation_keeps_the_strongest_target_mode() {'
    if text.count(terminal) != 1:
        raise ValueError('exact later revocation control boundary required')
    text = text[:text.index(terminal)].rstrip() + '\n'
    text = replace_one(text,
        '//! R0745 ordinary grant/boundary controls promoted from immutable R0744.\n'
        '//! The original four-verb producer stays archived at its named source.\n'
        '//! Exact waits and committed snapshots distinguish caller retirement from\n'
        '//! revocation of the authority selected in the administered tenant.\n',
        '//! R0744 immutable public baseline: the administered tenant is A; the role\n'
        '//! administrator lives in B. Ending A\'s selected authority is a different act\n'
        '//! from publicly retiring the caller in B. Every wait is observed in PostgreSQL.\n')
    text = replace_one(text, '    Boundary,\n}', '    Boundary,\n    Arm,\n    Reset,\n}')
    text = replace_one(text, '            Self::Boundary => "boundary_revoke",\n',
        '            Self::Boundary => "boundary_revoke",\n' +
        between(breaker, '            Self::Arm => "breaker_arm",\n', '        }\n    }\n    fn request('))
    requests = between(breaker, '            Self::Arm => (\n',
                       '        }\n    }\n}\n\n#[derive(Clone, Copy, Debug)]\nenum Order')
    text = replace_one(text, '        }\n    }\n}\n\n#[derive(Clone, Copy, Debug)]\nenum Order',
                       requests + '        }\n    }\n}\n\n#[derive(Clone, Copy, Debug)]\nenum Order')
    holder = between(text, 'struct HeldTarget {\n', 'async fn observe<T>(\n')
    text = replace_one(text, holder, '')
    if text.count('peer_admin_revocation_hold') != 5:
        raise ValueError('exact five scoped trigger identifiers required')
    text = text.replace('peer_admin_revocation_hold', 'peer_admin_revoke_breaker_hold')
    for prefix in ('ADMIN_REVOCATION_ISSUANCE ', 'ADMIN_REVOCATION '):
        text = replace_one(text, prefix, prefix.replace('ADMIN_REVOCATION', 'ADMIN_REVOKE_BREAKER'))
    breaker_target = between(breaker, '    let target = sqlx::query_scalar(', '    let epochs =')
    expression = breaker_target.removeprefix('    let target = ').rstrip()
    if not expression.endswith(';'):
        raise ValueError('complete authored breaker target expression required')
    expression = expression[:-1].splitlines()
    target = '        Verb::Arm | Verb::Reset => {\n            ' + expression[0] + '\n'
    target += '\n'.join('        ' + line for line in expression[1:]) + '\n        }\n'
    text = replace_one(text, '    };\n    let epochs =', target + '    };\n    let epochs =')
    setup = between(breaker, '    if matches!(verb, Verb::Reset) {\n', '    let before = snapshot(')
    text = replace_one(text, '    let before = snapshot(', setup + '    let before = snapshot(')
    text = replace_one(text,
        '            let holder = hold_target(&pool, a.tenant.parse().unwrap()).await;\n'
        '            let holder_pid = holder.backend;\n', inputs.QUEUED_HOLDER)
    text = replace_one(text, '            let released = holder.release().await;\n',
                       '            holder.release().await;\n')
    text = replace_one(text, '            released.expect("canonical target holder consumed before assertions");\n', '')
    refusals = between(text, '            assert!(\n                result.1.is_none(),\n',
                       '        }\n        Order::Live | Order::EarlierAction => {\n')
    text = replace_one(text, refusals,
        '            assert!(after.effects.is_empty());\n'
        '            assert!(after.admissions.iter().all(|a| a["decision"] != "allowed"));\n')
    revocation_asserts = between(text, '            let target = after.target.as_ref().unwrap();\n',
                                '            if matches!(order, Order::EarlierAction) {\n')
    breaker_asserts = between(breaker, '                Verb::Arm => {\n',
                             '            }\n            if matches!(order, Order::EarlierAction) {\n')
    combined = '            match verb {\n                Verb::Grant | Verb::Boundary => {\n'
    combined += textwrap.indent(revocation_asserts, '        ')
    combined += '                }\n' + breaker_asserts + '            }\n'
    text = replace_one(text, revocation_asserts, combined)
    first_control = '#[tokio::test]\nasync fn a_arm_live() {\n'
    if breaker.count(first_control) != 1:
        raise ValueError('exact first original breaker control required')
    controls = breaker[breaker.index(first_control):]
    for old, new in zip('abcdefgh', 'ijklmnop'):
        controls = replace_one(controls, f'async fn {old}_', f'async fn {new}_')
    return (text + controls).encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0743', authored_unit='REASONBRAID-REPAIR-0746',
                     fixture=REVOCATION, additional_fixtures=(BREAKER,), module=MODULE,
                     transform=experiment_source, placement='append', blank_context=False,
                     main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
