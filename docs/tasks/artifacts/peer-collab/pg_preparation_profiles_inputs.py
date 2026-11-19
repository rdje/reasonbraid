#!/usr/bin/env python3
"""Regenerate the historical profiles proof's input bank, never a native verdict.

Run through scripts/project_env.py from this recipe's introducing revision (or
unchanged recipe/build sources). This exports schemas afresh before hashing them.
No historical generated blob is used as a source input.
"""
from pathlib import Path
import hashlib
import json
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / '.githooks'))
sys.path.insert(0, str(ROOT / 'scripts'))
from check_source_reviews import GitSources, git

SELF = 'docs/tasks/artifacts/peer-collab/pg_preparation_profiles_inputs.py'
UNIT = 'REASONBRAID-POLICY-0014'
IMPLEMENTATION = 'REASONBRAID-REPAIR-0752'
FIXED = ('Cargo.toml', 'Cargo.lock', 'cargo-generate.toml', 'rust-toolchain.toml',
         'deny.toml', 'docs/book/book.toml', 'scripts/project_env.py',
         'scripts/run_pg_tests.py', 'scripts/run_pg_tests.sh', 'scripts/tests/test_pg_runner.py')
# These are the source-owned export profiles available at the historical build.
# Export success and exact domain extents exclude missing or stale extra outputs.
SCHEMAS = (('crates/reasonbraid-core/schema', '*.schema.json', 2, None),
           ('crates/reasonbraid-core/schema/0.4', '*.schema.json', 1, None),
           ('crates/reasonbraid-server/schema/command', '*.json', 13, None),
           ('crates/reasonbraid-server/schema/reads', '*.json', 1, None),
           ('crates/reasonbraid-server/schema/node-channel/5', '*.json', 14, None),
           ('crates/reasonbraid-server/schema/node-channel/6', '*.json', 16,
            'crates/reasonbraid-server/schema/node-channel'))


def authored_paths(paths):
    return {name for name in paths if name.startswith(('crates/', 'migrations/'))
            and '/schema/' not in name} | set(FIXED)


def source_revision(root):
    revisions = git(root, 'log', '--format=%H', f'--grep=^{IMPLEMENTATION} ', 'HEAD').decode().splitlines()
    if len(revisions) != 1:
        raise ValueError('one available historical authored implementation required')
    return revisions[0]


def check_recipe_sources(root):
    """Refuse later exporter changes instead of silently renewing historical data."""
    revisions = git(root, 'log', '--format=%H', '--diff-filter=A', 'HEAD', '--', SELF).decode().splitlines()
    if len(revisions) > 1:
        raise ValueError('one recipe introduction required')
    baseline = GitSources(root, revisions[0]) if revisions else GitSources(root)
    if not revisions:
        head = GitSources(root, 'HEAD')
        added = git(root, 'diff', '--cached', '--no-ext-diff', '--no-textconv', '--unified=0',
                    '--', 'docs/tasks/GENERATED-ARTIFACTS.md').decode()
        if SELF in head.paths or f' | {UNIT} | ' not in added:
            raise ValueError('new staged owning recipe record required')
    current = GitSources(root)
    select = lambda paths: authored_paths(paths) | {SELF, 'Makefile', '.doctrine/source_reviews.toml'} | {
        name for name in paths if name.startswith('.githooks/')}
    names = select(baseline.paths)
    if names != select(current.paths):
        raise ValueError('recipe build-source population moved; use its introducing revision')
    for name in names:
        path = root / name
        if (path.is_symlink() or not path.is_file()
                or path.stat().st_dev != root.stat().st_dev
                or current.read(name) != baseline.read(name) or path.read_bytes() != baseline.read(name)):
            raise ValueError(f'recipe build source moved: {name}; use its introducing revision')


def fingerprint(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def output_path(root, destination):
    if (destination.is_absolute() or not destination.parts
            or destination.parts[0] != 'target' or '..' in destination.parts):
        raise ValueError('repository-local target output required')
    current = root
    for part in destination.parts[:-1]:
        current /= part
        if current.is_symlink():
            raise ValueError('linked output parent refused')
        if not current.exists():
            current.mkdir(mode=0o700)
        if (not current.is_dir() or current.stat().st_dev != root.stat().st_dev
                or (current / '.git').exists() or (current / '.git').is_symlink()):
            raise ValueError('same-volume output without nested Git required')
    return current / destination.name


def bank(root, revision, view):
    inputs = {name: fingerprint(view.read(name)) for name in sorted(authored_paths(view.paths))}
    for directory, pattern, count, historical_directory in SCHEMAS:
        parent = root / directory
        if parent.is_symlink() or not parent.is_dir():
            raise ValueError(f'generated schema profile missing: {directory}')
        paths = sorted(parent.glob(pattern))
        if len(paths) != count:
            raise ValueError(f'exact generated schema profile extent required: {directory}')
        for path in paths:
            if (path.is_symlink() or not path.is_file()
                    or path.stat().st_dev != root.stat().st_dev or not 0 < path.stat().st_size <= 4 * 1024 * 1024):
                raise ValueError('bounded regular same-volume generated schema required')
            raw = path.read_bytes()
            json.loads(raw)
            name = (Path(historical_directory or directory) / path.name).as_posix()
            if name in inputs:
                raise ValueError('unique historical input required')
            inputs[name] = fingerprint(raw)
    return {'named_implementation': revision, 'inputs': dict(sorted(inputs.items())),
            'scope': 'exact506 consumed input records from the qualified worker proof; supplemental custody metadata is not a driver input'}


def main():
    if len(sys.argv) != 2:
        print('usage: pg_preparation_profiles_inputs.py target/FRESH/fixed_v2_inputs.json', file=sys.stderr)
        return 2
    try:
        destination = Path(sys.argv[1])
        output = output_path(ROOT, destination)
        if output.exists() or output.is_symlink():
            raise ValueError('fresh historical input-bank destination required')
        check_recipe_sources(ROOT)
        revision = source_revision(ROOT)
        view = GitSources(ROOT, revision)
        subprocess.run(['make', 'schemas'], cwd=ROOT, check=True)
        check_recipe_sources(ROOT)
        raw = (json.dumps(bank(ROOT, revision, view), indent=2) + '\n').encode()
        with output.open('xb') as stream:
            stream.write(raw)
        print(f'Historical profiles inputs regenerated: {destination}; no native PG replay or qualification')
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'historical profiles input regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
