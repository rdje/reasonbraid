"""Join consumed focused/Rust results, exact sources and native closure for R0757."""
from pathlib import Path
import hashlib
import json
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/repair'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'


def pin(path):
    data = path.read_bytes()
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def read(name):
    return json.loads((OUT / name).read_text())


def verify_source_mechanics(source):
    assert source['qualified'], 'source preservation did not qualify'
    reconstruction = source['source_reconstruction']
    assert reconstruction['qualified'], 'source reconstruction did not qualify'
    mechanics = reconstruction['mechanics']
    assert len(mechanics) == 6 and all(row['returncode'] == 0 for row in mechanics), 'six source mechanics required'
    module = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'
    assert reconstruction['after'][module] == source['facts']['original_four_cases'], 'original source identity changed'
    return len(mechanics)


def main():
    for name in ('pg_tool_result.json', 'rust_gates_tool_result.json'):
        if not (OUT / name).is_file():
            print('signoff pending consumed actual result: ' + name)
            return 2
        assert read(name)['exit_code'] == 0, name
    bank = read('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')
    for group in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[group].items():
            assert pin(ROOT / name) == expected, name
    for name, expected in read('diagnostic_identity.json').items():
        assert pin(ROOT / name) == expected, name
    source = read('source_identity_final.log')
    assert len(source['copied_source_mutants_refused']) == 8
    operations = verify_source_mechanics(source)
    assert source['producer'] == pin(ART / 'prune_source_identity.py')
    for name, expected in source['current_inputs'].items():
        assert pin(ROOT / name) == expected, name
    focused = runpy.run_path(str(ART / 'prune_qualify_repair.py'))
    actual = focused['qualify'](read('native/result.json'), read('pg_tool_result.json'), bank)
    recorded = read('focused_verified.json')
    assert json.loads(json.dumps(actual)) == {key: recorded[key] for key in actual}
    assert len(recorded['copied_completion_faults']) == 5
    assert recorded['qualifier'] == pin(ART / 'prune_qualify_repair.py')
    protocol = read('shared_protocol_verified.json')
    assert protocol['original_actual_refusal'] and protocol['prefixed_and_unprefixed_equal']
    assert protocol['actual_rows'] == 3 and len(protocol['copied_protocol_faults']) == 3
    assert len(protocol['copied_state_faults']) == 10
    reader_name = 'docs/tasks/artifacts/peer-collab/prune_shared_readbacks.py'
    assert protocol['current_reader'] == pin(ROOT / reader_name)
    if (OUT / 'inputs_qualified.json').exists():
        original_bank = read('inputs.json')
        assert protocol['original_reader'] == original_bank['producers'][reader_name]
        assert original_bank['inputs'] == bank['inputs']
        assert original_bank['historical_producers'] == bank['historical_producers']
        assert [name for name in original_bank['producers']
                if original_bank['producers'][name] != bank['producers'][name]] == [reader_name]
    retention = read('retention_source_census.json')
    assert retention['query_count'] == 3 and retention['offered_at_occurrences'] == 0
    assert retention['body_bytes'] == source['facts']['original_body']['bytes']
    assert retention['body_sha256'] == source['facts']['original_body']['sha256']
    assert retention['qualifier'] == pin(ART / 'prune_retention_source.py')
    closed = read('native/native_closed.json')
    assert closed['cluster_removed'] and not (ROOT / closed['cluster']).exists()
    assert closed['remaining'] == [] and closed['port_connect_ex'] == 61
    assert closed['own_ps_visible'] and closed['known_repo_file_visible']
    assert closed['ps_returncode'] == closed['lsof_returncode'] == 0
    gates = read('rust_gates.json')
    expected_commands = [
        ('strict_clippy', ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-server', '--all-targets', '--', '-D', 'warnings']),
        ('library', ['cargo', 'test', '--locked', '-p', 'reasonbraid-server', '--lib']),
        ('fmt', ['cargo', 'fmt', '--all', '--', '--check']),
    ]
    assert [(row['gate'], row['argv']) for row in gates] == expected_commands
    for row in gates:
        assert row['state'] == 'completed' and row['returncode'] == 0
        evidence = row['output']
        assert pin(ROOT / evidence['path']) == {key: evidence[key] for key in ('bytes', 'sha256')}
    expected = read('library_expected.json')
    assert pin(ROOT / expected['path']) == {key: expected[key] for key in ('bytes', 'sha256')}
    text = (OUT / 'library.log').read_text()
    names = re.findall(r'^test (\S+) \.\.\. (ok|FAILED|ignored)(?:,.*)?$', text, re.M)
    assert len(names) == len(dict(names)) == 297 and dict(names) == expected['named_results']
    summaries = re.findall(r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;', text, re.M)
    assert summaries == [('ok', '293', '0', '4', '0', '0')]
    assert not re.search(r'^warning(?:\[|:)', text, re.M)
    report = dict(returncode=0, source_inputs=len(bank['inputs']), historical_producers=len(bank['historical_producers']),
                  focused=actual, shared_protocol=protocol, retention_source=retention, source_facts=source['facts'], source_faults=8, public_Git_operations=operations,
                  library_summary=summaries[0], library_named_results=dict(names), gates=gates, native=closed,
                  qualifier=pin(Path(__file__)), scope='focused caller repair only; adjacent and range checks separately owned')
    (OUT / 'signoff_verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print('signoff0: focused87/four lifetime and three Shared snapshots; strict0/library293+4 exact297/fmt0; source519/history19/Git6/source faults8; native closed')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
