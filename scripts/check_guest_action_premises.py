#!/usr/bin/env python3
"""Reviewed scoped-action source premises; no runtime qualification or permit.

Static flat local imports are followed without importing runtime modules. Direct
dynamic imports/execution require review. This is not a full Python/Rust/native
dependency proof. The original protected runtime/selection and admission still bind.
Self-test: python3 -B scripts/check_guest_action_premises.py --self-test
"""
from __future__ import annotations

import ast
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import stat
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
RECORD = '.doctrine/guest_action_premises.json'
PROFILE = 'codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1'
PYTHON_ROOTS = ('scripts/harness_actions_broker_worker.py',
                'scripts/harness_task_broker_worker.py',
                'scripts/harness_serial_broker_worker.py',
                'scripts/harness_source_fixture_worker.py',
                'scripts/tests/host_turn_tls_fixture.py')
FIXED = ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml',
         'crates/reasonbraid-node/Cargo.toml', 'crates/reasonbraid-adapter/Cargo.toml',
         'crates/reasonbraid-core/Cargo.toml', 'crates/reasonbraid-adapter/src/contract.rs',
         'crates/reasonbraid-core/src/work.rs', 'crates/reasonbraid-node/src/lib.rs',
         'crates/reasonbraid-node/src/guest_adapter.rs',
         'crates/reasonbraid-node/src/guest_adapter/sdk.rs',
         'crates/reasonbraid-node/tests/worker_delivery.rs',
         'crates/reasonbraid-node/tests/worker_delivery/guest_native/actions.rs',
         'crates/reasonbraid-node/tests/worker_delivery/guest_native/redirect.rs',
         'crates/reasonbraid-node/tests/worker_delivery/guest_native/action_failure.rs',
         'crates/reasonbraid-node/tests/worker_delivery/guest_native/mcp_refusal.rs')
RUST_PREFIXES = ('crates/reasonbraid-node/',)
QUALIFICATIONS = ('PEER-COLLAB.4.3.2.3.2', 'PEER-COLLAB.4.3.2.3.3.1',
                  'PEER-COLLAB.4.3.2.3.3.2', 'PEER-COLLAB.4.3.2.3.3.3.1',
                  'PEER-COLLAB.4.3.2.3.3.3.2', 'PEER-COLLAB.4.3.2.3.3.4',
                  'PEER-COLLAB.4.3.2.3.4.2', 'PEER-COLLAB.4.3.2.3.4.3')
MAX_SOURCE = 4 * 1024 * 1024


def canonical(name):
    return (type(name) is str and bool(name) and '\\' not in name and all(ord(c) >= 32 and ord(c) != 127 for c in name)
            and not name.startswith('/') and all(part not in ('', '.', '..') for part in name.split('/')))


def read_source(root, name):
    if not canonical(name):
        raise ValueError('noncanonical source path')
    path = root
    for part in PurePosixPath(name).parts:
        path /= part
        if path.is_symlink():
            raise ValueError(f'source symlink requires review: {name}')
    with path.open('rb') as source:
        before = os.fstat(source.fileno())
        if (not stat.S_ISREG(before.st_mode) or before.st_dev != root.stat().st_dev
                or before.st_size > MAX_SOURCE):
            raise ValueError(f'owned regular same-volume bounded source required: {name}')
        raw = source.read(MAX_SOURCE + 1)
        after = os.fstat(source.fileno())
    fields = lambda item: (item.st_dev, item.st_ino, item.st_size, item.st_mtime_ns, item.st_ctime_ns)
    if fields(before) != fields(after) or len(raw) != before.st_size:
        raise ValueError(f'source changed during inspection: {name}')
    return raw


def python_inputs(inventory, tracked, read, roots=PYTHON_ROOTS):
    pending, result = list(roots), {}
    while pending:
        name = pending.pop()
        if name in result:
            continue
        if name not in tracked:
            raise ValueError(f'untracked local source requires review: {name}')
        raw = read(name)
        result[name] = hashlib.sha256(raw).hexdigest()
        tree = ast.parse(raw, filename=name)
        for item in ast.walk(tree):
            if isinstance(item, ast.Call):
                direct = isinstance(item.func, ast.Name) and item.func.id in ('__import__', 'eval', 'exec')
                reflective = isinstance(item.func, ast.Attribute) and item.func.attr in (
                    'import_module', 'exec_module', 'run_module', 'run_path')
                if direct or reflective:
                    raise ValueError(f'dynamic execution/import requires review: {name}:{item.lineno}')
            if isinstance(item, ast.ImportFrom) and item.level:
                raise ValueError(f'relative local import requires review: {name}:{item.lineno}')
            modules = ([alias.name for alias in item.names] if isinstance(item, ast.Import)
                       else [item.module] if isinstance(item, ast.ImportFrom) and item.module else [])
            for module in modules:
                stem = module.split('.')[0]
                parents = {str(PurePosixPath(name).parent / stem), 'scripts/'+stem}
                if any(parent+'/' in inventory for parent in parents):
                    raise ValueError(f'local package import requires review: {name}:{item.lineno}')
                candidates = {parent+'.py' for parent in parents}
                for candidate in candidates & inventory:
                    if '.' in module:
                        raise ValueError(f'local package import requires review: {name}:{item.lineno}')
                    pending.append(candidate)
    return result


def rust_and_schema_paths(tracked):
    return set(FIXED) | {name for name in tracked
        if name.endswith('.rs') and name.startswith(RUST_PREFIXES)
        or name.startswith('crates/reasonbraid-node/migrations/')}


def collect(root):
    tracked = set(subprocess.run(['git', '-c', 'submodule.recurse=false', 'ls-files'], cwd=root,
                                check=True, capture_output=True, text=True).stdout.splitlines())
    if any(name not in tracked for name in PYTHON_ROOTS):
        raise ValueError('required tracked Python entrypoint missing')
    inventory = set()
    for directory in ('scripts', 'scripts/tests'):
        parent = root / directory
        if parent.is_symlink() or parent.stat().st_dev != root.stat().st_dev:
            raise ValueError('source directory symlink requires review')
        with os.scandir(parent) as entries:
            for entry in entries:
                name = directory+'/'+entry.name
                if entry.name.endswith('.py'):
                    inventory.add(name)
                if entry.is_symlink() or entry.is_dir(follow_symlinks=False):
                    inventory.add(name+'/')
    result = python_inputs(inventory, tracked, lambda name: read_source(root, name))
    extra = rust_and_schema_paths(tracked)
    for name in sorted(extra):
        if name not in tracked:
            raise ValueError(f'required tracked premise missing: {name}')
        result[name] = hashlib.sha256(read_source(root, name)).hexdigest()
    return dict(sorted(result.items()))


def manifest(inputs):
    return {'version': 1, 'scope': 'selected-synthetic-action-source-premises',
            'profile': PROFILE, 'required_program_variant': 'serial-actions',
            'python_roots': list(PYTHON_ROOTS), 'qualification_records': list(QUALIFICATIONS),
            'sources': {name: {'sha256': value} for name, value in inputs.items()}}


def breaches(record, inputs):
    expected = manifest(inputs)
    if type(record) is not dict or set(record) != set(expected):
        return ['exact source-premise record schema required']
    errors = [f'reviewed premise field changed: {key}' for key in expected if key != 'sources'
              and (type(record[key]) is not type(expected[key]) or record[key] != expected[key])]
    sources = record.get('sources')
    if type(sources) is not dict or any(not canonical(name) or type(value) is not dict
            or set(value) != {'sha256'} or type(value['sha256']) is not str
            or len(value['sha256']) != 64 or any(c not in '0123456789abcdef' for c in value['sha256'])
            for name, value in sources.items()):
        return errors + ['canonical source/hash map required']
    errors += [f'source premise changed/added/removed: {name}'
               for name in sorted(set(sources) | set(inputs)) if sources.get(name) != expected['sources'].get(name)]
    return errors


def self_test():
    sources = {'scripts/main.py': b'import helper\n', 'scripts/helper.py': b'VALUE = 1\n'}
    read = sources.__getitem__
    inputs = python_inputs(set(sources), set(sources), read, ('scripts/main.py',))
    assert set(inputs) == set(sources)
    record = manifest(inputs)
    assert not breaches(record, inputs)
    for changed in (dict(inputs, **{'scripts/helper.py': 'f'*64}),
                    {'scripts/main.py': inputs['scripts/main.py']}, dict(inputs, **{'scripts/new.py': 'a'*64})):
        assert breaches(record, changed)
    for field, value in [('version', True), ('profile', 'other'), ('required_program_variant', 'synthetic-controls'),
                         ('python_roots', []), ('qualification_records', [])]:
        assert breaches({**record, field: value}, inputs)
    assert breaches({**record, 'sources': {'../outside': 'a'*64}}, inputs)
    for raw, inventory, tracked in [(b'import helper\n', set(sources), {'scripts/main.py'}),
            (b'exec("data")\n', set(sources), set(sources)),
            (b'from . import helper\n', set(sources), set(sources)),
            (b'import helper.package\n', set(sources), set(sources))]:
        try:
            python_inputs(inventory, tracked, lambda name: raw if name == 'scripts/main.py' else read(name), ('scripts/main.py',))
        except ValueError:
            pass
        else:
            raise AssertionError('unsafe/unsupported dependency accepted')
    print('GUEST-ACTION-PREMISES self-test: positive closure; changed/added/removed inputs, schema/profile/variant and unsafe imports refuse')


def unique_object(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            raise ValueError('duplicate source-premise record key')
        value[key] = item
    return value


def main():
    if sys.argv[1:] == ['--self-test']:
        self_test()
        return 0
    if sys.argv[1:]:
        print('usage: check_guest_action_premises.py [--self-test]', file=sys.stderr)
        return 2
    try:
        record = json.loads(read_source(ROOT, RECORD), object_pairs_hook=unique_object)
        errors = breaches(record, collect(ROOT))
    except (OSError, ValueError, SyntaxError, subprocess.CalledProcessError) as error:
        print(f'GUEST-ACTION-PREMISES: refused: {error}', file=sys.stderr)
        return 1
    if errors:
        print('GUEST-ACTION-PREMISES: reviewed runtime/corpus inputs moved; explicit scoped review required', file=sys.stderr)
        for error in errors:
            print('  '+error, file=sys.stderr)
        return 1
    print(f'GUEST-ACTION-PREMISES: OK — {len(record["sources"])} reviewed source inputs; static drift check only. '
          'Actual protected action-profile selection/qualification remain separate; no runtime permit.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
