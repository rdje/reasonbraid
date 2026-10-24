"""Independently reconstruct the frozen DEV_NOTES rotation before its own entry."""
from pathlib import Path
import hashlib
import heapq
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/cleanup_2026-10-24/dev_rotation'
meta = json.loads((OUT / 'source_identity.json').read_text())
source = (OUT / 'before.md').read_bytes()
frozen = (OUT / 'frozen_rotation.md').read_bytes()
marker = b'The entries before those above were rotated'
heads = re.compile(rb'^## [^\n]*[0-9]{4}-[0-9]{2}-[0-9]{2}[^\n]*$', re.M)


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


show = git('show', meta['commit'] + ':DEV_NOTES.md')
assert source == show == git('cat-file', 'blob', meta['blob'])
assert pin(source) == meta['before']
assert pin((ROOT / 'scripts/rotate_changelog.py').read_bytes()) == meta['rotation_tool']


def proof(before, after):
    assert pin(before) == meta['before']
    assert before.count(marker) == after.count(marker) == 1
    cut = after.index(marker)
    prefix, suffix = after[:cut], before[cut:]
    assert before.startswith(prefix) and prefix + suffix == show
    assert show.count(suffix) == 1
    original, kept, retired = [list(heads.findall(x)) for x in (before, prefix, suffix)]
    assert len(original) == 42 and len(kept) == 23 and len(retired) == 19
    assert original == kept + retired
    footer = after[cut:]
    for value in (meta['commit'], meta['blob'], meta['before']['sha256']):
        assert value.encode() in footer
    assert b'**thirty-sixth rotation**' in footer
    assert b'`PEER-COLLAB.4.3.2.2.2.3.33`' in footer
    assert b'71872 bytes and 1114 lines' in footer
    assert b'19 record(s) rotated out, 23 kept, lossless' in footer
    assert len(after) == 39656 and 76000 - len(after) >= 35020
    return prefix, suffix


prefix, suffix = proof(source, frozen)
refused = []
for name, before, after in (
    ('source', b'?' + source[1:], frozen),
    ('retained', source, b'?' + frozen[1:]),
    ('seal_hash', source, frozen.replace(meta['before']['sha256'].encode(), b'0' * 64)),
    ('seal_commit', source, frozen.replace(meta['commit'].encode(), b'0' * 40)),
    ('retirement_count', source, frozen.replace(b'19 record(s)', b'18 record(s)')),
):
    try:
        proof(before, after)
    except AssertionError:
        refused.append(name)
    else:
        raise AssertionError('copied rotation fault admitted: ' + name)

# Independently read historical Git objects and derive the upper order statistic.
samples, history, newer = [], [], None
for commit in git('log', '--format=%H', meta['commit'], '--', 'DEV_NOTES.md').decode().splitlines():
    raw = git('show', commit + ':DEV_NOTES.md')
    current = dict(commit=commit, size=len(raw), headings=set(heads.findall(raw)))
    if newer and current['headings'].issubset(newer['headings']) and newer['size'] > current['size']:
        samples.append(newer['size'] - current['size'])
        history.append(dict(newer=newer['commit'], older=commit, bytes_added=samples[-1]))
        if len(samples) == 60:
            break
    newer = current
assert len(samples) == 60
p90, median = heapq.nlargest(6, samples)[-1], heapq.nsmallest(31, samples)[-1]
assert (p90, median, p90 * 10) == (3502, 1742, 35020)
(OUT / 'independent_history_samples.json').write_text(json.dumps(history, indent=2) + '\n')
result = dict(source=pin(source), source_commit=meta['commit'], source_blob=meta['blob'],
              frozen=pin(frozen), retained_prefix=pin(prefix), retired_suffix=pin(suffix),
              original_records=42, kept_records=23, retired_records=19,
              show_cat_file_equal=True, complete_reconstruction_exact=True,
              p90=p90, median=median, derived_headroom=p90 * 10,
              frozen_headroom=76000 - len(frozen), copied_faults_refused=refused,
              qualifier=pin(Path(__file__).read_bytes()))
(OUT / 'rotation_verified.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))
