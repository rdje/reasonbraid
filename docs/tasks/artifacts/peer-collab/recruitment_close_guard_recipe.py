#!/usr/bin/env python3
"""Recover the R0723 close-guard experiment from authored R0724 fixture source."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity
import historical_patch_support as support

ROOT = Path(__file__).resolve().parents[4]
BASE = 'REASONBRAID-DOC-0279'
AUTHORED = 'REASONBRAID-REPAIR-0724'
TARGET = 'crates/reasonbraid-server/tests/profiles.rs'
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_guards.rs'


def replace_one(text, before, after):
    if text.count(before) != 1:
        raise ValueError('one exact authored transformation site required')
    return text.replace(before, after)


def between(text, start, end):
    if text.count(start) != 1 or text.count(end) != 1:
        raise ValueError('unique authored source boundaries required')
    begin, finish = text.index(start), text.index(end)
    if finish <= begin:
        raise ValueError('ordered authored source boundaries required')
    return text[begin:finish]


def experiment_source(authored):
    """Restore the original observer predicates; retain the shared authored case."""
    text = authored.decode()
    helper = between(text, '/// A bounded observer returns its error so all owned jobs are consumed before\n',
                     'async fn guard_wait_excluding<T>(\n').rstrip() + '\n'
    observer = between(text, '    let observed = tokio::time::timeout(std::time::Duration::from_secs(3), async {\n',
                       '    match observed {\n')
    observer = replace_one(observer,
        '                   AND pg_blocking_pids(pid) && $1 AND NOT pid = ANY($2)",\n',
        '                   AND $1 = ANY(pg_blocking_pids(pid))",\n')
    observer = replace_one(observer, '            .bind(blockers)\n            .bind(exclude)\n',
                           '            .bind(blocker)\n')
    helper = replace_one(helper, 'async fn close_guard_wait<T>(', 'async fn close_guard_wait(')
    helper = replace_one(helper, 'request: &tokio::task::JoinHandle<T>,',
                         'request: &tokio::task::JoinHandle<(u16, Value)>,')
    helper = replace_one(helper, '    guard_wait_excluding(pool, &[blocker], request, &[]).await\n',
        observer + '    observed.map_err(|_| "no owned PostgreSQL wait within the observation bound".to_string())?\n')
    case = between(text,
        '/// Hold the canonical tenant guard and prove the public close has not acquired\n',
        'struct HeldGuard {\n').rstrip() + '\n'
    case = replace_one(case,
        '/// Hold the canonical tenant guard and prove the public close has not acquired\n'
        '/// the call row. Success and minimum refusal both preserve admission records.\n',
        '/// Original close owns the call row before its separate guarded admission.\n'
        '/// Holding the canonical tenant guard exposes that order directly. The desired\n'
        '/// rule is guard-before-row, regardless of success or a minimum refusal.\n')
    case = replace_one(case,
        '    // The response waits on the fixture or the queued close\'s tuple lock.\n'
        '    // Observe actual PostgreSQL blockers, without assuming a direct edge.\n',
        '    // Old response waits on the close\'s outer row-owning transaction, while\n'
        '    // guarded response/close would instead both wait on the fixture guard.\n')
    case = replace_one(case, '                   AND pg_blocking_pids(pid) && $1 AND pid <> $2",\n',
        "                   AND (query LIKE 'SELECT call_id%recruitment_calls%FOR SHARE' \\\n"
        '                     OR ($1 = ANY(pg_blocking_pids(pid)) AND pid <> $2))",\n')
    case = replace_one(case, '            .bind(vec![\n                blocker,\n'
        '                close_wait.as_ref().map(|r| r.0).unwrap_or(-1),\n            ])\n',
        '            .bind(blocker)\n')
    return (helper + '\n' + case).encode()


def profiles_source(before, experiment):
    text = before.decode()
    if 'mod tenant_transaction;' in text or 'async fn close_guard_order_case(' in text:
        raise ValueError('original profiles source without experiment required')
    registration = ('// Hold the canonical guard using the exact production source. The close-order\n'
        '// controls measure a public handler, without adding a production pause hook.\n'
        '#[allow(dead_code)]\n#[path = "../src/authority/transaction.rs"]\n'
        'mod tenant_transaction;\n\n')
    text = replace_one(text, 'use std::net::SocketAddr;\n', registration + 'use std::net::SocketAddr;\n')
    if not text.endswith('\n'):
        raise ValueError('complete original profiles final newline required')
    return text.encode() + b'\n' + experiment


def generate(root, destination):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and receipt required')
    base, authored = resolve(root, BASE), resolve(root, AUTHORED)
    before = GitSources(root, base).read(TARGET)
    fixture = GitSources(root, authored).read(FIXTURE)
    experiment = experiment_source(fixture)
    after = profiles_source(before, experiment)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='close-guard-source-'))
    raw, published = support.patch_from_sources(work, TARGET, before, after)
    with output.open('xb') as stream:
        stream.write(published)
    (work / 'raw.patch').write_bytes(raw)
    receipt = {'base_revision': base, 'authored_revision': authored,
               'base_source': identity(before), 'authored_fixture': identity(fixture),
               'experiment_source': identity(experiment), 'expanded_source': identity(after),
               'raw_patch': identity(raw), 'published_patch': identity(published),
               'work': work.relative_to(root).as_posix(), 'qualified': False,
               'scope': 'Source reconstruction and standalone mechanics only; '
                        'no new Rust compilation, PostgreSQL or runtime qualification.'}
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
        print('usage: recruitment_close_guard_recipe.py target/FRESH/close.patch', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Close-guard baseline regenerated: ' + str(result['published_patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'close-guard baseline regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
