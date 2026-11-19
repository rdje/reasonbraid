#!/usr/bin/env python3
"""Reconstruct the R0722 direction-revocation baseline from authored inputs."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity
from recruitment_close_guard_recipe import between, replace_one
import recruitment_revocation_inputs as inputs
import historical_patch_support as support

ROOT = Path(__file__).resolve().parents[4]
BASE = 'REASONBRAID-REPAIR-0721'
AUTHORED = 'REASONBRAID-REPAIR-0724'
TARGET = 'crates/reasonbraid-server/tests/profiles.rs'
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_guards.rs'


def experiment_source(authored):
    text = authored.decode()
    case = between(text,
        '// The response INSERT is after the bilateral consent read and card mint. A\n',
        'async fn consume_http(\n').rstrip() + '\n'
    case = replace_one(case, '    let observed = close_guard_wait(&pool, blocker, &request).await;\n',
                       inputs.INSERT_WAIT)
    changed = between(case, '    let writer_wait = if let Some(writer) = writer.as_ref() {\n',
                      '    let rows: Vec<(String, Value)> = sqlx::query_as(\n')
    case = replace_one(case, changed, inputs.ORDER_AND_FINISH)
    changed = between(case, '        let waited = writer_wait\n',
                      '        assert!(status_before.iter().all(|(_, status)| status == "accepted"));\n')
    return replace_one(case, changed, inputs.WRITER_ASSERT).encode()


def profiles_source(before, experiment):
    if not before.endswith(b'\n') or b'enum RecruitmentRevokeOrder' in before:
        raise ValueError('complete original profiles source without experiment required')
    return before + b'\n' + experiment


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
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='revocation-source-'))
    raw, published = support.patch_from_sources(work, TARGET, before, after)
    with output.open('xb') as stream:
        stream.write(published)
    receipt = {'base_revision': base, 'authored_revision': authored,
               'base_source': identity(before), 'shared_authored_fixture': identity(fixture),
               'original_seams': {name: identity(getattr(inputs, name).encode())
                                  for name in ('INSERT_WAIT', 'ORDER_AND_FINISH', 'WRITER_ASSERT')},
               'experiment_source': identity(experiment), 'expanded_source': identity(after),
               'patch': identity(raw), 'work': work.relative_to(root).as_posix(),
               'qualified': False,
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
        print('usage: recruitment_revocation_recipe.py target/FRESH/revocation.patch', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Direction-revocation baseline regenerated: ' + str(result['patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'revocation baseline regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
