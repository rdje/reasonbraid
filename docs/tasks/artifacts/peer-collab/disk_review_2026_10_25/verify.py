"""Join actual disk-retirement receipts without inventing lost tool exits.

Owner: PEER-COLLAB.4.3.2.2.2.3.37.2. This reader removes nothing. Logical
file lengths, attributed allocated KiB and observed volume totals are separate.
"""
from pathlib import Path
import argparse
import copy
import gzip
import hashlib
import json
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache

ROOT, OUT = cache.ROOT, cache.OUT
REQUIRED = ('protect_before', 'retire', 'residue', 'protect_after',
            'allocated_after', 'retain_after', 'overlap_after')
HELD = ('target/debug/incremental', 'target/release', 'target/mutants-wt',
        'target/harness-gateway-probes', 'target/pg-tests', '.project-data',
        'target/api-reference-build')


def read(name):
    return json.loads((OUT / name).read_text())


def allocated(record):
    assert record['native_child_exit'] == 0
    assert record['command'] == ['du', '-xk', '-d', '3', '.']
    return {row['path']: row['allocated_kib'] for row in record['allocated_du']}


def qualify(data):
    tools = data['tools']
    assert set(tools) == set(REQUIRED)
    assert all(row['exit_code'] == 0 and row['consumed'] is True for row in tools.values())
    counts, retired, residue = (data[name] for name in ('counts', 'retired', 'residue'))
    assert counts['selected_files'] > 0
    assert retired['removed_files'] == counts['selected_files']
    assert retired['removed_directories'] == counts['selected_directories']
    assert retired['logical_bytes'] == counts['selected_logical_bytes']
    assert retired['retained_manifest_entries'] == counts['retained_entries']
    assert residue['exact_retained_entries'] == counts['retained_entries']
    assert residue['all_selected_entries_absent'] is True
    assert data['intent']['validated_entries'] == counts['entries']
    assert data['intent']['manifest_sha256'] == data['manifest_sha256']
    assert data['protected_before'] == data['protected_after']
    assert data['native']['visibility_positive'] is True
    assert data['native']['compilers'] == data['native']['debug_handles'] == 0
    before, after = (allocated(data[name]) for name in ('before', 'after'))
    for name in HELD:
        assert before[name] == after[name], ('retained allocated size changed', name)
    assert before['target/debug'] > after['target/debug']
    assert before['target/debug/deps'] > after['target/debug/deps']
    assert data['original_outer_exits'] == {'census31295': None, 'freeze69832': None}
    return dict(selected_files=counts['selected_files'], logical_bytes=retired['logical_bytes'],
                retained_entries=counts['retained_entries'],
                observed_allocated_debug_delta_kib=before['target/debug'] - after['target/debug'],
                attributed_deps_delta_kib=before['target/debug/deps'] - after['target/debug/deps'],
                observed_project_delta_kib=before['.'] - after['.'],
                retained_allocations_equal=list(HELD))


def refusals(data):
    def retained_allocation(changed):
        next(row for row in changed['after']['allocated_du']
             if row['path'] == HELD[0])['allocated_kib'] = -1

    mutations = (
        ('pending_tool', lambda d: d['tools']['retire'].update(consumed=False)),
        ('nonzero_tool', lambda d: d['tools']['retire'].update(exit_code=1)),
        ('file_count', lambda d: d['retired'].update(removed_files=d['retired']['removed_files'] + 1)),
        ('logical_bytes', lambda d: d['retired'].update(logical_bytes=d['retired']['logical_bytes'] + 1)),
        ('residue', lambda d: d['residue'].update(all_selected_entries_absent=False)),
        ('retained_count', lambda d: d['residue'].update(exact_retained_entries=0)),
        ('manifest_pin', lambda d: d['intent'].update(manifest_sha256='wrong')),
        ('protected_evidence', lambda d: d['protected_after'].update(tampered=True)),
        ('native_visibility', lambda d: d['native'].update(visibility_positive=False)),
        ('active_compiler', lambda d: d['native'].update(compilers=1)),
        ('active_handle', lambda d: d['native'].update(debug_handles=1)),
        ('retained_allocation', retained_allocation),
        ('invented_original_exit', lambda d: d['original_outer_exits'].update(census31295=0)),
    )
    caught = []
    for label, mutate in mutations:
        changed = copy.deepcopy(data)
        mutate(changed)
        try:
            qualify(changed)
        except AssertionError:
            caught.append(label)
        else:
            raise AssertionError('missed copied fault: ' + label)
    return caught


def synthetic_controls():
    paths = ('.', 'target', 'target/debug', 'target/debug/deps', *HELD)
    before = dict(native_child_exit=0, command=['du', '-xk', '-d', '3', '.'],
                  allocated_du=[dict(path=name, allocated_kib=100) for name in paths])
    after = copy.deepcopy(before)
    for row in after['allocated_du'][:4]:
        row['allocated_kib'] = 60
    counts = dict(entries=6, selected_files=3, selected_directories=0,
                  selected_logical_bytes=41, retained_entries=3)
    data = dict(tools={name: dict(exit_code=0, consumed=True) for name in REQUIRED},
                counts=counts, retired=dict(removed_files=3, removed_directories=0,
                                           logical_bytes=41, retained_manifest_entries=3),
                residue=dict(exact_retained_entries=3, all_selected_entries_absent=True),
                intent=dict(validated_entries=6, manifest_sha256='fixture'), manifest_sha256='fixture',
                protected_before={'fixture': 'exact'}, protected_after={'fixture': 'exact'},
                native=dict(visibility_positive=True, compilers=0, debug_handles=0),
                before=before, after=after,
                original_outer_exits={'census31295': None, 'freeze69832': None})
    result = qualify(data)
    assert result['logical_bytes'] == 41 and result['observed_allocated_debug_delta_kib'] == 40
    return dict(returncode=0, scope='synthetic receipt-join controls; not native cleanup',
                positive=result, copied_faults=refusals(data))


def native_data():
    meta = read('manifest.json')
    assert meta['candidates'] == ['target/debug/deps']
    assert meta['manifest_sha256'] == cache.digest(OUT / 'manifest.jsonl.gz')
    assert meta['producer_sha256'] == cache.digest(Path(cache.__file__))
    counts = dict(entries=0, selected_files=0, selected_directories=0,
                  selected_logical_bytes=0, retained_entries=0)
    with gzip.open(OUT / 'manifest.jsonl.gz', 'rt') as source:
        for line in source:
            row = json.loads(line)
            counts['entries'] += 1
            assert row['path'] == 'target/debug/deps' or row['path'].startswith('target/debug/deps/')
            if row['directory']:
                assert row['path'] == 'target/debug/deps' and row['keep'] is True
            else:
                assert row['keep'] == (row['identity']['links'] != 1)
            if row['keep']:
                counts['retained_entries'] += 1
            elif row['directory']:
                counts['selected_directories'] += 1
            else:
                counts['selected_files'] += 1
                counts['selected_logical_bytes'] += row['identity']['bytes']
    intent, native = read('retire_intent.json'), read('native_before_retire.json')
    assert native['positive_exit'] == native['ps_exit'] == native['handles_exit'] == 0
    assert str(Path(cache.__file__).resolve()) in native['positive']
    prefix = str(ROOT / 'target/debug')
    assert not any(line.startswith('n') and (line[1:] == prefix or line[1:].startswith(prefix + '/'))
                   for line in native['handles'].splitlines())
    assert read('allocated_before_confirm_child_result.json')['native_child_exit'] == 0
    assert read('allocated_after_child_result.json')['native_child_exit'] == 0
    child = read('retire_child_result.json')
    assert child['native_child_exit'] == 0
    assert child['cache_sha256'] == meta['producer_sha256']
    for phase in ('before_confirm', 'after'):
        assert read('allocated_' + phase + '.json')['raw_sha256'] == cache.digest(OUT / ('allocated_' + phase + '_du.log'))
    assert json.loads((OUT / 'retire.log').read_text()) == read('retired.json')
    assert json.loads((OUT / 'residue.log').read_text()) == read('residue.json')
    data = dict(tools=read('operation_tool_results.json'), counts=counts,
                retired=read('retired.json'), residue=read('residue.json'), intent=intent,
                manifest_sha256=meta['manifest_sha256'],
                protected_before=read('protected_before.json')['protected'],
                protected_after=read('protected_after.json')['protected'], native=intent['native'],
                before=read('allocated_before_confirm.json'), after=read('allocated_after.json'),
                original_outer_exits={'census31295': read('dispatcher_restart_1.json')['census_outer_exit'],
                                      'freeze69832': read('freeze_attempt1/result.json')['original_outer_exit']})
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        result = synthetic_controls()
        cache.save(OUT / 'qualifier_controls.json', result)
    else:
        data = native_data()
        result = dict(returncode=0, verified_at=cache.now(), summary=qualify(data),
                      copied_faults=refusals(data),
                      before_volume_df=data['before']['volume_df'],
                      after_volume_df=data['after']['volume_df'],
                      protected_identities=len(data['protected_before']['entries']),
                      protected_hashes=sum('sha256' in row for row in data['protected_before']['entries'].values()),
                      original_outer_exits=data['original_outer_exits'],
                      producer_sha256=cache.digest(Path(__file__)),
                      scope='bounded deps retirement; allocated delta is not exclusive volume recovery')
        cache.save(OUT / 'qualified.json', result)
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
