"""Qualify actual metadata populations and freeze eleven expected adjacent suites."""
from pathlib import Path
import hashlib
import json
import re

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
SUITES = ['node_inbox', 'node_work']


def pin(path):
    raw = path.read_bytes()
    return dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())


def parse(text):
    starts = list(re.finditer(r'^\s*Running tests/(node_inbox|node_work)\.rs \([^\n]+\)$', text, re.M))
    assert [row[1] for row in starts] == SUITES
    populations = []
    for index, start in enumerate(starts):
        suite = start[1]
        block = text[start.end():starts[index + 1].start() if index + 1 < len(starts) else len(text)]
        names = re.findall(r'^(\S+): test$', block, re.M)
        summaries = re.findall(r'^(\d+) tests?, (\d+) benchmarks?$', block, re.M)
        assert len(names) == len(set(names)) > 0 and summaries == [(str(len(names)), '0')]
        source = ROOT / f'crates/reasonbraid-server/tests/{suite}.rs'
        direct = re.findall(r'^#\[(?:tokio::)?test\]\s*(?:async\s+)?fn\s+(\w+)\s*\(', source.read_text(), re.M)
        assert set(names) == set(direct) and len(direct) == len(names), 'all native names must match these root test declarations'
        assert not re.search(r'^#\[ignore', source.read_text(), re.M)
        populations.append(dict(suite=suite, summary=['ok', str(len(names)), '0', '0', '0', '0'],
                                named_results={name: 'ok' for name in names},
                                population_source=dict(path=source.relative_to(ROOT).as_posix(), **pin(source))))
    return populations


def main():
    for name in ('metadata_tool_result.json', 'metadata_result.json'):
        if not (OUT / name).is_file():
            print('populations pending actual consumed metadata result: ' + name)
            return 2
    tool = json.loads((OUT / 'metadata_tool_result.json').read_text())
    result = json.loads((OUT / 'metadata_result.json').read_text())
    assert tool['exit_code'] == result['returncode'] == 0 and result['diagnostic_error'] is None
    started = json.loads((OUT / 'metadata_started.json').read_text())
    assert started['command'] == ['cargo', 'test', '--locked', '-p', 'reasonbraid-server',
                                  '--test', 'node_inbox', '--test', 'node_work', '--', '--list']
    assert started['driver_source'] == pin(ART / 'prune_adjacent_list.py')
    path = OUT / 'metadata_listing.log'
    assert pin(path) == result['raw']
    text = path.read_text()
    assert not re.search(r'^warning(?:\[|:)', text, re.M)
    populations = parse(text)
    assert [len(row['named_results']) for row in populations] == [12, 28]
    mutations = [
        ('suite_marker', text.replace('Running tests/node_inbox.rs', 'Running tests/wrong_suite.rs', 1)),
        ('duplicate_name', text.replace(next(iter(populations[0]['named_results'])) + ': test',
                                      (next(iter(populations[0]['named_results'])) + ': test\n') * 2, 1)),
        ('missing_footer', text.replace('12 tests, 0 benchmarks', 'footer removed', 1)),
        ('wrong_count', text.replace('28 tests, 0 benchmarks', '29 tests, 0 benchmarks', 1)),
    ]
    refused = []
    for label, faulty in mutations:
        try:
            parse(faulty)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError('copied metadata framing fault admitted: ' + label)
    prior = json.loads((OUT / 'prior_suites.json').read_text())
    expected = prior + populations
    assert len(expected) == 11 and sum(len(row['named_results']) for row in expected) == 260
    record = dict(metadata_result=result, actual_consumed_exit=0, metadata_populations=populations,
                  source_declared_names_equal=True, copied_faults=refused,
                  metadata_driver=pin(ART / 'prune_adjacent_list.py'), parser=pin(Path(__file__)),
                  expected_suites=expected, expected_total=260,
                  scope='two actual test registries plus nine prior qualified populations; metadata is not a native test outcome')
    assert not (OUT / 'populations_verified.json').exists()
    (OUT / 'populations_verified.json').write_text(json.dumps(record, indent=2) + '\n')
    print('metadata0: node_inbox12/node_work28 exact root names; four copied faults refuse; expected eleven suites260, runtime outcomes pending')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
