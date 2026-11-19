#!/usr/bin/env python3
"""Build fixed mailbox custody contracts from reviewed authored sources only.

Invoke through scripts/project_env.py. No review is assigned here: unreviewed
source/namespace/selector drift refuses before either contract is published.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
import check_mailbox_worker_sources as mailbox

PROFILES = (('mailbox_worker', 'mailbox_worker_sources.json', mailbox.collect),
            ('mailbox_source_worker', 'mailbox_source_worker_sources.json', mailbox.collect_consumer))


def contracts(root):
    """Validate actual sources against each immutable review, then encode it."""
    outputs, dependencies = {}, set()
    read = lambda name: mailbox.shared.read_source(root, name)
    for profile, filename, collect in PROFILES:
        baseline, _unit = mailbox.shared.reviews.reviewed_sources(root, profile, read)
        expected, contract = mailbox.collect_reviewed(baseline, profile)
        errors = mailbox.shared.instrument_breaches(baseline, read, contract)
        errors += mailbox.breaches(expected, collect(root))
        if errors:
            raise ValueError('; '.join(errors))
        raw = (json.dumps(expected, indent=2) + '\n').encode('utf-8')
        # Retain the existing closed JSON/size checks before Rust parses it too.
        if mailbox.breaches(mailbox.decode(raw), expected):
            raise ValueError('exact bounded mailbox contract encoding required')
        outputs[filename] = raw
        dependencies.update(expected['sources'])
        dependencies.update(contract['REVIEW_INSTRUMENTS'])
    return outputs, dependencies


def output_directory(root, destination):
    """Cargo outputs must remain under the repository's ignored target root."""
    relative = Path(destination).relative_to(root)
    if not relative.parts or relative.parts[0] != 'target' or '..' in relative.parts:
        raise ValueError('repository-local target output directory required')
    current = root
    for part in relative.parts:
        current /= part
        if current.is_symlink():
            raise ValueError('linked mailbox output directory refused')
        if not current.exists():
            current.mkdir(mode=0o700)
        if (not current.is_dir() or current.stat().st_dev != root.stat().st_dev
                or os.path.lexists(current / '.git')):
            raise ValueError('same-volume mailbox output directory without nested Git required')
    return current


def generate(root, destination):
    outputs, dependencies = contracts(root)
    output = output_directory(root, destination)
    for name, raw in outputs.items():
        # Replace directory entries rather than following a preexisting output
        # link. A failed build never consumes an older successful contract.
        with tempfile.NamedTemporaryFile(dir=output, prefix='.mailbox-', delete=False) as stream:
            temporary = Path(stream.name)
            try:
                stream.write(raw)
                stream.flush()
                os.replace(temporary, output / name)
            finally:
                temporary.unlink(missing_ok=True)
    dependencies.update({'.doctrine/source_reviews.toml', 'scripts', 'scripts/project_env.py',
                         '.githooks/generate_mailbox_sources.py'})
    # Git worktrees may store their index, refs and objects outside .git itself.
    # They are read-only provenance inputs; never traverse submodule contents.
    for option in ('--absolute-git-dir', '--git-common-dir'):
        directory = mailbox.shared.reviews.git(root, 'rev-parse', option).decode().strip()
        dependencies.add(str((root / directory).resolve()))
    return dependencies


def main():
    if len(sys.argv) != 2:
        print('usage: generate_mailbox_sources.py CARGO_OUT_DIR', file=sys.stderr)
        return 2
    try:
        dependencies = generate(ROOT, Path(sys.argv[1]))
        for name in sorted(dependencies):
            print(f'cargo:rerun-if-changed={ROOT / name}')
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'mailbox build contracts refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
