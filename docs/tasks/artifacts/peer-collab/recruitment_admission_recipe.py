#!/usr/bin/env python3
"""Reconstruct the R0725 admission-source revocation baseline from R0730 source."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity
from recruitment_close_guard_recipe import between, replace_one
import historical_patch_support as support

ROOT = Path(__file__).resolve().parents[4]
BASE = 'REASONBRAID-REPAIR-0724'
AUTHORED = 'REASONBRAID-REPAIR-0730'
PROFILES = 'crates/reasonbraid-server/tests/profiles.rs'
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_open_admission_coordination.rs'
TARGET = 'crates/reasonbraid-server/tests/support/recruitment_open_baseline.rs'


def experiment_source(authored):
    text = replace_one(authored.decode(),
        '//! Ordinary guarded-open controls adapted from the immutable historical producer.\n',
        '//! Temporary immutable baseline: public call-open admission versus revocation.\n'
        '//! Restore the ordinary source after consuming the actual PostgreSQL run.\n')
    for checked, original in [('open-source-coordination', 'open-source-baseline'),
                              ('open source coordination', 'open source baseline'),
                              ('writer first open coordination', 'writer first open baseline'),
                              ('open-live-coordination', 'open-live-baseline')]:
        text = replace_one(text, checked, original)
    selected = between(text, '    let selected: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(\n',
                       '    let final_source = source_status(&pool, source, &grant, &boundary)\n')
    text = replace_one(text, selected, '')
    assertions = between(text, '    assert_eq!(\n        admitted_while_held, before,\n',
                         '    assert_eq!(open_status, 200, "{opened}");\n')
    return replace_one(text, assertions, '').encode()


def source_images(profiles, fixture):
    before = {PROFILES: profiles}
    if b'mod recruitment_open_baseline;' in profiles:
        raise ValueError('original profiles source without experiment required')
    registration = ('#[path = "support/recruitment_open_baseline.rs"]\n'
                    'mod recruitment_open_baseline;\n\n')
    expanded = replace_one(profiles.decode(), 'use std::net::SocketAddr;\n',
                           registration + 'use std::net::SocketAddr;\n').encode()
    return before, {PROFILES: expanded, TARGET: experiment_source(fixture)}


def generate(root, destination):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and receipt required')
    base, authored = resolve(root, BASE), resolve(root, AUTHORED)
    fixture = GitSources(root, authored).read(FIXTURE)
    before, after = source_images(GitSources(root, base).read(PROFILES), fixture)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='admission-source-'))
    raw, published = support.tree_patch_from_sources(work, before, after, blank_context=True)
    with output.open('xb') as stream:
        stream.write(published)
    (work / 'raw.patch').write_bytes(raw)
    receipt = {'base_revision': base, 'authored_revision': authored,
               'authored_fixture': identity(fixture),
               'before': {name: identity(raw) for name, raw in before.items()},
               'after': {name: identity(raw) for name, raw in after.items()},
               'raw_patch': identity(raw), 'published_patch': identity(published),
               'work': work.relative_to(root).as_posix(), 'qualified': False,
               'scope': 'Source reconstruction and standalone multi-file mechanics only; '
                        'no new Rust compilation, PostgreSQL or runtime qualification.'}
    try:
        receipt['mechanics'] = support.tree_apply_roundtrip(work, before, after, output)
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
        print('usage: recruitment_admission_recipe.py target/FRESH/admission.patch', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Admission-source baseline regenerated: ' + str(result['published_patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'admission-source baseline regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
