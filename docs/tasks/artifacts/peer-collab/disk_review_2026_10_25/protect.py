"""Hash named retained evidence, code, publication and retained debug outputs.

The census is explicit, not an assertion about every database page or artifact on
the host. Never follow a symlink or open special-file contents.
"""
from pathlib import Path
import argparse
import hashlib
import json
import os
import stat
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache

ROOT, OUT = cache.ROOT, cache.OUT
SELECTED = (
    'target/peer_adjud_r0759', 'target/peer_adjud_r0759_confirmation',
    'target/peer_adjud_reference_doc0308', 'target/peer_adjud_reference_doc0308_replay',
    'target/peer_prune_window_r0758', 'target/cleanup_2026-10-25',
    'target/peer_pg_preparation_r0752', 'target/pg-tests',
    'target/api-reference-build/doc', 'docs/book/book',
    'target/disk_review_2026-10-25/retained_diagnostic',
)


def inventory():
    device = ROOT.stat().st_dev
    pending = [ROOT / path for path in SELECTED]
    # Incremental is kept whole after its hardlink refusal. Its root identity and
    # allocated-size row are observed; no complete incremental byte-hash claim is
    # made. Every removed deps file must have one link, so it cannot alias an
    # incremental inode. Preserve the rest of debug's outputs byte-for-byte.
    excluded = {*cache.CANDIDATES, 'target/debug/incremental'}
    pending.extend(path for path in (ROOT / 'target/debug').iterdir()
                   if path.relative_to(ROOT).as_posix() not in excluded)
    names = subprocess.check_output(['git', 'ls-files', '-z'], cwd=ROOT).split(b'\0')
    suffixes = {'.rs', '.toml', '.lock', '.py', '.sh', '.js', '.cjs', '.json', '.sql'}
    pending.extend(ROOT / name.decode() for name in names if name
                   and Path(name.decode()).suffix in suffixes)
    pending.extend(Path(__file__).parent.iterdir())
    entries = {}
    while pending:
        path = pending.pop()
        key = path.relative_to(ROOT).as_posix()
        if key in entries:
            continue
        metadata = path.lstat()
        assert metadata.st_dev == device and metadata.st_uid == os.getuid(), key
        row = cache.identity(metadata)
        if stat.S_ISDIR(metadata.st_mode):
            pending.extend(path.iterdir())
        elif stat.S_ISREG(metadata.st_mode):
            descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
            with os.fdopen(descriptor, 'rb') as source:
                assert cache.identity(os.fstat(source.fileno())) == row, key
                row['sha256'] = hashlib.file_digest(source, 'sha256').hexdigest()
                assert cache.identity(os.fstat(source.fileno())) == cache.identity(metadata), key
        elif stat.S_ISLNK(metadata.st_mode):
            row['link_target'] = os.readlink(path)
        else:
            row['contents_read'] = False
        entries[key] = row
    # All sibling target roots must remain the same objects; this does not read
    # unrelated worktree/cache internals or claim their complete byte census.
    siblings = {path.name: {key: cache.identity(path.lstat())[key]
                           for key in ('device', 'inode', 'uid', 'mode')}
                for path in (ROOT / 'target').iterdir()}
    worktrees = subprocess.check_output(['git', 'worktree', 'list', '--porcelain'], cwd=ROOT, text=True)
    worktree_status = subprocess.check_output(
        ['git', '-C', 'target/mutants-wt', 'status', '--porcelain'], cwd=ROOT,
        env=dict(os.environ, GIT_OPTIONAL_LOCKS='0'), text=True)
    assert not worktree_status, 'managed worktree changed; no removal authorized'
    return dict(entries=entries, target_siblings=siblings, worktrees=worktrees,
                incremental_root=cache.identity((ROOT / 'target/debug/incremental').lstat()),
                worktree_status=worktree_status)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('phase', choices=('before', 'after'))
    phase = parser.parse_args().phase
    result = inventory()
    if phase == 'after':
        before = json.loads((OUT / 'protected_before.json').read_text())
        assert result == before['protected'], 'retained evidence/code/publication changed'
    report = dict(captured_at=cache.now(), protected=result,
                  producer_sha256=cache.digest(Path(__file__)))
    cache.save(OUT / ('protected_' + phase + '.json'), report)
    print(json.dumps(dict(phase=phase, identities=len(result['entries']),
                         hashes=sum('sha256' in row for row in result['entries'].values()),
                         sibling_roots=len(result['target_siblings']), worktree_clean=True)))


if __name__ == '__main__':
    main()
