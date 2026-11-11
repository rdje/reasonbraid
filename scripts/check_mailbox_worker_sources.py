#!/usr/bin/env python3
"""Bounded flat mailbox source review DATA; never a runtime or source permit.

The separate action-profile record is unchanged. This command checks only; an
explicit task-owned source review must precede any snapshot update.
"""
from __future__ import annotations

import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import check_guest_action_premises as shared

ROOT = Path(__file__).resolve().parents[1]
RECORD = '.doctrine/mailbox_worker_sources.json'
ENTRYPOINT = 'scripts/harness_mailbox_worker.py'
SCOPE = 'unselected-mailbox-worker-flat-source-review'
CONSUMER_RECORD = '.doctrine/mailbox_source_worker_sources.json'
CONSUMER_ENTRYPOINT = 'scripts/harness_mailbox_source_worker.py'
CONSUMER_SCOPE = 'unselected-mailbox-source-main-flat-source-review'
MAX_FILES = 128
MAX_SOURCE_BYTES = 1024 * 1024
MAX_NAMESPACE = 2048
MAX_RECORD_BYTES = 256 * 1024
IGNORED_NAMESPACE = frozenset({'scripts/__pycache__', 'scripts/__pycache__/',
                               'scripts/.DS_Store', 'scripts/.DS_Store/'})


def snapshot(inventory, tracked, read):
    return _snapshot(inventory, tracked, read, ENTRYPOINT, SCOPE)


def consumer_snapshot(inventory, tracked, read):
    return _snapshot(inventory, tracked, read, CONSUMER_ENTRYPOINT, CONSUMER_SCOPE)


def _snapshot(inventory, tracked, read, entrypoint, scope):
    """Collect finite DATA, using the existing fail-closed flat-import walker."""
    if len(inventory) > MAX_NAMESPACE or any(
            type(name) is not str or not shared.canonical(name[:-1] if name.endswith('/') else name)
            for name in inventory):
        raise ValueError('bounded canonical mailbox module namespace required')
    raw, total = {}, 0
    def bounded(name):
        nonlocal total
        if name not in raw:
            if len(raw) >= MAX_FILES:
                raise ValueError('bounded mailbox source count required')
            data = read(name)
            if type(data) is not bytes or not 0 < len(data) <= MAX_SOURCE_BYTES - total:
                raise ValueError('bounded complete mailbox source bytes required')
            raw[name] = data
            total += len(data)
        return raw[name]
    inputs = shared.python_inputs(inventory, tracked, bounded, roots=(entrypoint,))
    return {'version': 1, 'scope': scope, 'entrypoint': entrypoint,
            'namespace': sorted(inventory - IGNORED_NAMESPACE),
            'sources': {name: {'bytes': len(raw[name]), 'sha256': digest}
                        for name, digest in sorted(inputs.items())}}


def collect(root=ROOT):
    return _collect(root, snapshot)


def collect_consumer(root=ROOT):
    return _collect(root, consumer_snapshot)


def _collect(root, snapshotter):
    tracked = set(subprocess.check_output(['git', '-c', 'submodule.recurse=false', 'ls-files'],
                                        cwd=root, text=True).splitlines())
    inventory = set()
    # The fixed isolated main adds only scripts/ to its import search path.
    # Capture every entry name (including non-.py extension candidates), not
    # the unrelated test-module directory's contents.
    directory = root / 'scripts'
    if directory.is_symlink() or directory.stat().st_dev != root.stat().st_dev:
        raise ValueError('original same-volume script namespace required')
    with os.scandir(directory) as entries:
        for entry in entries:
            name = 'scripts/' + entry.name
            inventory.add(name)
            if entry.is_symlink() or entry.is_dir(follow_symlinks=False):
                inventory.add(name + '/')
            if len(inventory) > MAX_NAMESPACE:
                raise ValueError('bounded mailbox module namespace required')
    portable = set()
    for name in tracked:
        if not name.startswith('scripts/'):
            continue
        parts = name.split('/')
        entry = 'scripts/' + parts[1]
        portable.add(entry)
        if len(parts) > 2 or entry + '/' in inventory:
            portable.add(entry + '/')
    if inventory - IGNORED_NAMESPACE != portable - IGNORED_NAMESPACE:
        raise ValueError('untracked or missing mailbox search entries require review; generated caches are not source inputs')
    return snapshotter(inventory, tracked, lambda name: shared.read_source(root, name))


def _canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False)


def breaches(record, expected):
    # Canonical JSON distinguishes true/1 and 1.0/1 recursively, unlike ==.
    return [] if _canonical(record) == _canonical(expected) else [
        'mailbox source/schema/namespace drift requires explicit task-owned review']


def decode(data):
    if type(data) is not bytes or not 0 < len(data) <= MAX_RECORD_BYTES:
        raise ValueError('bounded mailbox source record required')
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError('duplicate mailbox source record field')
            result[key] = value
        return result
    def finite(_value):
        raise ValueError('finite JSON required')
    return json.loads(data, object_pairs_hook=unique, parse_constant=finite)


def self_test():
    bodies = {ENTRYPOINT: b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
    inventory = set(bodies)
    expected = snapshot(inventory, inventory, bodies.__getitem__)
    assert not breaches(decode(json.dumps(expected).encode()), expected)
    consumer_bodies = {CONSUMER_ENTRYPOINT: b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
    consumer = consumer_snapshot(set(consumer_bodies), set(consumer_bodies), consumer_bodies.__getitem__)
    assert consumer['entrypoint'] == CONSUMER_ENTRYPOINT and consumer['scope'] == CONSUMER_SCOPE
    assert ENTRYPOINT not in consumer['sources'] and breaches(consumer, expected)
    for field, value in (('version', True), ('scope', 'selected'), ('entrypoint', 'scripts/foreign.py'),
                         ('namespace', []), ('sources', {}), ('extra', 1)):
        changed = copy.deepcopy(expected)
        changed[field] = value
        assert breaches(changed, expected)
    changed = copy.deepcopy(expected)
    changed['sources']['scripts/helper.py']['bytes'] = float(len(bodies['scripts/helper.py']))
    assert breaches(changed, expected)
    changed = dict(bodies, **{'scripts/helper.py': b'VALUE = 2\n'})
    assert breaches(expected, snapshot(inventory, inventory, changed.__getitem__))
    assert breaches(expected, snapshot(inventory | {'scripts/unrelated.py'}, inventory, bodies.__getitem__))
    for source in (b'__import__("os")\n', b'import local.package\n', b'from . import helper\n'):
        invalid = dict(bodies, **{ENTRYPOINT: source})
        try:
            snapshot(inventory | {'scripts/local/'}, inventory, invalid.__getitem__)
        except ValueError:
            pass
        else:
            raise AssertionError('unsafe mailbox import accepted')
    try:
        decode(b'{"version":1,"version":1}')
    except ValueError:
        pass
    else:
        raise AssertionError('duplicate record field accepted')
    print('MAILBOX-WORKER-SOURCES self-test: source/namespace/schema/type/import faults refuse; no runtime grant')


def main():
    if sys.argv[1:] == ['--self-test']:
        self_test()
        return 0
    if len(sys.argv) != 1:
        print('usage: check_mailbox_worker_sources.py [--self-test]', file=sys.stderr)
        return 2
    try:
        counts = []
        for record, collector in ((RECORD, collect), (CONSUMER_RECORD, collect_consumer)):
            expected = collector()
            errors = breaches(decode(shared.read_source(ROOT, record)), expected)
            if errors:
                raise ValueError(record + ': ' + '; '.join(errors))
            counts.append(len(expected['sources']))
    except (OSError, ValueError, SyntaxError, RecursionError) as error:
        print('MAILBOX-WORKER-SOURCES: ' + str(error), file=sys.stderr)
        return 1
    print(f'MAILBOX-WORKER-SOURCES: OK — preparation{counts[0]}/consumer{counts[1]} flat local files; unselected static DATA, no runtime permit')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
