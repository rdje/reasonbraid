"""Join the frozen/guarded/residue cleanup evidence and refuse copied faults."""
from copy import deepcopy
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/cleanup_2026-10-24'


def check(before, after):
    for key in ('repository_device', 'worktrees', 'clusters', 'eligible',
                'preserved_pins', 'fifo', 'unexpected_unmodelled_cluster_directories'):
        assert before[key] == after[key], key
    assert not before['eligible']
    assert not before['postgres_processes'] and not after['postgres_processes']
    assert before['native_visibility_positive'] and after['native_visibility_positive']
    assert before['fifo']['contents_read'] is False


def main():
    before = json.loads((OUT / 'freeze.json').read_text())
    after = json.loads((OUT / 'residue.json').read_text())
    check(before, after)
    raw = (OUT / 'retire.log').read_text()
    match = re.search(r'^residue verified: (\d+) cluster\(s\) remain, (\d+) bytes removed$', raw, re.M)
    assert match and int(match[1]) == len(after['clusters']) and int(match[2]) == 0
    assert 'retirable: 0; kept: ' + str(len(after['clusters'])) in raw
    previous = json.loads((ROOT / 'target/cleanup_2026-10-23/frozen.json').read_text())
    assert not set(previous['clusters']) - set(before['clusters'])
    added = set(before['clusters']) - set(previous['clusters'])
    assert added == {'target/pg-tests/run-mlo1zi8n', 'target/pg-tests/run-wmmutn2_'}
    assert all(before['clusters'][name]['tracked_citations'] for name in added)
    cache = json.loads((OUT / 'bin_log_census.json').read_text())
    files = {}
    for row in cache['cache_roots'].values():
        if row['exists']:
            assert row['rg_and_scandir_populations_equal']
            assert row['counts'].get('.log', 0) == 0
            files.update(row['files'])
    assert all(row['device'] == before['repository_device'] for row in files.values())
    faults = []
    first = next(iter(after['clusters']))
    for label in ('missing_cluster', 'changed_count', 'receipt', 'input_hash', 'fifo'):
        candidate = deepcopy(after)
        if label == 'missing_cluster': del candidate['clusters'][first]
        elif label == 'changed_count': candidate['clusters'][first]['files'] += 1
        elif label == 'receipt':
            receipts = candidate['clusters'][first]['receipts']
            receipts[next(iter(receipts))]['sha256'] = '0' * 64
        elif label == 'input_hash': candidate['preserved_pins'][0]['sha256'] = '0' * 64
        else: candidate['fifo']['mode'] = 0o666
        try:
            check(before, candidate)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed copied residue fault ' + label)
    result = {'returncode': 0, 'verified_at': datetime.now(timezone.utc).isoformat(),
              'clusters': len(after['clusters']), 'removed_paths': 0, 'removed_bytes': 0,
              'reduced': sum('retired.json' in row['receipts'] for row in after['clusters'].values()),
              'whole_cited': sum('retired.json' not in row['receipts'] for row in after['clusters'].values()),
              'new_cited_clusters': sorted(added), 'preserved_pins': len(before['preserved_pins']),
              'fifo_metadata_exact_contents_unread': True,
              'compiler_components': len(files), 'compiler_logical_bytes': sum(row['bytes'] for row in files.values()),
              'cache_logs': 0, 'top_level_logs': sum(len(row) for row in cache['top_level_logs'].values()),
              'copied_faults_refused': faults,
              'qualifier_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': 'declared main/own-worktree populations; zero guarded removals, all compiler/log data retained'}
    (OUT / 'verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
