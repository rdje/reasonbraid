"""Verify the archived historical mapped-library bytes against their fixed map.

The copy was made with O_NOFOLLOW source, exclusive destination, identical mode,
fsync and before/after source identity checks before any cache retirement. This
reader consumes that retained copy; it never deletes or replaces a cache file.
"""
from pathlib import Path
import hashlib
import json
import stat

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/disk_review_2026-10-25/retained_diagnostic'


def main():
    record = json.loads((OUT / 'map.json').read_text())
    assert record['source'] == 'target/debug/deps/libasn1_rs_derive-5b39009ea2780f94.dylib'
    assert record['retained'] == 'target/disk_review_2026-10-25/retained_diagnostic/libasn1_rs_derive-5b39009ea2780f94.dylib'
    assert record['bytes'] == 3693240
    assert record['sha256'] == '06165e4229313de537e72879a304521cf4cd107aedbe4bee0c5c151df036f5e5'
    path = ROOT / record['retained']
    metadata = path.lstat()
    assert stat.S_ISREG(metadata.st_mode) and metadata.st_dev == ROOT.stat().st_dev
    assert metadata.st_size == record['bytes'] and stat.S_IMODE(metadata.st_mode) == record['mode'] == 0o700
    with path.open('rb') as source:
        assert hashlib.file_digest(source, 'sha256').hexdigest() == record['sha256']
    print('retained diagnostic: exact 3693240 bytes/mode/hash, repository volume')


if __name__ == '__main__':
    main()
