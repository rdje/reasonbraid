"""Preserve current adjudication evidence and the complete prior API/book.

No link is followed and no special file is opened. This observer deletes nothing.
"""
from datetime import datetime, timezone
from pathlib import Path
import argparse
import hashlib
import json
import os
import stat
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/cleanup_2026-10-25'
ART = ROOT / 'docs/tasks/artifacts/peer-collab/cleanup_2026_10_25'


def inventory():
    device = ROOT.stat().st_dev
    selected = [ROOT / 'target/peer_adjud_r0759',
                ROOT / 'target/peer_prune_window_r0758/confirmation/reference/candidate/artifact',
                ROOT / 'target/peer_prune_window_r0758/confirmation/reference/candidate/artifact_manifests.json',
                ROOT / 'scripts/census_pg_test_clusters.py', ROOT / 'scripts/project_env.py', ART]
    entries = {}
    while selected:
        path = selected.pop()
        metadata = path.lstat()
        assert metadata.st_dev == device, path
        row = dict(device=metadata.st_dev, inode=metadata.st_ino,
                   mode=stat.S_IMODE(metadata.st_mode), kind=stat.S_IFMT(metadata.st_mode),
                   links=metadata.st_nlink)
        if stat.S_ISDIR(metadata.st_mode):
            selected.extend(path.iterdir())
        elif stat.S_ISREG(metadata.st_mode):
            digest = hashlib.sha256()
            with path.open('rb') as source:
                while chunk := source.read(1024 * 1024):
                    digest.update(chunk)
            row.update(bytes=metadata.st_size, sha256=digest.hexdigest())
        elif stat.S_ISLNK(metadata.st_mode):
            row['link_target'] = os.readlink(path)
        else:
            row['contents_read'] = False
        key = path.relative_to(ROOT).as_posix()
        assert key not in entries, key
        entries[key] = row
    return entries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('phase', choices=('before', 'after'))
    phase = parser.parse_args().phase
    entries = inventory()
    base = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    result = dict(returncode=0, phase=phase, base_commit=base,
                  repository_device=ROOT.stat().st_dev,
                  captured_at=datetime.now(timezone.utc).isoformat(), entries=entries)
    if phase == 'after':
        before = json.loads((OUT / 'protection_before.json').read_text())
        assert before['base_commit'] == base and before['entries'] == entries
    with (OUT / ('protection_' + phase + '.json')).open('x') as output:
        output.write(json.dumps(result, indent=2) + '\n')
    print(f'{phase}: {len(entries)} protected directory/file/link/special identities exact; no special contents read')


if __name__ == '__main__':
    main()
