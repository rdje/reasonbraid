#!/usr/bin/env python3
"""Reconstruct the original R0741 settlement experiment from authored sources."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path
from recruitment_close_guard_recipe import between, replace_one
from recruitment_identity_recipe import identity
import admin_settlement_inputs as inputs
import historical_patch_support as support

ROOT = Path(__file__).resolve().parents[4]
TARGET = 'crates/reasonbraid-server/tests/support/admin_role_retirement.rs'
FIXTURE = 'crates/reasonbraid-server/tests/support/retirement_cleanup.rs'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\nasync fn pending(\n'
    if text.count(terminal) != 1:
        raise ValueError('one exact later cleanup-control boundary required')
    text = text[:text.index(terminal)].rstrip() + '\n'
    text = replace_one(text,
        '//! Matched R0741 post-commit controls under owner-accepted Option A (R0743).\n'
        '//! The immutable original failure producer remains unchanged.\nuse super::*;\n',
        '\n// Temporary named-source baseline: PEER-COLLAB .20.4.1. The original\n'
        '// administrative controls above are unchanged; these reach later settlement.\n')
    text = replace_one(text, 'controlled retirement cleanup', 'controlled settlement baseline')
    text = replace_one(text, '    let idempotency = sqlx::query_as(\n',
        '    let keys: Vec<_> = threads\n        .iter()\n'
        '        .map(|thread| format!("retire:{role}:{thread}"))\n        .collect();\n'
        '    let idempotency = sqlx::query_as(\n')
    text = replace_one(text, 'WHERE tenant_id=$1 AND idempotency_key LIKE $2 ORDER BY idempotency_key',
                       'WHERE tenant_id=$1 AND idempotency_key=ANY($2) ORDER BY idempotency_key')
    text = replace_one(text, '.bind(format!("retirement-cleanup:{role}:%"))', '.bind(keys)')
    text = replace_one(text,
        'format!("NEW.idempotency_key LIKE \'retirement-cleanup:{role}:%:{first_thread}\'")',
        'format!("NEW.idempotency_key=\'retire:{role}:{first_thread}\'")')
    if text.count('settlement_control') != 6:
        raise ValueError('exact original settlement function and five calls required')
    text = text.replace('settlement_control', 'settlement_baseline')
    text = replace_one(text, '    let mut observed = None;\n',
                       '    let mut observed = None;\n    let mut writer_wait = None;\n')
    observer = between(text,
        "            // The cause no longer belongs to B's live authority scope. B can\n",
        '            let wait = wait\n')
    text = replace_one(text, observer, inputs.OBSERVE_FOREIGN)
    text = replace_one(text, 'eprintln!("RETIREMENT_CLEANUP ', 'eprintln!("ADMIN_SETTLEMENT ')
    text = replace_one(text, 'writer_finished={writer_finished:?} admin=',
                       'writer_wait={writer_wait:?} writer_finished={writer_finished:?} admin=')
    assertions = between(text, '    if !matches!(order, SettlementOrder::FreshWriterFirst) {\n',
        '\n}\n\n#[tokio::test]\nasync fn g_live_foreign_administrator_settles_real_participation() {\n')
    text = replace_one(text, assertions, inputs.ASSERT_ORIGINAL)
    for checked, original in (
            ('i_queued_cause_cleanup_survives_foreign_administrator_retirement',
             'i_queued_settlement_rechecks_foreign_administrator_retirement'),
            ('j_earlier_cause_cleanup_is_independent_of_foreign_administrator_lifetime',
             'j_earlier_settlement_retains_foreign_administrator_coordination')):
        text = replace_one(text, checked, original)
    return text.encode()


def append_source(before, experiment):
    if not before.endswith(b'\n') or b'enum SettlementOrder' in before:
        raise ValueError('complete original administrative controls without settlement experiment required')
    return before + experiment


def generate(root, destination):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and receipt required')
    base, authored = resolve(root, 'REASONBRAID-REPAIR-0740'), resolve(root, 'REASONBRAID-REPAIR-0743')
    before = GitSources(root, base).read(TARGET)
    fixture = GitSources(root, authored).read(FIXTURE)
    experiment = experiment_source(fixture)
    after = append_source(before, experiment)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='settlement-source-'))
    raw, published = support.patch_from_sources(work, TARGET, before, after)
    with output.open('xb') as stream:
        stream.write(published)
    receipt = {'base_revision': base, 'authored_revision': authored, 'authored_fixture': identity(fixture),
               'original_source': identity(before), 'experiment_source': identity(experiment),
               'expanded_source': identity(after), 'patch': identity(raw),
               'original_seams': {name: identity(getattr(inputs, name).encode())
                                  for name in ('OBSERVE_FOREIGN', 'ASSERT_ORIGINAL')},
               'work': work.relative_to(root).as_posix(), 'qualified': False,
               'scope': 'Original pre-repair experiment source and standalone mechanics only; '
                        'no new Rust compilation, PostgreSQL or current cleanup qualification.'}
    try:
        receipt['mechanics'] = support.apply_roundtrip(work, TARGET, before, after, output)
        receipt['qualified'] = True
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main():
    if len(sys.argv) != 2:
        print('usage: admin_settlement_recipe.py target/FRESH/settlement.patch', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Original settlement fixture regenerated: ' + str(result['patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'settlement fixture regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
