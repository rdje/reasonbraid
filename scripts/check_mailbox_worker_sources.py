#!/usr/bin/env python3
"""Bounded flat mailbox source review DATA; never a runtime or source permit.

Authored review markers bind the source/namespace comparison. Diagnostic exports
are ignored outputs; an explicit task-owned review must precede a new marker.
"""
from __future__ import annotations

import ast
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import check_guest_action_premises as shared

ROOT = Path(__file__).resolve().parents[1]
RECORD_VERSION = 1
ENTRYPOINT = 'scripts/harness_mailbox_worker.py'
SCOPE = 'unselected-mailbox-worker-flat-source-review'
CONSUMER_ENTRYPOINT = 'scripts/harness_mailbox_source_worker.py'
CONSUMER_SCOPE = 'unselected-mailbox-source-main-flat-source-review'
MAX_FILES = 128
MAX_SOURCE_BYTES = 1_048_576
MAX_NAMESPACE = 2048
MAX_RECORD_BYTES = 262_144
IGNORED_NAMESPACE = ('scripts/__pycache__', 'scripts/__pycache__/',
                     'scripts/.DS_Store', 'scripts/.DS_Store/')
REVIEW_INSTRUMENTS = ('scripts/check_mailbox_worker_sources.py',
                      'scripts/check_guest_action_premises.py', '.githooks/check_source_reviews.py',
                      '.githooks/generate_mailbox_sources.py', 'crates/reasonbraid-node/build.rs')
NATIVE_LOADER = 'scripts/harness_native_file.py'
NATIVE_INPUTS = ('scripts/harness_native_owned_fd.c', 'scripts/build_native_owned_files.py',
                 'scripts/harness_native_file.py', 'scripts/project_env.py',
                 'scripts/harness_owned_child.py', 'scripts/harness_private_store.py')


def snapshot(inventory, tracked, read):
    return _snapshot(inventory, tracked, read, ENTRYPOINT, SCOPE)


def consumer_snapshot(inventory, tracked, read):
    return _snapshot(inventory, tracked, read, CONSUMER_ENTRYPOINT, CONSUMER_SCOPE)


def _snapshot(inventory, tracked, read, entrypoint, scope, contract=None):
    """Collect finite DATA, using the existing fail-closed flat-import walker."""
    values = contract if contract is not None else globals()
    if len(inventory) > values['MAX_NAMESPACE'] or any(
            type(name) is not str or not shared.canonical(name[:-1] if name.endswith('/') else name)
            for name in inventory):
        raise ValueError('bounded canonical mailbox module namespace required')
    raw, total = {}, 0
    def bounded(name):
        nonlocal total
        if name not in raw:
            if len(raw) >= values['MAX_FILES']:
                raise ValueError('bounded mailbox source count required')
            data = read(name)
            if type(data) is not bytes or not 0 < len(data) <= values['MAX_SOURCE_BYTES'] - total:
                raise ValueError('bounded complete mailbox source bytes required')
            raw[name] = data
            total += len(data)
        return raw[name]
    inputs = shared.python_inputs(inventory, tracked, bounded, roots=(entrypoint,),
                                  native=shared.native_contract(values))
    return {'version': values['RECORD_VERSION'], 'scope': scope, 'entrypoint': entrypoint,
            'namespace': sorted(inventory - set(values['IGNORED_NAMESPACE'])),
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
    if inventory - set(IGNORED_NAMESPACE) != portable - set(IGNORED_NAMESPACE):
        raise ValueError('untracked or missing mailbox search entries require review; generated caches are not source inputs')
    return snapshotter(inventory, tracked, lambda name: shared.read_source(root, name))


def authored_contract(raw):
    names = {'RECORD_VERSION', 'ENTRYPOINT', 'SCOPE', 'CONSUMER_ENTRYPOINT', 'CONSUMER_SCOPE',
             'MAX_FILES', 'MAX_SOURCE_BYTES', 'MAX_NAMESPACE', 'MAX_RECORD_BYTES',
             'IGNORED_NAMESPACE', 'REVIEW_INSTRUMENTS'}
    values = {}
    optional = {'NATIVE_LOADER', 'NATIVE_INPUTS'}
    for statement in ast.parse(raw).body:
        if isinstance(statement, ast.Assign) and len(statement.targets) == 1:
            target = statement.targets[0]
            if isinstance(target, ast.Name) and target.id in names | optional:
                if target.id in values:
                    raise ValueError('one authored mailbox declaration required')
                values[target.id] = ast.literal_eval(statement.value)
    integers = ('RECORD_VERSION', 'MAX_FILES', 'MAX_SOURCE_BYTES', 'MAX_NAMESPACE', 'MAX_RECORD_BYTES')
    shared.native_contract(values)
    if (set(values) - optional != names
            or any(type(values[key]) is not int or values[key] <= 0 for key in integers)
            or any(type(values[key]) is not str or not values[key]
                   for key in ('ENTRYPOINT', 'SCOPE', 'CONSUMER_ENTRYPOINT', 'CONSUMER_SCOPE'))
            or any(type(values[key]) is not tuple or not values[key]
                   or any(type(item) is not str or not shared.canonical(item.removesuffix('/'))
                          for item in values[key]) for key in ('IGNORED_NAMESPACE', 'REVIEW_INSTRUMENTS'))
            or any(not shared.canonical(values[key]) for key in ('ENTRYPOINT', 'CONSUMER_ENTRYPOINT'))):
        raise ValueError('complete literal authored mailbox contract required')
    return values


def collect_reviewed(view, profile):
    contract = authored_contract(view.read('scripts/check_mailbox_worker_sources.py'))
    if profile == 'mailbox_worker':
        entrypoint, scope = contract['ENTRYPOINT'], contract['SCOPE']
    elif profile == 'mailbox_source_worker':
        entrypoint, scope = contract['CONSUMER_ENTRYPOINT'], contract['CONSUMER_SCOPE']
    else:
        raise ValueError('fixed mailbox review profile required')
    inventory = view.inventory('scripts', all_files=True, directory_names=True)
    return _snapshot(inventory, view.paths, view.read, entrypoint, scope, contract), contract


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
    if sys.argv[1:] == ['--export']:
        try:
            from project_env import local_directory
            directory = local_directory(ROOT, 'target/source-reviews')
            for filename, collector in (('mailbox_worker_sources.json', collect),
                                        ('mailbox_source_worker_sources.json', collect_consumer)):
                destination = directory / filename
                if destination.is_symlink() or (destination.exists() and not destination.is_file()):
                    raise ValueError('regular local mailbox report required')
                destination.write_text(json.dumps(collector(), indent=2) + '\n')
        except (OSError, ValueError, SyntaxError, RecursionError, subprocess.SubprocessError) as error:
            print(f'MAILBOX-WORKER-SOURCES: export refused: {error}', file=sys.stderr)
            return 1
        print('MAILBOX-WORKER-SOURCES: diagnostic exports target/source-reviews/; no review or runtime grant')
        return 0
    if len(sys.argv) != 1:
        print('usage: check_mailbox_worker_sources.py [--self-test|--export]', file=sys.stderr)
        return 2
    try:
        counts = []
        for profile, collector in (('mailbox_worker', collect), ('mailbox_source_worker', collect_consumer)):
            baseline, _unit = shared.reviews.reviewed_sources(ROOT, profile,
                lambda name: shared.read_source(ROOT, name))
            expected, contract = collect_reviewed(baseline, profile)
            actual = collector()
            errors = shared.instrument_breaches(baseline, lambda name: shared.read_source(ROOT, name), contract)
            errors += breaches(expected, actual)
            if errors:
                raise ValueError(profile + ': ' + '; '.join(errors))
            counts.append(len(expected['sources']))
    except (OSError, ValueError, SyntaxError, RecursionError, subprocess.SubprocessError) as error:
        print('MAILBOX-WORKER-SOURCES: ' + str(error), file=sys.stderr)
        return 1
    print(f'MAILBOX-WORKER-SOURCES: OK — preparation{counts[0]}/consumer{counts[1]} flat local files; unselected static DATA, no runtime permit')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
