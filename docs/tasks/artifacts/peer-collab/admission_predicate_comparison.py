#!/usr/bin/env python3
"""Run the two authored R0740 predicates against the same authored R0739 API.

Historical own Python instruments are copied into an ignored local workspace
and invoked through their --json interface. No report or patch blob is read.
This reconstructs source measurements, never a native/runtime qualification.
"""
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / '.githooks'))
from check_source_reviews import GitSources, git
from pg_preparation_profiles_inputs import output_path

ORIGINAL = 'REASONBRAID-REPAIR-0739'
CORRECTED = 'REASONBRAID-REPAIR-0740'
PREDICATE = 'scripts/census_admission_paths.py'
LEXER = 'scripts/check_string_continuation.py'
# The original authored experiment explicitly selected these eleven inputs.
# Fingerprints are derived; this selection is not a compiler dependency claim.
INPUTS = (PREDICATE, LEXER, 'scripts/census_shared_registry_writes.py',
          'scripts/census_fixture_write_reach.py', 'scripts/tests/test_recruitment_census.py',
          'scripts/check_script_controls.py', 'scripts/project_env.py',
          'crates/reasonbraid-server/src/api.rs',
          'crates/reasonbraid-server/src/api/bootstrap.rs',
          'crates/reasonbraid-server/src/api/recruitment_open.rs',
          'crates/reasonbraid-server/src/api/recruitment_transitions.rs')


def history_tip(root, history='HEAD'):
    """Pin one explicit source history without changing the caller's HEAD."""
    if type(history) is not str or (history != 'HEAD' and not re.fullmatch(r'[0-9a-f]{40}', history)):
        raise ValueError('HEAD or a complete immutable source-history commit required')
    revision = git(root, 'rev-parse', '--verify', history + '^{commit}').decode().strip()
    if not re.fullmatch(r'[0-9a-f]{40}', revision):
        raise ValueError('one complete source-history commit required')
    return revision


def resolve(root, unit, *, history='HEAD'):
    identifier = r'[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+'
    leaf = r'[A-Z][A-Z0-9-]*(?:\.[0-9]+)+'
    if (type(unit) is not str or len(unit) > 512
            or not re.fullmatch(identifier + r'(?: \(leaf ' + leaf + r'\):)?', unit)):
        raise ValueError('canonical work unit or complete unit/leaf subject required')
    tip = history_tip(root, history)
    records = git(root, 'log', '--format=%H%x00%s', '--fixed-strings',
                  '--grep=' + unit + ' ', tip, '--').decode().splitlines()
    revisions = []
    for record in records:
        revision, separator, title = record.partition('\0')
        if not separator or not re.fullmatch(r'[0-9a-f]{40}', revision):
            raise ValueError('complete authored source subject records required')
        if title.startswith(unit + ' '):
            revisions.append(revision)
    if len(revisions) != 1:
        raise ValueError('one available authored predicate revision required')
    return revisions[0]


def fingerprints(view):
    return {name: {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}
            for name in INPUTS for raw in [view.read(name)]}


def indexed_rows(rows):
    if type(rows) is not list or not 0 < len(rows) <= 4096:
        raise ValueError('bounded completed predicate rows required')
    result = {}
    for row in rows:
        if (type(row) is not dict or set(row) != {'route', 'handler', 'gate', 'mutates', 'reaches'}
                or any(type(row[key]) is not str or not 0 < len(row[key]) <= 4096
                       for key in ('route', 'handler', 'gate'))
                or type(row['mutates']) is not bool or type(row['reaches']) is not int
                or row['reaches'] < 1 or row['route'] in result):
            raise ValueError('closed unique typed predicate rows required')
        result[row['route']] = row
    return result


def compare(original, corrected):
    before, after = indexed_rows(original), indexed_rows(corrected)
    if set(before) != set(after):
        raise ValueError('predicate comparison must retain the same registered routes')
    changed = [{'route': route, 'before': before[route], 'after': after[route]}
               for route in sorted(before) if before[route] != after[route]]
    if any(before[route]['handler'] != after[route]['handler']
           or before[route]['mutates'] != after[route]['mutates'] for route in before):
        raise ValueError('same-source handler and declared verb facts must remain unchanged')
    return {'original_rows': original, 'corrected_rows': corrected, 'changed_rows': changed,
            'population': {'routes': len(after), 'mutating': sum(row['mutates'] for row in after.values()),
                           'changed_rows': len(changed),
                           'gate_changes': sum(row['before']['gate'] != row['after']['gate'] for row in changed),
                           'label_counts': dict(sorted(Counter(row['gate'] for row in after.values()).items()))}}


def run_predicate(root, view, source_revision, directory):
    directory.mkdir(mode=0o700)
    for name in (PREDICATE, LEXER):
        (directory / Path(name).name).write_bytes(view.read(name))
    command = [sys.executable, '-B', str(directory / Path(PREDICATE).name), source_revision, '--json']
    # Leave stderr with the caller so a failed historical instrument keeps its
    # full diagnostic in the caller's log instead of an opaque exit-code error.
    result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, check=True, timeout=120,
                            env=dict(os.environ, GIT_NO_REPLACE_OBJECTS='1'))
    if len(result.stdout) > 4 * 1024 * 1024:
        raise ValueError('bounded completed predicate output required')
    rows = json.loads(result.stdout)
    indexed_rows(rows)
    return rows


def generate(root, destination):
    output = output_path(root, destination)
    if output.exists() or output.is_symlink():
        raise ValueError('fresh comparison output required')
    original_revision, corrected_revision = resolve(root, ORIGINAL), resolve(root, CORRECTED)
    original, corrected = GitSources(root, original_revision), GitSources(root, corrected_revision)
    with tempfile.TemporaryDirectory(dir=output.parent, prefix='predicate-sources-') as temporary:
        directory = Path(temporary)
        before = run_predicate(root, original, original_revision, directory / 'original')
        after = run_predicate(root, corrected, original_revision, directory / 'corrected')
    result = {'source_revision': original_revision, 'corrected_instrument_revision': corrected_revision,
              'original_declared_inputs': fingerprints(original),
              'corrected_declared_inputs': fingerprints(corrected), **compare(before, after),
              'limits': 'Re-executed authored source predicates and eleven explicit input fingerprints; '
                        'no native product/PG, original red-patch replay, callable binding or runtime authority. '
                        'Original editorial/witness JSON format is retired; source witnesses remain in canonical review.'}
    with output.open('x') as stream:
        json.dump(result, stream, indent=2)
        stream.write('\n')
    return result


def main():
    if len(sys.argv) != 2:
        print('usage: admission_predicate_comparison.py target/FRESH/comparison.json', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Authored admission predicate comparison regenerated: ' + str(result['population']))
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'admission predicate comparison refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
