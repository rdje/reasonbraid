"""Independently reconstruct DOC0301's frozen LIVE_STATUS rotation before its entry."""
from pathlib import Path
import hashlib
import heapq
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent/live_rotation'
meta = json.loads((OUT / 'source_identity.json').read_text())
source, frozen = [(OUT / name).read_bytes() for name in ('before.md', 'frozen_rotation.md')]
marker = b'The entries before those above were rotated'
heads = re.compile(rb'^## [^\n]*[0-9]{4}-[0-9]{2}-[0-9]{2}[^\n]*$', re.M)


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def snapshot(data):
    assert data.count(b'## Current status') == 1
    return data[data.index(b'## Current status'):heads.search(data).start()]


show = git('show', meta['commit'] + ':LIVE_STATUS.md')
assert source == show == git('cat-file', 'blob', meta['blob']) and pin(source) == meta['before']
assert pin((ROOT / 'scripts/rotate_changelog.py').read_bytes()) == meta['rotation_tool']


def proof(before, after):
    assert pin(before) == meta['before'] and before.count(marker) == after.count(marker) == 1
    cut = after.index(marker)
    prefix, suffix = after[:cut], before[cut:]
    assert before.startswith(prefix) and prefix + suffix == show and show.count(suffix) == 1
    original, kept, retired = [heads.findall(value) for value in (before, prefix, suffix)]
    assert original == kept + retired and (len(original), len(kept), len(retired)) == (28, 18, 10)
    assert snapshot(before) == snapshot(after)
    rows = [line for line in snapshot(after).splitlines() if line.startswith(b'|')]
    assert len(rows[2:]) == 14
    footer = after[cut:]
    for value in (meta['commit'], meta['blob'], meta['before']['sha256']):
        assert value.encode() in footer
    assert b'**forty-second rotation**' in footer
    assert b'`PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.3`' in footer
    assert b'52229 bytes and 753 lines' in footer
    assert b'10 record(s) rotated out, 18 kept, lossless' in footer
    assert len(after) == 31979 and 55000 - len(after) >= 22910
    return prefix, suffix


prefix, suffix = proof(source, frozen)
refused = []
for label, before, after in (
    ('source', b'?' + source[1:], frozen),
    ('retained', source, b'?' + frozen[1:]),
    ('seal_hash', source, frozen.replace(meta['before']['sha256'].encode(), b'0' * 64)),
    ('seal_commit', source, frozen.replace(meta['commit'].encode(), b'0' * 40)),
    ('retirement_count', source, frozen.replace(b'10 record(s)', b'9 record(s)')),
):
    try:
        proof(before, after)
    except AssertionError:
        refused.append(label)
    else:
        raise AssertionError('copied rotation fault admitted: ' + label)
commits = git('log', '--format=%H', meta['commit'], '--', 'LIVE_STATUS.md').decode().splitlines()
samples, history, newer = [], [], None
for commit in commits:
    data = git('show', commit + ':LIVE_STATUS.md')
    current = dict(commit=commit, size=len(data), headings=set(heads.findall(data)))
    if newer and current['headings'].issubset(newer['headings']) and newer['size'] > current['size']:
        samples.append(newer['size'] - current['size'])
        history.append(dict(newer=newer['commit'], older=commit, bytes_added=samples[-1]))
        if len(samples) == 60:
            break
    newer = current
assert len(samples) == 60
p90, median = heapq.nlargest(6, samples)[-1], heapq.nsmallest(31, samples)[-1]
assert (p90, median, p90 * 10) == (2291, 1544, 22910)
(OUT / 'independent_history_samples.json').write_text(json.dumps(history, indent=2) + '\n')
report = dict(source_commit=meta['commit'], source_blob=meta['blob'], source=pin(source),
              frozen=pin(frozen), retained_prefix=pin(prefix), retired_suffix=pin(suffix),
              permanent_status=pin(snapshot(source)), permanent_rows=14,
              complete_reconstruction_exact=True, show_cat_file_equal=True,
              kept_records=18, retired_records=10, frozen_headroom=55000 - len(frozen),
              p90=p90, median=median, derived_headroom=p90 * 10, copied_faults=refused,
              qualifier=pin(Path(__file__).read_bytes()))
(OUT / 'rotation_verified.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
