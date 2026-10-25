"""DOC0309: independently reconstruct the final changelog rotation and own entry."""
from pathlib import Path
import hashlib
import heapq
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_reference_doc0308_replay/ledgers'
MARKER = b'The entries before those above were rotated'
HEADS = re.compile(rb'^## [^\n]*[0-9]{4}-[0-9]{2}-[0-9]{2}[^\n]*$', re.M)


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def main():
    assert not (OUT / 'verified.json').exists(), 'preserve the completed ledger proof'
    meta = json.loads((OUT / 'source_identity.json').read_text())
    source = (OUT / 'before.md').read_bytes()
    final = (OUT / 'final_rotation.md').read_bytes()
    own = (OUT / 'own_entry.md').read_bytes()
    show = git('show', meta['commit'] + ':CHANGELOG.md')
    assert source == show == git('cat-file', 'blob', meta['blob'])
    assert pin(source) == meta['before'] and pin(own) == meta['own_entry']
    assert pin((ROOT / 'scripts/rotate_changelog.py').read_bytes()) == meta['rotation_tool']
    assert (OUT / 'actual_input.md').read_bytes().replace(own, b'', 1) == source
    tools = json.loads((OUT / 'public_tool_results.json').read_text())
    assert all(row['exit_code'] == 0 and row['consumed'] is True for row in tools.values())
    history, samples, newer = [], [], None
    for commit in git('log', '--format=%H', meta['commit'], '--', 'CHANGELOG.md').decode().splitlines():
        data = git('show', commit + ':CHANGELOG.md')
        current = dict(commit=commit, size=len(data), heads=set(HEADS.findall(data)))
        if newer and current['heads'].issubset(newer['heads']) and newer['size'] > current['size']:
            samples.append(newer['size'] - current['size'])
            history.append(dict(newer=newer['commit'], older=commit, bytes_added=samples[-1]))
            if len(samples) == 60:
                break
        newer = current
    assert len(samples) == 60
    p90 = heapq.nlargest(6, samples)[-1]
    median = heapq.nsmallest(31, samples)[-1]
    plan = (OUT / 'plan_with_entry.log').read_text()
    assert f'p90 {p90} B, median {median} B, over 60' in plan
    assert f'target headroom {p90 * 10} B' in plan

    def proof(before, after):
        assert pin(before) == meta['before'] and after.count(own) == 1
        assert before.count(MARKER) == after.count(MARKER) == 1
        without_own = after.replace(own, b'', 1)
        cut = without_own.index(MARKER)
        prefix, suffix = without_own[:cut], before[cut:]
        assert before.startswith(prefix) and prefix + suffix == show
        assert show.count(suffix) == 1
        original, retained, retired = (HEADS.findall(data) for data in (before, prefix, suffix))
        assert original == retained + retired
        assert len(HEADS.findall(after)) == len(retained) + 1
        footer = without_own[cut:]
        for value in (meta['commit'], meta['blob'], meta['before']['sha256']):
            assert value.encode() in footer
        assert f'{len(before)} bytes and {len(before.splitlines())} lines'.encode() in footer
        assert f'{len(original)} dated'.encode() in footer
        assert f'{len(retired)} record(s) rotated out, {len(retained) + 1} kept, lossless'.encode() in footer
        assert b'**eighty-fourth rotation**' in before and b'**eighty-fifth rotation**' in footer
        assert b'It carries the eighty-fourth rotation' in footer
        assert b'`PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.3.2.2`' in footer
        assert 96000 - len(after) >= p90 * 10
        return prefix, suffix, len(retained), len(retired)

    prefix, suffix, retained, retired = proof(source, final)
    assert final == (ROOT / 'CHANGELOG.md').read_bytes()
    refused = []
    for label, before, after in [
        ('source', b'?' + source[1:], final),
        ('retained', source, b'?' + final[1:]),
        ('seal', source, final.replace(meta['before']['sha256'].encode(), b'0' * 64)),
        ('own_entry', source, final.replace(own, b'', 1)),
        ('retirement_count', source, final.replace(f'{retired} record(s)'.encode(), f'{retired - 1} record(s)'.encode())),
    ]:
        try:
            proof(before, after)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError('missed rotation fault: ' + label)
    for name in ('DEV_NOTES.md', 'LIVE_STATUS.md'):
        current = (ROOT / name).read_bytes()
        assert current.count(own) == 1
        assert current.replace(own, b'', 1) == git('show', meta['commit'] + ':' + name)
    status = (ROOT / 'LIVE_STATUS.md').read_bytes()
    old_status = git('show', meta['commit'] + ':LIVE_STATUS.md')
    snapshot = lambda data: data[data.index(b'## Current status\n'):data.index(b'\n## 2026-')]
    assert snapshot(status) == snapshot(old_status)
    report = dict(returncode=0, source_commit=meta['commit'], source_blob=meta['blob'], source=pin(source),
                  final=pin(final), retained_prefix=pin(prefix), retired_suffix=pin(suffix), own_entry=pin(own),
                  predecessor_retained_records=retained, retired_records=retired, final_kept_records=retained + 1,
                  complete_reconstruction_exact=True, show_cat_file_equal=True,
                  p90=p90, median=median, sample_count=len(samples), derived_target=p90 * 10,
                  final_headroom=96000 - len(final), copied_faults=refused,
                  identical_own_entries=True, permanent_status_unchanged=True,
                  producer=pin(Path(__file__).read_bytes()))
    (OUT / 'independent_history.json').write_text(json.dumps(history, indent=2) + '\n')
    (OUT / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
