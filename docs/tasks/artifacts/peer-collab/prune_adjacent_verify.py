"""Bind eleven complete adjacent runs and retained focused signoff to exact inputs."""
from pathlib import Path
import argparse
import errno
import hashlib
import json
import re
import runpy
import subprocess
import sys

from pg_preparation_profiles_inputs import output_path

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
SUMMARY = re.compile(r'^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;.*$', re.M)


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def native(text, expected):
    summaries = list(SUMMARY.finditer(text))
    assert len(summaries) == 1
    summary = list(summaries[0].groups())
    assert summary == expected['summary']
    starts = list(re.finditer(r'^test (\S+) \.\.\. ', text, re.M))
    named = {}
    for index, start in enumerate(starts):
        end = starts[index + 1].start() if index + 1 < len(starts) else summaries[0].start()
        outcomes = re.findall(r'^(ok|FAILED|ignored)\s*$', text[start.end():end], re.M)
        assert len(outcomes) == 1 and start[1] not in named
        named[start[1]] = outcomes[0]
    assert named == expected['named_results']
    assert len(named) == int(summary[1]) and all(value == 'ok' for value in named.values())
    assert not re.search(r'^warning(?:\[|:)', text, re.M)
    return dict(summary=summary, named_results=named)


def focused():
    component = ROOT / 'target/peer_prune_r0757/repair'
    record = json.loads((component / 'signoff_verified.json').read_text())
    assert record['returncode'] == 0
    bank = json.loads((component / 'inputs_qualified.json').read_text())
    for group in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[group].items():
            assert pin(ROOT / name) == expected, name
    for name, expected in json.loads((component / 'diagnostic_identity.json').read_text()).items():
        assert pin(ROOT / name) == expected, name
    reader = runpy.run_path(str(ART / 'prune_qualify_repair.py'))
    actual = reader['qualify'](json.loads((component / 'native/result.json').read_text()),
                               json.loads((component / 'pg_tool_result.json').read_text()), bank)
    assert json.loads(json.dumps(actual)) == record['focused']
    assert json.loads((component / 'rust_gates_tool_result.json').read_text())['exit_code'] == 0
    gates = json.loads((component / 'rust_gates.json').read_text())
    assert [row['gate'] for row in gates] == ['strict_clippy', 'library', 'fmt']
    for row in gates:
        assert row['returncode'] == 0 and row['state'] == 'completed'
        output = row['output']
        assert pin(ROOT / output['path']) == {key: output[key] for key in ('bytes', 'sha256')}
    text = (component / 'library.log').read_text()
    names = re.findall(r'^test (\S+) \.\.\. (ok|FAILED|ignored)(?:,.*)?$', text, re.M)
    assert len(names) == len(dict(names)) == 297 and dict(names) == record['library_named_results']
    assert [list(match.groups()) for match in SUMMARY.finditer(text)] == [['ok', '293', '0', '4', '0', '0']]
    assert record['native']['cluster_removed'] and not (ROOT / record['native']['cluster']).exists()
    return dict(summary=list(actual['summary']), bounded_lifetime=actual['bounded_prune_snapshots'],
                bounded_shared=actual['shared_snapshots'], library_names=297,
                library_summary=record['library_summary'], source_inputs=len(bank['inputs']))


def verify_manifest(root, bank):
    import prune_adjacent_expected_sources as plans
    expected = plans.verified(root, bank.get('expected_source'))
    if bank.get('expected_suites') != expected or bank.get('expected_manifest') != bank['expected_source']['result']:
        raise ValueError('adjacent native bank must match checked plan and manifest')
    required = plans.producer_files(root, bank['expected_source'])
    if any(bank.get('producers', {}).get(name) != value for name, value in required.items()):
        raise ValueError('adjacent native bank must bind complete plan source/input custody')
    manifest = bank['expected_manifest']
    assert set(manifest) == {'path', 'bytes', 'sha256'}, 'current target manifest custody required'
    path = output_path(root, Path(manifest['path']))
    assert not path.is_symlink() and path.is_file() and path.stat().st_dev == root.stat().st_dev
    assert pin(path) == {key: manifest[key] for key in ('bytes', 'sha256')}
    assert json.loads(path.read_text()) == bank['expected_suites']


def verify():
    bank_path = OUT / 'inputs_qualified.json'
    bank = json.loads((bank_path if bank_path.exists() else OUT / 'inputs.json').read_text())
    import adjacent_collector_custody as collector
    collector.verify_native_bank(ROOT, bank)
    tool = json.loads((OUT / 'pg_tool_result.json').read_text())
    completed = json.loads((OUT / 'result.json').read_text())
    assert tool['exit_code'] == completed['public_returncode'] == 0
    assert completed['diagnostic_error'] is None
    assert completed['outer'] == pin(OUT / 'pg.log')
    outer = (OUT / 'pg.log').read_bytes()
    suites = bank['expected_suites']
    assert len(suites) == 11
    commands = re.findall(r'^pg-tests: running cargo test --locked -p reasonbraid-server --test (\S+)$', outer.decode(), re.M)
    assert commands == [row['suite'] for row in suites]
    summaries = [list(match.groups()) for match in SUMMARY.finditer(outer.decode())]
    assert len(summaries) == 11
    assert set(completed['raw_commands']) == {f'command-{index}.log' for index in range(1, 12)}
    rows = []
    for index, expected in enumerate(suites, 1):
        name = f'command-{index}.log'
        path = OUT / name
        raw = path.read_bytes()
        assert completed['raw_commands'][name] == pin(path)
        assert outer.count(raw) == 1
        parsed = native(raw.decode(), expected)
        assert parsed['summary'] == summaries[index - 1]
        rows.append(dict(suite=expected['suite'], **parsed, raw=pin(path), outer_occurrences=1))
    for group in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[group].items():
            assert pin(ROOT / name) == expected, name
    verify_manifest(ROOT, bank)
    for label in ('focused_bank', 'focused_signoff', 'prior_verification'):
        source = bank[label]
        assert pin(ROOT / source['path']) == {key: source[key] for key in ('bytes', 'sha256')}
    assert pin(OUT / 'metadata_listing.log') == bank['metadata_raw']
    assert pin(OUT / 'populations_verified.json') == bank['metadata_population']
    metadata = json.loads((OUT / 'metadata_result.json').read_text())
    metadata_tool = json.loads((OUT / 'metadata_tool_result.json').read_text())
    assert metadata_tool['exit_code'] == metadata['returncode'] == 0
    assert metadata['diagnostic_error'] is None and metadata['raw'] == bank['metadata_raw']
    population = json.loads((OUT / 'populations_verified.json').read_text())
    assert population['expected_suites'] == suites and population['expected_total'] == 260
    assert population['actual_consumed_exit'] == 0 and len(population['copied_faults']) == 4
    assert population['metadata_result']['raw'] == pin(OUT / 'metadata_listing.log')
    retained = focused()
    assert retained['summary'] == ['ok', '87', '0', '0', '0', '0']
    total = sum(len(row['named_results']) for row in rows)
    assert total == 260
    return dict(actual_consumed_exit=0, adjacent=rows, adjacent_passed=total,
                focused_reused=retained, raw=pin(OUT / 'pg.log'),
                source_inputs=len(bank['inputs']), historical_producers=len(bank['historical_producers']),
                scope='eleven fresh adjacent suites260 plus separately retained focused87; no transitive toolchain or exhaustive process-history claim')


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--final', action='store_true')
    modes.add_argument('--expectations-only', metavar='target/FRESH/plan.json')
    args = parser.parse_args(arguments)
    if args.expectations_only is not None:
        import prune_adjacent_expected_sources as plans
        try:
            receipt = plans.generate(ROOT, args.expectations_only)
            verify_manifest(ROOT, {'expected_source': receipt, 'expected_suites': plans.verified(ROOT, receipt),
                'expected_manifest': receipt['result'], 'producers': plans.producer_files(ROOT, receipt)})
            print(json.dumps(receipt, sort_keys=True))
            return 0
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'adjacent plan preflight refused: {error}', file=sys.stderr)
            return 1
    required = ['inputs.json', 'result.json', 'pg_tool_result.json']
    if args.final:
        required += ['metadata_closed.json', 'native_closed.json', 'verified.json', 'reader_controls_verified.json']
    for name in required:
        if not (OUT / name).is_file():
            print('adjacent qualification pending actual consumed result: ' + name)
            return 2
    record = verify()
    if args.final:
        assert record == json.loads((OUT / 'verified.json').read_text())
        controls = json.loads((OUT / 'reader_controls_verified.json').read_text())
        import adjacent_collector_custody as collector
        bank_path = OUT / 'inputs_qualified.json'
        bank = json.loads((bank_path if bank_path.exists() else OUT / 'inputs.json').read_text())
        collector.verify_native_bank(ROOT, bank)
        assert controls == bank['controls_source'], 'final controls must match the bound full report'
        assert len(controls['copied_faults']) == 8
        closures = {}
        for label in ('metadata', 'native'):
            closed = json.loads((OUT / (label + '_closed.json')).read_text())
            assert closed['returncode'] == 0 and closed['remaining'] == []
            assert closed['own_ps_visible'] and closed['known_repo_file_visible']
            assert closed['ps_returncode'] == closed['lsof_returncode'] == 0
            closures[label] = closed
        closed = closures['native']
        assert closed['cluster_removed'] and not (ROOT / closed['cluster']).exists()
        assert closed['port_connect_ex'] == errno.ECONNREFUSED
        record.update(closures=closures, reader_controls=controls, qualifier=pin(Path(__file__)))
    destination = 'final_verified.json' if args.final else 'verified.json'
    (OUT / destination).write_text(json.dumps(record, indent=2) + '\n')
    print('adjacent260 exact names/raw; retained focused87/four lifetime/Shared3/library297; source519/history20 exact')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
