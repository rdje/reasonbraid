#!/usr/bin/env python3
"""Derive reviewed source inputs from authored review markers and Git sources.

No generated fingerprint inventory is versioned. A marker's introducing commit
supplies its immutable authored sources; a new staged marker needs a new owning
task record and is bound to the exact index. These are static review alarms,
never runtime qualification or permission. Full local history is required.
"""
from __future__ import annotations

from pathlib import Path
import re
import subprocess
import tomllib

RECORD = '.doctrine/source_reviews.toml'
PROFILES = frozenset({'guest_action', 'mailbox_worker', 'mailbox_source_worker'})
MAX_POLICY = 32 * 1024
MAX_SOURCE = 4 * 1024 * 1024
MAX_TASK = 8 * 1024 * 1024
UNIT = re.compile(r'[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+\Z')
LEAF = re.compile(r'[A-Z][A-Z0-9-]*(?:\.[0-9]+)+\Z')


def git(root, *args, input=None):
    return subprocess.run(
        ['git', '--no-pager', '--no-replace-objects', '-c', 'color.ui=false',
         '-c', 'submodule.recurse=false', *args],
        cwd=root, input=input, capture_output=True, check=True, timeout=30).stdout


def policy(raw):
    if type(raw) is not bytes or not 0 < len(raw) <= MAX_POLICY:
        raise ValueError('bounded authored source-review policy required')
    record = tomllib.loads(raw.decode('utf-8'))
    selected = set(record) & PROFILES
    if (set(record) != selected | {'version', 'reviews'} or not selected
            or type(record['version']) is not int or record['version'] != 1
            or type(record['reviews']) is not dict):
        raise ValueError('exact authored source-review policy schema required')
    units = set()
    lines = raw.decode('utf-8').splitlines()
    for profile in selected:
        unit = record[profile]
        if type(unit) is not str or len(unit) > 120 or not UNIT.fullmatch(unit):
            raise ValueError('canonical source-review work unit required')
        if lines.count(f'{profile} = "{unit}"') != 1:
            raise ValueError('one canonical source-review marker line required')
        units.add(unit)
    if set(record['reviews']) != units:
        raise ValueError('exact currently referenced authored reviews required')
    for review in record['reviews'].values():
        if (type(review) is not dict or set(review) != {'leaf', 'reason'}
                or type(review['leaf']) is not str or not LEAF.fullmatch(review['leaf'])
                or type(review['reason']) is not str or not review['reason'].strip()
                or len(review['reason']) > 2048):
            raise ValueError('owning leaf and explicit scoped review reason required')
    return record


class GitSources:
    """Read only regular source blobs; never descend into submodule objects."""
    def __init__(self, root: Path, revision: str | None = None):
        self.root = root
        if revision is None:
            raw = git(root, 'ls-files', '--stage', '-z')
        else:
            raw = git(root, 'ls-tree', '-r', '-z', '--full-tree', revision)
        self.entries = {}
        for row in raw.split(b'\0'):
            if not row:
                continue
            header, path = row.split(b'\t', 1)
            fields = header.decode('ascii').split()
            if revision is None:
                mode, oid, stage = fields
                if stage != '0':
                    raise ValueError('unmerged source index requires resolution')
            else:
                mode, _kind, oid = fields
            name = path.decode('utf-8')
            if name in self.entries:
                raise ValueError('unique source index path required')
            self.entries[name] = (mode, oid)
        self.paths = set(self.entries)
        self.cache = {}
        oids = sorted({oid for mode, oid in self.entries.values() if mode in ('100644', '100755')})
        sizes = git(root, 'cat-file', '--batch-check', input=''.join(oid+'\n' for oid in oids).encode())
        self.sizes = {}
        for line in sizes.decode('ascii').splitlines():
            fields = line.split()
            if len(fields) != 3 or fields[1] != 'blob' or not fields[2].isdecimal():
                raise ValueError('available regular source blob required')
            oid, _kind, size = fields
            self.sizes[oid] = int(size)
        if set(self.sizes) != set(oids):
            raise ValueError('complete source object inventory required')

    def read(self, name):
        return self._read(name, MAX_SOURCE)

    def read_task(self, name):
        """Read bounded owning documentation without widening source limits."""
        if type(name) is not str or not re.fullmatch(r'docs/tasks/[A-Z][A-Z0-9-]*\.md', name):
            raise ValueError('canonical top-level owning task record required')
        return self._read(name, MAX_TASK)

    def _read(self, name, maximum):
        if name not in self.entries:
            raise ValueError(f'reviewed source unavailable: {name}')
        mode, oid = self.entries[name]
        if mode not in ('100644', '100755') or self.sizes[oid] > maximum:
            raise ValueError(f'bounded regular reviewed source required: {name}')
        if oid not in self.cache:
            data = git(self.root, 'cat-file', 'blob', oid)
            if len(data) != self.sizes[oid]:
                raise ValueError(f'complete reviewed source bytes required: {name}')
            self.cache[oid] = data
        return self.cache[oid]

    def inventory(self, directory, *, all_files=False, directory_names=False):
        prefix = directory + '/'
        result = set()
        for name, (mode, _oid) in self.entries.items():
            if not name.startswith(prefix):
                continue
            remainder = name[len(prefix):]
            entry = prefix + remainder.split('/')[0]
            is_directory = '/' in remainder or mode in ('120000', '160000')
            if is_directory:
                result.add(entry + '/')
                if directory_names:
                    result.add(entry)
            elif all_files or entry.endswith('.py'):
                result.add(entry)
        return result


def reviewed_sources(root, profile, read_current):
    """Resolve the immutable reviewed source tree, or exact new staged review."""
    if profile not in PROFILES:
        raise ValueError('known source-review profile required')
    if git(root, 'rev-parse', '--is-shallow-repository').strip() != b'false':
        raise ValueError('complete source-review history required; shallow provenance refuses')
    index = GitSources(root)
    raw = index.read(RECORD)
    if read_current(RECORD) != raw:
        raise ValueError('authored source-review policy must match the index')
    current = policy(raw)
    if profile not in current:
        raise ValueError(f'authored source review missing: {profile}')
    unit = current[profile]
    marker = f'{profile} = "{unit}"'
    revisions = git(root, 'log', '--reverse', '--format=%H', '-S', marker,
                    'HEAD', '--', RECORD).decode('ascii').splitlines()
    head = GitSources(root, 'HEAD')
    previous = policy(head.read(RECORD)) if RECORD in head.paths else {}
    if previous.get(profile) != unit:
        if revisions:
            raise ValueError('a source-review marker cannot be reused')
        review = current['reviews'][unit]
        task = f'docs/tasks/{review["leaf"].split(".")[0]}.md'
        text = index.read_task(task).decode('utf-8')
        added = git(root, 'diff', '--cached', '--no-ext-diff', '--no-textconv',
                    '--unified=0', '--', task).decode('utf-8')
        heading = f'## Change record — {review["leaf"]}\n'
        records = [line[1:] for line in added.splitlines()
                   if line.startswith('+- Change record: ') and f' | {unit} | ' in line]
        section = text.split(heading, 1)[1].split('\n## ', 1)[0] if text.count(heading) == 1 else ''
        if len(records) != 1 or records[0] not in section.splitlines():
            raise ValueError('a new source review needs its new staged owning change record')
        return index, unit
    if not revisions:
        raise ValueError('source-review introduction is unavailable')
    if len(revisions) != 1:
        raise ValueError('one immutable source-review introduction required')
    baseline = GitSources(root, revisions[0])
    original = policy(baseline.read(RECORD))
    if (original.get(profile) != unit
            or original['reviews'].get(unit) != current['reviews'][unit]):
        raise ValueError('committed source-review meaning is immutable; use a new work unit')
    return baseline, unit
