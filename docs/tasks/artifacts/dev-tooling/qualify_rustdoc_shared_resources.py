"""Bind native shared-resource differences to complete decoded search evidence.

Only the observed native representations are admitted; the rest stays byte-exact.
"""
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/dev_tooling/docs_confirmation'
SEARCH = BASE / 'browser_search'


def identity(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def files(path):
    return {p.relative_to(path).as_posix(): p.read_bytes()
            for p in path.rglob('*') if p.is_file()}


def qualify(before, after, crates):
    removed = set(before) - set(after)
    added = set(after) - set(before)
    pattern = re.compile(r'search\.index/(entry|path|function|type)/[0-9a-f]{10}\.js')
    assert all(pattern.fullmatch(name) for name in removed | added)
    assert Counter(pattern.fullmatch(name)[1] for name in removed) == Counter(
        pattern.fullmatch(name)[1] for name in added)
    changed = {name for name in before.keys() & after.keys() if before[name] != after[name]}
    assert changed <= {'help.html', 'settings.html', 'search.index/root.js'}
    field = rb'data-current-crate="([^"]+)"'
    for name in changed & {'help.html', 'settings.html'}:
        for data in (before[name], after[name]):
            values = re.findall(field, data)
            assert len(values) == 1 and values[0].decode() in crates
        assert re.sub(field, b'data-current-crate="SELECTED"', before[name]) == re.sub(
            field, b'data-current-crate="SELECTED"', after[name])
    roots = []
    for data in (before['search.index/root.js'], after['search.index/root.js']):
        assert data.startswith(b"rr_('") and data.endswith(b"')")
        roots.append(json.loads(data[5:-2]))
    left, right = roots
    assert left.keys() == right.keys()
    admitted = {'path': {'H'}, 'entry': {'H'}, 'function': {'H'}, 'type': {'E', 'H'}}
    for key in left:
        if left[key] == right[key]:
            continue
        assert key in admitted and left[key].keys() == right[key].keys()
        assert {sub for sub in left[key] if left[key][sub] != right[key][sub]} <= admitted[key]
    return {'added': sorted(added), 'removed': sorted(removed), 'changed': sorted(changed)}


def main():
    semantic = json.loads((SEARCH / 'semantic_verified.json').read_text())
    assert semantic['returncode'] == 0 and semantic['all_reference_remapping_exact']
    prior_data = json.loads((SEARCH / 'prior_index.json').read_text())
    fresh_data = json.loads((SEARCH / 'fresh_index.json').read_text())
    assert hashlib.sha256((SEARCH / 'prior_index.json').read_bytes()).hexdigest() == semantic['prior_dump_sha256']
    assert hashlib.sha256((SEARCH / 'fresh_index.json').read_bytes()).hexdigest() == semantic['fresh_dump_sha256']
    prior = ROOT / 'target/dev_tooling/rustdoc_links/actual_copy-3/workspace/target/api-reference-build/doc'
    fresh = ROOT / 'target/api-reference-build/doc'
    before = files(prior)
    after = files(fresh)
    assert {name: identity(data) for name, data in before.items()} == prior_data['sourceFiles']
    assert {name: identity(data) for name, data in after.items()} == fresh_data['sourceFiles']
    before['index.html'] = (ROOT / 'target/dev_tooling/rustdoc_links/actual_copy-3/original_index.html').read_bytes()
    observed = qualify(before, after, set(semantic['crates']))
    faults = []
    for name, change in (
        ('extra_asset', lambda candidate: candidate.update({'unexpected.js': b'extra'})),
        ('changed_library', lambda candidate: candidate.update({'reasonbraid_core/index.html': b'corrupt'})),
        ('changed_help', lambda candidate: candidate.update({'help.html': candidate['help.html'] + b'corrupt'})),
        ('missing_asset', lambda candidate: candidate.pop('crates.js')),
    ):
        candidate = dict(after)
        change(candidate)
        try:
            qualify(before, candidate, set(semantic['crates']))
        except AssertionError:
            faults.append(name)
        else:
            raise AssertionError('missed shared-output fault: ' + name)
    result = {'returncode': 0, 'native_variations': observed,
              'prior_files': {name: identity(data) for name, data in before.items()},
              'fresh_files': {name: identity(data) for name, data in after.items()},
              'semantic_proof': semantic, 'copied_faults_refused': faults,
              'scope': 'per-run bytes exact; cross-run native shared representation differs'}
    (BASE / 'project_run/shared_resources_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({'returncode': 0, 'variations': observed, 'copied_faults_refused': faults}))


if __name__ == '__main__':
    main()
