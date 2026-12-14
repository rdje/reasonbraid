"""One checkpoint's quiescent debug-cache retirement, not an automatic cleaner.

Owner: PEER-COLLAB.4.3.2.2.2.3.37. The director accepts a cold cache rebuild.
Only deps and incremental are in scope. Keep hardlinked deps files; incremental
must be a complete ordinary single-link tree. Refuse links/special files, changed
identities, live handles or compilers. All paths are relative to the checkout.
"""
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
import argparse
import fcntl
import gzip
import hashlib
import json
import os
import stat
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/disk_review_2026-10-25'
CANDIDATES = ('target/debug/deps',)
DIRECTORY = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW


def now():
    return datetime.now(timezone.utc).isoformat()


def save(path, value):
    with path.open('x') as stream:
        json.dump(value, stream, indent=2)
        stream.write('\n')
        stream.flush()
        os.fsync(stream.fileno())


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def identity(metadata):
    return dict(device=metadata.st_dev, inode=metadata.st_ino, uid=metadata.st_uid,
                mode=metadata.st_mode, links=metadata.st_nlink, bytes=metadata.st_size,
                mtime_ns=metadata.st_mtime_ns, ctime_ns=metadata.st_ctime_ns)


def safe_parts(relative):
    parts = relative.split('/')
    assert parts and all(part not in ('', '.', '..') for part in parts), relative
    return parts


@contextmanager
def directory(root, relative):
    """Open every ancestor without following a symlink, on the root's volume."""
    descriptor = os.open(root, DIRECTORY)
    device = os.fstat(descriptor).st_dev
    try:
        for part in safe_parts(relative):
            child = os.open(part, DIRECTORY, dir_fd=descriptor)
            metadata = os.fstat(child)
            if metadata.st_dev != device or metadata.st_uid != os.getuid():
                os.close(child)
                raise AssertionError('foreign directory: ' + relative)
            os.close(descriptor)
            descriptor = child
        yield descriptor
    finally:
        os.close(descriptor)


def walk(root, relative):
    """Postorder metadata only; never open a file or follow a link."""
    with directory(root, relative) as descriptor:
        metadata = os.fstat(descriptor)
        with os.scandir(descriptor) as children:
            names = sorted(entry.name for entry in children)
        for name in names:
            child = relative + '/' + name
            metadata_child = os.stat(name, dir_fd=descriptor, follow_symlinks=False)
            assert metadata_child.st_dev == metadata.st_dev, child
            assert metadata_child.st_uid == os.getuid(), child
            if stat.S_ISDIR(metadata_child.st_mode):
                yield from walk(root, child)
            else:
                assert stat.S_ISREG(metadata_child.st_mode), 'non-regular cache entry: ' + child
                yield dict(path=child, identity=identity(metadata_child), directory=False)
        # An enumeration concurrent with mutation is not a qualified snapshot.
        assert identity(os.fstat(descriptor)) == identity(metadata), relative
        yield dict(path=relative, identity=identity(metadata), directory=True)


def planned(root, candidate):
    retained = set()
    for row in walk(root, candidate):
        path, metadata = row['path'], row['identity']
        keep = metadata['links'] != 1 if not row['directory'] else path in retained
        if keep:
            assert candidate.endswith('/deps'), 'incremental contains hardlinks'
            parent = path
            while parent.startswith(candidate):
                retained.add(parent)
                parent = parent.rsplit('/', 1)[0]
        row['keep'] = keep or path == candidate
        yield row


def freeze(root, output, candidates):
    assert not (output / 'manifest.json').exists(), 'preserve the earlier snapshot'
    summaries = []
    with gzip.open(output / 'manifest.jsonl.gz', 'xt') as stream:
        for candidate in candidates:
            count = size = 0
            retained = 0
            for row in planned(root, candidate):
                metadata = row['identity']
                retained += row['keep']
                stream.write(json.dumps(row, separators=(',', ':')) + '\n')
                if not row['directory']:
                    count += 1
                    size += metadata['bytes']
            summaries.append(dict(path=candidate, regular_files=count, logical_bytes=size,
                                  retained_paths=retained))
    with (output / 'manifest.jsonl.gz').open('rb') as stream:
        os.fsync(stream.fileno())
    result = dict(created_at=now(), candidates=list(candidates), summaries=summaries,
                  manifest_sha256=digest(output / 'manifest.jsonl.gz'),
                  producer_sha256=digest(Path(__file__)))
    save(output / 'manifest.json', result)
    return result


def records(output):
    with gzip.open(output / 'manifest.jsonl.gz', 'rt') as stream:
        for line in stream:
            yield json.loads(line)


def validate(root, output, candidates):
    meta = json.loads((output / 'manifest.json').read_text())
    assert meta['candidates'] == list(candidates)
    assert meta['manifest_sha256'] == digest(output / 'manifest.jsonl.gz')
    assert meta['producer_sha256'] == digest(Path(__file__))
    expected = records(output)
    count = 0
    for candidate in candidates:
        for row in planned(root, candidate):
            frozen = next(expected)
            assert row == frozen, row['path']
            count += 1
    assert next(expected, None) is None, 'extra manifest rows'
    return count


def native_guard(output, label, *, protected_executables=()):
    """Native visibility positive, then current compilers and candidate handles.

    Requires native process permissions. This is a quiescence observation, not a
    claim of an interoperable Cargo/rustc lock. No build may start during the act.
    """
    pid = str(os.getpid())
    with Path(__file__).open('rb'):
        positive = subprocess.run(['lsof', '-nP', '-a', '-p', pid, '-Fpn'],
                                  capture_output=True, text=True)
        assert positive.returncode == 0 and str(Path(__file__).resolve()) in positive.stdout
    ps = subprocess.run(['ps', '-Aww', '-o', 'pid=,ppid=,comm='], capture_output=True, text=True)
    handles = subprocess.run(['lsof', '-nP', '-Fpcfn'], capture_output=True, text=True)
    result = dict(observed_at=now(), positive_exit=positive.returncode,
                  positive=positive.stdout, ps_exit=ps.returncode, ps=ps.stdout,
                  handles_exit=handles.returncode, handles=handles.stdout,
                  stderr=ps.stderr + handles.stderr)
    save(output / (label + '.json'), result)
    assert ps.returncode == handles.returncode == 0
    process_ids = []
    for line in ps.stdout.splitlines():
        fields = line.split(None, 2)
        if len(fields) == 3 and Path(fields[2]).name in (
                'cargo', 'rustc', 'rustdoc', 'clippy-driver', 'cargo-clippy', 'cargo-mutants'):
            process_ids.append(fields[0])
    assert not process_ids, ('compiler alive', process_ids)
    prefix = str(ROOT / 'target/debug')
    protected = {str(ROOT / Path(*safe_parts(path))) for path in protected_executables}
    active = [line for line in handles.stdout.splitlines()
              if line.startswith('n') and line[1:] not in protected
              and (line[1:] == prefix or line[1:].startswith(prefix + '/'))]
    assert not active, ('debug handles alive', active)
    return dict(observed_at=result['observed_at'], compilers=0, debug_handles=0,
                visibility_positive=True, evidence=label + '.json')


def retire(root, output, candidates, guard):
    # All entries qualify before the first unlink; recheck each entry through
    # no-follow parent descriptors immediately before its own removal.
    count = validate(root, output, candidates)
    native = guard()
    save(output / 'retire_intent.json', dict(started_at=now(), validated_entries=count,
         manifest_sha256=digest(output / 'manifest.jsonl.gz'), native=native))
    files = directories = logical = kept = 0
    with (output / 'progress.jsonl').open('x') as progress:
        for row in records(output):
            path = row['path']
            assert any(path == candidate or path.startswith(candidate + '/') for candidate in candidates)
            safe_parts(path)
            if row['keep']:
                kept += 1
                continue
            parent, name = path.rsplit('/', 1)
            with directory(root, parent) as descriptor:
                current = os.stat(name, dir_fd=descriptor, follow_symlinks=False)
                actual = identity(current)
                expected = row['identity']
                if row['directory']:
                    # Removing children changes the directory's times/size/link count.
                    stable = ('device', 'inode', 'uid', 'mode')
                    assert all(actual[k] == expected[k] for k in stable), path
                    os.rmdir(name, dir_fd=descriptor)
                    directories += 1
                else:
                    assert actual == expected, path
                    os.unlink(name, dir_fd=descriptor)
                    files += 1
                    logical += expected['bytes']
            if (files + directories) % 1000 == 0:
                progress.write(json.dumps(dict(at=now(), removed_files=files,
                                              removed_directories=directories)) + '\n')
                progress.flush()
                os.fsync(progress.fileno())
    result = dict(finished_at=now(), removed_files=files, removed_directories=directories,
                  logical_bytes=logical, retained_manifest_entries=kept)
    save(output / 'retired.json', result)
    return result


def residue(root, output, candidates):
    expected = (row for row in records(output) if row['keep'])
    count = 0
    for candidate in candidates:
        for actual in walk(root, candidate):
            row = next(expected)
            assert actual['path'] == row['path'] and actual['directory'] == row['directory']
            if actual['directory']:
                keys = ('device', 'inode', 'uid', 'mode')
            else:
                # Deleting another link in the candidate is forbidden, so unchanged.
                keys = tuple(actual['identity'])
            assert all(actual['identity'][k] == row['identity'][k] for k in keys), actual['path']
            count += 1
    assert next(expected, None) is None
    result = dict(verified_at=now(), exact_retained_entries=count,
                  all_selected_entries_absent=True)
    save(output / 'residue.json', result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('freeze', 'validate', 'retire', 'residue'))
    parser.add_argument('--confirm', action='store_true')
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    with (OUT / 'operation.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.action == 'freeze':
            result = freeze(ROOT, OUT, CANDIDATES)
        elif args.action == 'validate':
            result = dict(validated_entries=validate(ROOT, OUT, CANDIDATES))
        elif args.action == 'retire':
            assert args.confirm, 'explicit --confirm required'
            result = retire(ROOT, OUT, CANDIDATES, lambda: native_guard(OUT, 'native_before_retire'))
        else:
            result = residue(ROOT, OUT, CANDIDATES)
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
