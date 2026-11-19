"""Reconstruct adjudicated registry rows from fixed authored Rust/SQL sources.

Only current, reviewed detectors execute. Historical Python and generated TSV
blobs are never inputs; the candidate worktree cannot become its own baseline.
"""
from fnmatch import fnmatchcase
import hashlib
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
from types import MappingProxyType

ROOT = Path(__file__).resolve().parents[1]
RULES = (
    'scripts/census_registry_read_reach.py',
    'scripts/census_shared_registry_writes.py',
    'scripts/census_get_route_binding.py',
    'scripts/census_route_documentation.py',
    'scripts/census_admission_paths.py',
    'scripts/check_string_continuation.py',
)
# Reviewed detector version, separate from each adjudicated data epoch.
RULES_SHA256 = '81179f154c4cf08aba5afa5371a0deec3fc558e6df3ce9a5d013f848e552d8c8'
PROFILES = {
    'read': {
        'subject': 'REASONBRAID-REPAIR-1130 (leaf PEER-COLLAB.4.4.4.2.2.2.1):',
        'sources_sha256': '14bc2cebb82da3d6bdf101c0cd041207d68346d5aa50d7004c3cd9d9d0aca4bb',
    },
    'write': {
        'subject': 'REASONBRAID-REPAIR-1119 (leaf PEER-COLLAB.4.4.3.7.4.1):',
        'sources_sha256': '8e888ea3a0e413abe69a990af360e900646f2a0540311219df0a916d9b13527f',
    },
}


def identity(entries):
    """Bind complete sorted source membership, modes, lengths and full bytes."""
    digest = hashlib.sha256()
    for name, mode, body in sorted(entries):
        digest.update(name.encode() + b'\0' + mode.encode() + b'\0')
        digest.update(str(len(body)).encode() + b'\0' + hashlib.sha256(body).digest())
    return digest.hexdigest()


def rules_identity(root=ROOT):
    entries = []
    for name in RULES:
        path = root / name
        if path.is_symlink() or not path.is_file():
            raise ValueError('regular reviewed registry detector required: ' + name)
        entries.append((name, 'source', path.read_bytes()))
    return identity(entries)


def resolve(root, subject):
    if subprocess.check_output(['git', 'rev-parse', '--is-shallow-repository'], cwd=root).strip() != b'false':
        raise ValueError('full Git history required for adjudicated registry sources')
    records = subprocess.check_output(
        ['git', 'log', '--format=%H%x00%s', '--fixed-strings', '--grep=' + subject],
        cwd=root, text=True).splitlines()
    matches = [revision for line in records
               for revision, separator, title in [line.partition('\0')]
               if separator and title.startswith(subject + ' ')]
    if len(matches) != 1 or not re.fullmatch(r'[0-9a-f]{40}', matches[0]):
        raise ValueError('one complete adjudicated registry source subject required')
    return matches[0]


def selected(name):
    return ((name.startswith('crates/') and '/src/' in name and name.endswith('.rs'))
            or (name.startswith('migrations/') and name.count('/') == 1 and name.endswith('.sql')))


class SourceTree:
    """An immutable source-only Git view, with explicit census input methods."""
    def __init__(self, root, revision):
        if not re.fullmatch(r'[0-9a-f]{40}', revision):
            raise ValueError('complete source revision required')
        raw = subprocess.check_output(['git', 'ls-tree', '-rz', '--full-tree', revision], cwd=root)
        entries = []
        for record in raw.split(b'\0'):
            if not record:
                continue
            metadata, separator, path = record.partition(b'\t')
            name = path.decode('utf-8')
            if not selected(name):
                continue
            if (not separator or PurePosixPath(name).as_posix() != name
                    or any(part in ('.', '..', '.git') for part in name.split('/'))):
                raise ValueError('canonical relative source path required')
            mode, kind, oid = metadata.decode('ascii').split()
            if mode not in ('100644', '100755') or kind != 'blob' or not re.fullmatch(r'[0-9a-f]{40}', oid):
                raise ValueError('regular authored registry source required: ' + name)
            entries.append((name, mode, oid))
        if not entries or len({name for name, _, _ in entries}) != len(entries):
            raise ValueError('nonempty unique registry source membership required')
        packed = subprocess.check_output(
            ['git', 'cat-file', '--batch'], cwd=root,
            input=''.join(oid + '\n' for _, _, oid in entries).encode())
        cursor, contents, inputs = 0, {}, []
        for name, mode, oid in entries:
            end = packed.index(b'\n', cursor)
            header = packed[cursor:end].decode('ascii').split()
            if len(header) != 3 or header[:2] != [oid, 'blob'] or not header[2].isdigit():
                raise ValueError('complete authored Git source object required')
            size = int(header[2])
            if size > 8 * 1024 * 1024:
                raise ValueError('registry source exceeds reviewed file bound')
            cursor = end + 1
            body = packed[cursor:cursor + size]
            cursor += size
            if len(body) != size or packed[cursor:cursor + 1] != b'\n':
                raise ValueError('truncated authored Git source object')
            cursor += 1
            inputs.append((name, mode, body))
            contents[name] = body.decode('utf-8')
        if cursor != len(packed):
            raise ValueError('unexpected trailing Git source data')
        self.revision = revision
        self.sha256 = identity(inputs)
        self.paths = tuple(sorted(contents))
        self._contents = MappingProxyType(contents)

    def read(self, name):
        try:
            return self._contents[str(name)]
        except KeyError as error:
            raise ValueError('required adjudicated source unavailable: ' + str(name)) from error

    def get(self, name):
        return self._contents.get(name)

    def tracked(self, pathspec):
        # Git's ordinary * pathspec crosses slashes; literal directories include descendants.
        return [name for name in self.paths
                if fnmatchcase(name, pathspec) or name.startswith(pathspec.rstrip('/') + '/')]

    def migrations(self):
        return tuple(name for name in self.paths if name.startswith('migrations/'))

    def server_files(self):
        return tuple(name for name in self.paths if name.startswith('crates/reasonbraid-server/src/'))


def rows(profile, root=ROOT):
    if profile not in PROFILES:
        raise ValueError('reviewed registry baseline profile required')
    if rules_identity(root) != RULES_SHA256:
        raise ValueError('reviewed registry detector identity changed; re-adjudication required')
    rule = PROFILES[profile]
    source = SourceTree(root, resolve(root, rule['subject']))
    if source.sha256 != rule['sources_sha256']:
        raise ValueError('complete adjudicated registry source identity changed')
    if profile == 'read':
        import census_registry_read_reach as census
    else:
        import census_shared_registry_writes as census
    return census.baseline_rows(census.collect(source))


def main(arguments):
    try:
        if len(arguments) != 1:
            raise ValueError('usage: registry_baseline_source.py read|write')
        print('\n'.join(rows(arguments[0])))
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print('REGISTRY-BASELINE-SOURCE: ' + str(error), file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
