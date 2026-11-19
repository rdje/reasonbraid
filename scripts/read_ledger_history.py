"""Read an authored ledger predecessor by its content identity, not an ancestor SHA.

The current notice's full byte/line/record/SHA declaration is checked before any
stdout. No Git writes, generated index or historical Python execution is used.
Retaining the authored blob is a prerequisite of any later history filtering.
"""
import argparse
from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import re
import stat
import subprocess
import sys

import rotate_changelog as rotation

ROOT = Path(__file__).resolve().parents[1]
LEDGERS = {name: ledger.path for name, ledger in rotation.LEDGERS.items()}
# Old unsplit live documents exceeded 1 MiB; retain a finite source-read bound.
MAX_BYTES = 2 * 1024 * 1024


@dataclass(frozen=True)
class Notice:
    ledger: str
    blob: str
    sha256: str
    size: int
    lines: int
    entries: int

    def __post_init__(self):
        if (self.ledger not in LEDGERS.values()
                or not isinstance(self.blob, str) or not re.fullmatch(r'[0-9a-f]{40}', self.blob)
                or not isinstance(self.sha256, str) or not re.fullmatch(r'[0-9a-f]{64}', self.sha256)
                or any(type(value) is not int for value in (self.size, self.lines, self.entries))
                or not 0 < self.size <= MAX_BYTES or not 0 < self.lines <= self.size
                or not 0 <= self.entries <= self.lines):
            raise ValueError('bounded canonical ledger content declaration required')


def only(pattern, text, label):
    matches = list(re.finditer(pattern, text, re.M))
    if len(matches) != 1:
        raise ValueError('one complete ledger ' + label + ' required')
    return matches[0]


def notice(text, ledger):
    if ledger not in LEDGERS.values():
        raise ValueError('known canonical ledger required')
    marker = only(r'^' + re.escape(rotation.FOOTER_START) + r'\b', text, 'notice')
    footer = text[marker.start():]
    command = only(r'^git [^\n]+$', footer, 'retrieval command').group(0)
    legacy = re.fullmatch(r'git show [0-9a-f]{40}:([A-Z_]+\.md)', command)
    content = re.fullmatch(r'git cat-file blob ([0-9a-f]{40}) # ([A-Z_]+\.md)', command)
    if not legacy and not content:
        raise ValueError('supported read-only ledger retrieval command required')
    path = legacy[1] if legacy else content[2]
    if path != ledger:
        raise ValueError('notice must name the requested ledger')
    facts = only(r'That snapshot is ([0-9]+) bytes and ([0-9]+) lines, and contains ([0-9]+) dated\nentries;',
                 footer, 'size/line/record declaration')
    identity = only(r'its Git blob is `([0-9a-f]{40})` and its SHA-256 is\n`([0-9a-f]{64})`',
                    footer, 'content identity')
    size, lines, entries = map(int, facts.groups())
    if not 0 < size <= MAX_BYTES or not 0 < lines <= size or not 0 <= entries <= lines:
        raise ValueError('bounded complete ledger facts required')
    if content and content[1] != identity[1]:
        raise ValueError('retrieval command and ledger content identity disagree')
    return Notice(ledger, identity[1], identity[2], size, lines, entries)


def git(root, *arguments):
    return subprocess.run(
        ['git', '--no-replace-objects', '-c', 'submodule.recurse=false', *arguments],
        cwd=root, capture_output=True, check=True, timeout=30).stdout


def read_blob(root, declared):
    if git(root, 'cat-file', '-t', declared.blob).strip() != b'blob':
        raise ValueError('authored ledger blob required')
    size = git(root, 'cat-file', '-s', declared.blob).strip()
    if not size.isdigit() or int(size) != declared.size or int(size) > MAX_BYTES:
        raise ValueError('declared complete ledger size required')
    body = git(root, 'cat-file', 'blob', declared.blob)
    if len(body) != declared.size or hashlib.sha256(body).hexdigest() != declared.sha256:
        raise ValueError('complete authored ledger bytes/digest changed')
    text = body.decode('utf-8')
    if b'\0' in body or body.count(b'\n') != declared.lines or len(rotation.headings(text)) != declared.entries:
        raise ValueError('complete authored ledger line/record facts changed')
    return body


def predecessor(ledger, root=ROOT):
    if ledger not in LEDGERS.values():
        raise ValueError('known canonical ledger required')
    path = root / ledger
    if path.is_symlink():
        raise ValueError('original regular ledger notice required')
    with path.open('rb') as source:
        before = os.fstat(source.fileno())
        if (not stat.S_ISREG(before.st_mode) or before.st_dev != root.stat().st_dev
                or not 0 < before.st_size <= MAX_BYTES):
            raise ValueError('bounded regular same-volume ledger notice required')
        raw = source.read(MAX_BYTES + 1)
        after = os.fstat(source.fileno())
    fields = lambda value: (value.st_dev, value.st_ino, value.st_size, value.st_mtime_ns, value.st_ctime_ns)
    if fields(before) != fields(after) or len(raw) != before.st_size:
        raise ValueError('ledger notice changed while reading')
    return read_blob(root, notice(raw.decode('utf-8'), ledger))


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ledger', choices=tuple(LEDGERS), required=True)
    args = parser.parse_args(arguments)
    try:
        body = predecessor(LEDGERS[args.ledger])
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print('LEDGER-HISTORY: refused: ' + str(error), file=sys.stderr)
        return 1
    sys.stdout.buffer.write(body)
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
