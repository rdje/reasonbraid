"""Recheck the observed same-device/inode pair; no full overlap-byte claim."""
from pathlib import Path
import json
import stat

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/disk_review_2026-10-25'


def main():
    report = json.loads((OUT / 'cross_root_hardlink.json').read_text())
    assert report['sampled_distinct_incremental_inodes'] == 100
    assert len(report['matches']) == 1
    for pair in report['matches']:
        metadata = []
        for side, prefix in (('deps', 'target/debug/deps/'), ('incremental', 'target/debug/incremental/')):
            expected = pair[side]
            assert expected['path'].startswith(prefix)
            actual = (ROOT / expected['path']).lstat()
            assert stat.S_ISREG(actual.st_mode)
            assert actual.st_dev == expected['device'] == ROOT.stat().st_dev
            assert actual.st_ino == expected['inode'] and actual.st_nlink == expected['links'] == 9
            assert actual.st_size == expected['bytes'] == 3480
            metadata.append((actual.st_dev, actual.st_ino))
        assert metadata[0] == metadata[1]
    print('one actual cross-root hardlink pair exact; separate root totals overlap')


if __name__ == '__main__':
    main()
