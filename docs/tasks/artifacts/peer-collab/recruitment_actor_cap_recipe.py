#!/usr/bin/env python3
"""Recover the R0731 global actor-cap experiment from authored R0732 source."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import between, replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_open_actor_cap.rs'
MODULE = 'recruitment_open_actor_cap'
# Original hand-written outcome assertions, replaced by the actor-first repair.
# Preserve this source seam, not a generated diff or observed result map.
ORIGINAL_RESULTS = '''    let mut statuses = [first_result.0, second_result.0];
    statuses.sort();
    assert_eq!(statuses, [200, 429], "one remaining global actor slot");
    assert_eq!(after_a.0, 4);
    assert_eq!(after_b.0, 4);
    assert_eq!(after_a.1 + after_b.1, 4);
    assert_eq!(after_a.2 + after_b.2, 4);
    assert_eq!(after_a.3 + after_b.3, 5);
    assert_eq!(after_a.4 + after_b.4, 0);
    assert_eq!(after_a.5 + after_b.5, 1);
    let refused = if first_result.0 == 429 {
        first_result
    } else {
        second_result
    };
    assert_eq!(refused.1["code"], "storm_control");'''


def experiment_source(authored):
    text = replace_one(authored.decode(),
        '//! Ordinary global-actor cap controls, owned by PEER-COLLAB .14.4.2.\n',
        '//! Actual HTTP global-actor cap controls; temporary baseline owned by .14.4.1.\n')
    helpers = between(text, '#[derive(Debug, PartialEq, sqlx::FromRow)]\nstruct Refusal {\n',
                      '#[derive(Debug, sqlx::FromRow)]\nstruct Wait {\n')
    text = replace_one(text, helpers, '')
    terminal = '\n#[tokio::test]\nasync fn distinct_actors_in_distinct_tenants_reach_inserts_concurrently() {\n'
    if text.count(terminal) != 1:
        raise ValueError('one exact later terminal control required')
    text = text[:text.index(terminal)]
    text = replace_one(text, 'actual second actor-lock wait', 'actual second cap/INSERT wait')
    text = replace_one(text,
        '    assert!(\n        second_wait.query.contains("pg_advisory_xact_lock"),\n'
        '        "{second_wait:?}"\n    );\n'
        '    assert!(second_wait.blockers.contains(&first_wait.pid));\n'
        '    assert!(!second_wait.blockers.contains(&blocker));\n',
        '    assert!(\n'
        '        second_wait.blockers.contains(&blocker) || second_wait.blockers.contains(&first_wait.pid)\n'
        '    );\n')
    results = between(text, '    assert_eq!(\n        [first_result.0, second_result.0],\n',
        '\n}\n\n#[tokio::test]\nasync fn distinct_cross_tenant_actors_keep_separate_allowances() {\n')
    text = replace_one(text, results, ORIGINAL_RESULTS)
    text = replace_one(text, '    assert_eq!(\n        actor_refusals(&pool, &b).await,\n'
        '        expected_refusal(&a.human_id, &b)\n    );\n', '')
    return text.encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0730', authored_unit='REASONBRAID-REPAIR-0732',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=False)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
