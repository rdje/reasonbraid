#!/usr/bin/env python3
"""Recover R0747's original seven-kind experiment without a generated archive."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import between, replace_one
import admin_node_inputs as inputs
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_token_retirement.rs'
MODULE = 'admin_node_retirement_baseline'
POPULATION = (
    ('TokenIssue', 'token_issue'), ('NodeRevoke', 'node_revoke'),
    ('Quarantine', 'quarantine'), ('PlainReplay', 'plain_replay'),
    ('DuplicateReplay', 'duplicate_replay'), ('Prune', 'prune'),
    ('Adjudicate', 'adjudicate'),
)
ORDERS = ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction')
SUFFIXES = ('live', 'fresh_retired', 'queued_retired', 'earlier_action')


def experiment_source(authored):
    text = authored.decode()
    terminal = '\n// A compatible living holder distinguishes Shared from accidentally widened\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later compatible-holder control boundary required')
    text = text[:text.index(terminal)]
    text = replace_one(text,
        '//! R0748 ordinary enrollment-token caller-lifetime and Shared-mode controls.\n'
        "//! Promotes only R0747's four token orders; no other node-admin branch.\n",
        '//! R0747 temporary seven-kind public node-administration retirement baseline.\n'
        '//! Matched source/actor/target fixtures and actual PostgreSQL wait edges.\n'
        '//! Stored node fixtures delimit the claim; no provider invocation or node journal.\n')
    text = replace_one(text,
        '    actor_handle_for_subject, AgentRoleId, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,\n'
        '    RiskClass, TargetSelector,\n',
        '    actor_handle_for_subject, AgentRoleId, AuthorityGrant, BudgetDimensions, GrantAction,\n'
        '    GrantStatus, GrantSubject, RiskClass, TargetSelector,\n')
    text = replace_one(text, 'const EFFECT_HOLD: i64 = 70_048_761;\n',
                       'use std::sync::Arc;\n\nconst EFFECT_HOLD: i64 = 70_047_761;\n' + inputs.BUDGETS)
    text = replace_one(text, '#[derive(Clone, Copy, Debug)]\nenum Order',
                       inputs.VERBS + '#[derive(Clone, Copy, Debug)]\nenum Order')
    text = replace_one(text, 'grt_admin_token_{caller}', 'grt_admin_node_{caller}')
    text = replace_one(text, 'ADMIN_TOKEN_ISSUANCE ', 'ADMIN_NODE_ISSUANCE ')
    for checked, original in (
            ('async fn hold_target(pool: &PgPool, tenant: TenantId, mode: GuardMode)',
             'async fn hold_target(pool: &PgPool, tenant: TenantId)'),
            ('transact(&pool, &[(tenant, mode)],', 'transact(&pool, &[(tenant, GuardMode::Exclusive)],'),
            ('tx.connection(tenant, mode)?', 'tx.connection(tenant, GuardMode::Exclusive)?'),
            ("async fn hold_effect(pool: &PgPool, a: &World) -> sqlx::Transaction<'static, sqlx::Postgres> {",
             "async fn hold_effect(\n    pool: &PgPool,\n    a: &World,\n    verb: Verb,\n) -> sqlx::Transaction<'static, sqlx::Postgres> {"),
            ('        a.tenant, "node_enroll_token_issue"\n', '        a.tenant,\n        verb.kind()\n')):
        text = replace_one(text, checked, original)
    if text.count('peer_admin_token_hold') != 5:
        raise ValueError('exact scoped trigger identifiers required')
    text = text.replace('peer_admin_token_hold', 'peer_admin_node_hold')
    text = replace_one(text, between(text, 'struct Target {\n', 'async fn rows('), inputs.TARGET_SETUP)
    text = replace_one(text, between(text, '    let target = json!({\n', '    let epochs ='), inputs.DOMAIN_ROWS)
    text = replace_one(text, between(text, 'fn check_applied(', 'async fn run('), inputs.CHECKS)
    for checked, original in (
            ('async fn run(order: Order)', 'async fn run(verb: Verb, order: Order)'),
            ('    let target = Target {\n        node: reasonbraid_core::NodeId::new().to_string(),\n    };\n',
             '    let target = prepare_target(&pool, &a, verb).await;\n'),
            ('    let path = "/v1/nodes/enroll-tokens";\n'
             '    let body = json!({"tenant_id":a.tenant,"node_id":target.node,"host_claim":"controlled.example","ttl_seconds":1800});\n',
             '    let (path, body) = verb.request(&a, &target);\n'),
            ('hold_target(&pool, a.tenant.parse().unwrap(), GuardMode::Exclusive)',
             'hold_target(&pool, a.tenant.parse().unwrap())'),
            ('                    && wait.query.contains("FOR SHARE"),\n',
             '                    && wait\n                        .query\n'
             '                        .contains(if matches!(verb.mode(), GuardMode::Exclusive) {\n'
             '                            "FOR NO KEY UPDATE"\n                        } else {\n'
             '                            "FOR SHARE"\n                        }),\n'),
            ('hold_effect(&pool, &a)', 'hold_effect(&pool, &a, verb)'),
            ('ADMIN_TOKEN {order:?}', 'ADMIN_NODE {verb:?}/{order:?}'),
            ('assert_eq!(effect["operation"]["kind"], "node_enroll_token_issue");',
             'assert_eq!(effect["operation"]["kind"], verb.kind());'),
            ('            assert_eq!(epoch_of(&after, &a.tenant), epoch_of(&before, &a.tenant));\n'
             '            check_applied(&target, &before, &after, &result);\n',
             '            assert_eq!(\n                epoch_of(&after, &a.tenant),\n'
             '                epoch_of(&before, &a.tenant)\n'
             '                    + if matches!(verb, Verb::NodeRevoke) {\n'
             '                        1\n                    } else {\n'
             '                        0\n                    }\n            );\n'
             '            check_applied(&target, &before, &after, &result);\n'),
            ('check_applied(&target, &before, &after, &result)',
             'check_applied(verb, &target, &before, &after, &result)')):
        text = replace_one(text, checked, original)
    for call, count in (('breaker(&client, &base, path, &b.role, body)', 1),
                        ('spawn_request(&client, &base, path, &b.role, body)', 2)):
        if text.count(call) != count:
            raise ValueError('exact original request borrow sites required')
        text = text.replace(call, call.replace('base, path', 'base, &path'))
    first = '#[tokio::test]\nasync fn case_1_1_token_issue_live() {\n'
    if text.count(first) != 1 or text.count('#[tokio::test]') != 4:
        raise ValueError('exact four shared token controls required')
    shared = text[text.index(first):]
    expected = ''.join(f'#[tokio::test]\nasync fn case_1_{i}_token_issue_{suffix}() {{\n'
                       f'    run(Order::{order}).await;\n}}\n' + ('\n' if i < 4 else '')
                       for i, (order, suffix) in enumerate(zip(ORDERS, SUFFIXES), 1))
    if shared != expected:
        raise ValueError('unchanged shared token control bodies required')
    controls = '\n'.join(
        f'#[tokio::test]\nasync fn case_{n}_{i}_{name}_{suffix}() {{\n'
        f'    run(Verb::{verb}, Order::{order}).await;\n}}\n'
        for n, (verb, name) in enumerate(POPULATION, 1)
        for i, (order, suffix) in enumerate(zip(ORDERS, SUFFIXES), 1))
    return (text[:text.index(first)] + controls).encode()


def original_controls(root):
    revision = driver.resolve(root, 'REASONBRAID-REPAIR-0748')
    return experiment_source(driver.GitSources(root, revision).read(FIXTURE))


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0746', authored_unit='REASONBRAID-REPAIR-0748',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
