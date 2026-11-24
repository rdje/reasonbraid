"""CLEANUP0023 / GENERATED-ARTIFACTS.5.5.2: reduce qualified browser payloads.

Keep each original workspace and every non-payload file. Only complete, uncited,
terminal, inactive, byte-reproducible archive/runtime pairs can be selected.
"""
import argparse
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path, PurePosixPath
import stat
import subprocess
import sys
import tempfile
import time
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[5]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / 'scripts'))
import ci_browser as browser


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


cache = load('browser_cleanup_filesystem', HERE.parent / 'disk_review_2026_10_25/cache.py')
output_guard = load('browser_cleanup_output', HERE / 'compiler_cleanup_2026_11_24.py')
BASE = ROOT / 'target/cleanup_2026-11-24/browser-sweep'
TEST = ROOT / 'scripts/tests/test_browser_payload_2026_11_24.py'


def save(path, value):
    cache.save(path, value)


def file_bytes(root, relative, maximum):
    parent, name = relative.rsplit('/', 1)
    with cache.directory(root, parent) as directory:
        fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
        with os.fdopen(fd, 'rb') as source:
            before = cache.identity(os.fstat(source.fileno()))
            assert stat.S_ISREG(before['mode']) and before['links'] == 1
            assert before['device'] == root.stat().st_dev and before['uid'] == os.getuid()
            assert before['bytes'] <= maximum
            data = source.read(maximum + 1)
            assert len(data) == before['bytes']
            assert cache.identity(os.fstat(source.fileno())) == before
            assert cache.identity(os.stat(name, dir_fd=directory, follow_symlinks=False)) == before
    return data


def tree(root, relative):
    """Postorder, no-follow snapshot. Hash regular files; read link text only."""
    with cache.directory(root, relative) as directory:
        before = cache.identity(os.fstat(directory))
        with os.scandir(directory) as entries:
            names = sorted(entry.name for entry in entries)
        assert '.git' not in names, 'nested checkout'
        for name in names:
            path = relative + '/' + name
            metadata = os.stat(name, dir_fd=directory, follow_symlinks=False)
            identity = cache.identity(metadata)
            assert identity['device'] == root.stat().st_dev and identity['uid'] == os.getuid()
            if stat.S_ISDIR(metadata.st_mode):
                yield from tree(root, path)
                continue
            assert metadata.st_nlink == 1, 'shared file: ' + path
            row = dict(path=path, identity=identity)
            if stat.S_ISREG(metadata.st_mode):
                fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
                with os.fdopen(fd, 'rb') as source:
                    assert cache.identity(os.fstat(source.fileno())) == identity
                    row.update(kind='file', sha256=hashlib.file_digest(source, 'sha256').hexdigest())
                    assert cache.identity(os.fstat(source.fileno())) == identity
            else:
                assert stat.S_ISLNK(metadata.st_mode), 'special entry: ' + path
                row.update(kind='link', target=os.readlink(name, dir_fd=directory))
            assert cache.identity(os.stat(name, dir_fd=directory, follow_symlinks=False)) == identity
            yield row
        assert cache.identity(os.fstat(directory)) == before
        yield dict(path=relative, kind='directory', identity=before)


def runtime_shape(rows, runtime):
    shape = {}
    for row in rows:
        if not row['path'].startswith(runtime + '/'):
            continue
        name = row['path'][len(runtime) + 1:]
        value = dict(kind=row['kind'])
        if row['kind'] == 'file':
            value.update(bytes=row['identity']['bytes'], sha256=row['sha256'],
                         mode=stat.S_IMODE(row['identity']['mode']))
        elif row['kind'] == 'link':
            value['target'] = row['target']
        shape[name] = value
    return shape


def archive_shape(data, release):
    assert len(data) == release.size and hashlib.sha256(data).hexdigest() == release.sha256
    shape = {}
    with zipfile.ZipFile(io.BytesIO(data)) as package:
        members, links = browser.archive_layout(package, release)
        for name, entry in members.items():
            for parent in PurePosixPath(name).parents:
                if str(parent) != '.':
                    shape.setdefault(str(parent), dict(kind='directory'))
            if name in links:
                shape[name] = dict(kind='link', target=links[name][0])
            elif entry.is_dir():
                shape[name] = dict(kind='directory')
            else:
                with package.open(entry) as source:
                    digest = hashlib.file_digest(source, 'sha256').hexdigest()
                mode = 0o700 if (entry.external_attr >> 16) & 0o111 else 0o600
                shape[name] = dict(kind='file', bytes=entry.file_size, sha256=digest, mode=mode)
    return shape


def qualify_pair(root, relative, release):
    rows = list(tree(root, relative))
    data = file_bytes(root, relative + '/archive.zip', browser.MAX_ARCHIVE_BYTES)
    expected = archive_shape(data, release)
    assert runtime_shape(rows, relative + '/runtime') == expected, 'runtime differs from pinned ZIP'
    return rows, data, expected


def receipt(root, relative, release):
    value = json.loads(file_bytes(root, relative + '/browser.json', 1024 * 1024))
    assert value['state'] == 'completed' and value['version'] == browser.VERSION
    assert value['platform'] == release.platform and value['workspace'] == relative
    assert value['archive_sha256'] == release.sha256 and value['archive_bytes'] == release.size
    assert value['binary'] == relative + '/runtime/' + release.member
    assert value['version_verified'] is True and type(value['exit_code']) is int
    children = value['children']
    assert isinstance(children, list) and len(children) >= 2
    assert all(isinstance(c, dict) and c['state'] == 'reaped'
               and type(c['pid']) is int and c['pid'] > 1 for c in children)
    assert time.time() - (root / relative).stat().st_mtime >= 3600
    return value


def binding(names):
    command = ['git', 'grep', '-l', '-F']
    for name in names:
        command.extend(('-e', name))
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    assert result.returncode in (0, 1), result.stderr
    sources = {name: cache.digest(ROOT / name) for name in result.stdout.splitlines()}
    references = {name: [] for name in names}
    for source in sources:
        text = (ROOT / source).read_text(errors='replace')
        for name in names:
            if name in text:
                references[name].append(source)
    return dict(head=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                producers=producers(), sources=sources, references=references)


def producers():
    return {str(p.relative_to(ROOT)): cache.digest(p) for p in (
        Path(__file__), Path(browser.__file__), Path(cache.__file__),
        Path(output_guard.__file__), TEST, HERE / 'README.md')}


def scope(relative):
    assert relative.startswith('target/ci-browser/mac-arm64-')
    with cache.directory(ROOT, relative):
        actual = subprocess.check_output(['git', '-C', str(ROOT / relative),
            'rev-parse', '--show-toplevel'], text=True,
            env=dict(os.environ, GIT_OPTIONAL_LOCKS='0')).strip()
        assert Path(actual).resolve() == ROOT, 'foreign checkout'


def payload(row, relative):
    return row['path'] == relative + '/archive.zip' or row['path'] == relative + '/runtime' \
        or row['path'].startswith(relative + '/runtime/')


def ambient_reference(relative):
    return any(relative in value or str(ROOT / relative) in value
               for value in os.environ.values())


def regenerate(data, expected, release, out):
    """One actual public extraction from the exact pin; no browser execution."""
    with tempfile.TemporaryDirectory(prefix='regeneration-', dir=out) as temporary:
        parent = Path(temporary)
        archive = parent / 'archive.zip'
        archive.write_bytes(data)
        browser.extract(release, archive, parent / 'runtime')
        relative = str((parent / 'runtime').relative_to(ROOT))
        assert runtime_shape(tree(ROOT, relative), relative) == expected
    return dict(archive_sha256=release.sha256, entries=len(expected), actual_extraction=True)


def plan(out):
    control = json.loads((BASE / (out.name + '-controls.json')).read_text())
    assert control == dict(head=subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip(),
                           producers=producers(), exit_code=0)
    release = browser.release_for('Darwin', 'aarch64')
    directories = sorted(p for p in (ROOT / 'target/ci-browser').iterdir()
                         if p.is_dir() and not p.is_symlink())
    names = [p.name for p in directories]
    saved_binding = binding(names)
    selected, retained, reproduction = [], [], None
    for directory in directories:
        relative = str(directory.relative_to(ROOT))
        if not any(os.path.lexists(directory / name) for name in ('archive.zip', 'runtime')):
            continue
        try:
            scope(relative)
            assert not saved_binding['references'][directory.name], 'cited workspace'
            assert not ambient_reference(relative), 'workspace selected by ambient configuration'
            value = receipt(ROOT, relative, release)
            for child in value['children']:
                try:
                    os.kill(child['pid'], 0)
                except ProcessLookupError:
                    continue
                raise AssertionError('recorded PID exists or is unreadable')
            rows, data, expected = qualify_pair(ROOT, relative, release)
            assert value['binary_sha256'] == expected[release.member]['sha256']
            if reproduction is None:
                reproduction = regenerate(data, expected, release, out)
            selected.append(dict(path=relative, receipt=value, rows=rows))
        except (AssertionError, OSError, ValueError, KeyError) as error:
            retained.append(dict(path=relative, reason=str(error) or type(error).__name__))
    assert selected and reproduction, 'no qualified payload'
    result = dict(binding=saved_binding, names=names, selected=selected, retained=retained,
                  regeneration=reproduction)
    assert saved_binding == binding(names), 'inputs changed during plan'
    save(out / 'plan.json', result)
    print(json.dumps(dict(selected=len(selected), retained=retained,
        logical_bytes=sum(r['identity']['bytes'] for s in selected for r in s['rows']
                          if payload(r, s['path']) and r['kind'] != 'directory'),
        regeneration=reproduction), indent=2))


def active_handles(text, paths):
    prefixes = [str(ROOT / path) for path in paths]
    return [line[1:] for line in text.splitlines() if line.startswith('n')
            and any(line[1:] == p or line[1:].startswith(p + '/') for p in prefixes)]


def native_guard(out, selected):
    with Path(__file__).open('rb'):
        positive = subprocess.run(['lsof', '-nP', '-a', '-p', str(os.getpid()), '-Fpn'],
                                  capture_output=True, text=True)
        assert positive.returncode == 0 and str(Path(__file__)) in positive.stdout
    processes = subprocess.run(['ps', '-axo', 'pid=,ppid=,comm='], capture_output=True, text=True)
    handles = subprocess.run(['lsof', '-nP', '-Fpcfn'], capture_output=True, text=True)
    save(out / 'native.json', dict(positive_exit=positive.returncode, positive=positive.stdout,
        ps_exit=processes.returncode, ps=processes.stdout, handles_exit=handles.returncode,
        handles=handles.stdout, stderr=processes.stderr + handles.stderr))
    assert processes.returncode == handles.returncode == 0
    listed = {int(line.split()[0]) for line in processes.stdout.splitlines() if line.strip()}
    for selection in selected:
        for child in selection['receipt']['children']:
            assert child['pid'] not in listed, 'recorded PID in use; retain payload'
            try:
                os.kill(child['pid'], 0)
            except ProcessLookupError:
                continue
            raise AssertionError('recorded PID exists or is unreadable')
    assert not active_handles(handles.stdout, [s['path'] for s in selected]), 'payload handle alive'
    return dict(visibility_positive=True, recorded_ids_in_use=0, payload_handles=0)


def remove_rows(root, rows):
    files = directories = size = 0
    for row in rows:
        parent, name = row['path'].rsplit('/', 1)
        with cache.directory(root, parent) as directory:
            actual = cache.identity(os.stat(name, dir_fd=directory, follow_symlinks=False))
            expected = row['identity']
            if row['kind'] == 'directory':
                assert all(actual[k] == expected[k] for k in ('device', 'inode', 'uid', 'mode'))
                os.rmdir(name, dir_fd=directory)
                directories += 1
            else:
                assert actual == expected, 'entry changed before unlink'
                os.unlink(name, dir_fd=directory)
                files += 1
                size += expected['bytes']
    return dict(files=files, directories=directories, logical_bytes=size)


def retire(out):
    assert not (out / 'intent.json').exists(), 'reconcile existing intent; never retry blindly'
    saved = json.loads((out / 'plan.json').read_text())
    assert saved['binding'] == binding(saved['names'])
    release = browser.release_for('Darwin', 'aarch64')
    for selected in saved['selected']:
        scope(selected['path'])
        assert not ambient_reference(selected['path']), 'workspace selected by ambient configuration'
        name = Path(selected['path']).name
        assert name in saved['names'] and not saved['binding']['references'][name]
        assert receipt(ROOT, selected['path'], release) == selected['receipt']
        rows, _, expected = qualify_pair(ROOT, selected['path'], release)
        assert rows == selected['rows'], 'workspace changed'
        assert selected['receipt']['binary_sha256'] == expected[release.member]['sha256']
    native = native_guard(out, saved['selected'])
    save(out / 'intent.json', dict(started_at=cache.now(), native=native,
                                 plan_sha256=cache.digest(out / 'plan.json')))
    results = []
    for selected in saved['selected']:
        rows = [r for r in selected['rows'] if payload(r, selected['path'])]
        result = dict(path=selected['path'], **remove_rows(ROOT, rows))
        save(out / (Path(selected['path']).name + '.removed.json'), result)
        results.append(result)
    save(out / 'retired.json', results)
    print(json.dumps(results, indent=2))


def verify(out):
    saved = json.loads((out / 'plan.json').read_text())
    assert saved['binding'] == binding(saved['names'])
    retired = json.loads((out / 'retired.json').read_text())
    assert json.loads((out / 'intent.json').read_text())['plan_sha256'] == cache.digest(out / 'plan.json')
    assert len(retired) == len(saved['selected'])
    for selected, result in zip(saved['selected'], retired):
        relative = selected['path']
        removed = [r for r in selected['rows'] if payload(r, relative)]
        assert result == dict(path=relative,
            files=sum(r['kind'] != 'directory' for r in removed),
            directories=sum(r['kind'] == 'directory' for r in removed),
            logical_bytes=sum(r['identity']['bytes'] for r in removed if r['kind'] != 'directory'))
        expected = [r for r in selected['rows'] if not payload(r, relative)]
        actual = list(tree(ROOT, relative))
        assert len(expected) == len(actual)
        for a, b in zip(actual, expected):
            if a['kind'] == 'directory':
                assert a['path'] == b['path'] and b['kind'] == 'directory'
                assert all(a['identity'][k] == b['identity'][k]
                           for k in ('device', 'inode', 'uid', 'mode'))
            else:
                assert a == b, 'kept evidence changed'
        assert not os.path.lexists(ROOT / relative / 'archive.zip')
        assert not os.path.lexists(ROOT / relative / 'runtime')
    result = dict(qualified_at=cache.now(), workspaces=len(retired),
        removed_files=sum(r['files'] for r in retired),
        removed_directories=sum(r['directories'] for r in retired),
        logical_bytes=sum(r['logical_bytes'] for r in retired),
        kept_evidence_exact=True, regeneration=saved['regeneration'])
    save(out / 'qualified.json', result)
    print(json.dumps(result, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('controls', 'plan', 'retire', 'verify'))
    parser.add_argument('--attempt', type=int, default=1)
    parser.add_argument('--confirm', action='store_true')
    args = parser.parse_args()
    output_guard.checked_output(BASE)
    BASE.mkdir(exist_ok=True)
    assert args.attempt > 0
    out = BASE / f'attempt-{args.attempt}'
    output_guard.checked_output(out)
    if args.action == 'controls':
        sys.path.insert(0, str(TEST.parent))
        from test_browser_payload_2026_11_24 import BrowserPayloadControls
        result = unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(BrowserPayloadControls))
        assert result.wasSuccessful()
        save(BASE / (out.name + '-controls.json'), dict(head=subprocess.check_output(
            ['git', 'rev-parse', 'HEAD'], text=True).strip(), producers=producers(), exit_code=0))
    elif args.action == 'plan':
        out.mkdir(exist_ok=False)
        plan(out)
    elif args.action == 'retire':
        assert args.confirm, 'explicit --confirm required'
        retire(out)
    else:
        verify(out)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
