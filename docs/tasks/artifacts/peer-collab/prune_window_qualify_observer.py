"""Preserve DOC0302 V1 and qualify the exact observed date-panic caller frame.

The actual native bank and all runtime/archive pins remain immutable. The only
existing producer changes are reader attribution/its control and qualified-bank
selection at reader/restore boundaries. No new native outcome is inferred.
"""
from pathlib import Path
import argparse
import hashlib
import json
import runpy
import subprocess
import sys

import prune_window_observer_sources as observer_sources

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
ART = 'docs/tasks/artifacts/peer-collab/'
READER = ART + 'prune_window_readbacks.py'
CHECKPOINT = ART + 'prune_window_checkpoint.py'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def legacy_main():
    import prune_window_original_expectations as expectations
    frozen = observer_sources.load(ROOT)
    for name, source in frozen['v1'].items():
        assert (ROOT / name).read_bytes() == source, 'exact frozen V1 source required before historical mutation'
    bank = json.loads((OUT / 'inputs.json').read_text())
    expected_results = expectations.verify_bank(ROOT, bank)
    assert json.loads((OUT / 'reader_v1_result.json').read_text())['exit_code'] == 1
    assert 'chrono-0.4.45' in (OUT / 'reader_v1.log').read_text()
    for field in ('inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    revision = OUT / 'observer_revision'
    assert not revision.exists(), 'preserve existing observer revision'
    revision.mkdir()
    originals = {name: (ROOT / name).read_text() for name in (READER, CHECKPOINT)}
    for name, source in originals.items():
        (revision / Path(name).name).write_text(source)
    old = originals[READER]
    old_frame = """        if case != 'store_unsupported':
            assert 'panicked at' in segment and 'chrono-0.4.45' in segment
        else:"""
    new_frame = """        if case == 'duration_overflow':
            assert 'panicked at' in segment and 'chrono-0.4.45' in segment
        elif case == 'date_overflow':
            assert 'panicked at crates/reasonbraid-server/src/authority/node_admin.rs:1731:26:' in segment
        else:"""
    old_control = """    for label, old in [('panic_attribution', b'TimeDelta::seconds out of bounds'),
                       ('store_attribution', b'control api: database error:')]:"""
    new_control = """    for label, old in [('panic_attribution', b'TimeDelta::seconds out of bounds'),
                       ('date_caller_attribution', b'node_admin.rs:1731:26'),
                       ('store_attribution', b'control api: database error:')]:"""
    old_bank = "    bank = json.loads((OUT / 'inputs.json').read_text())"
    new_bank = "    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())"
    new = old
    for before, after in ((old_frame, new_frame), (old_control, new_control), (old_bank, new_bank)):
        assert new.count(before) == 1
        new = new.replace(before, after)
    assert new[:new.index('def native(')] == old[:old.index('def native(')], 'all state/admission checks exact'
    (ROOT / READER).write_text(new)
    checkpoint = originals[CHECKPOINT]
    start = checkpoint.index('def restore():')
    assert checkpoint[start:].count(old_bank) == 1
    changed = checkpoint[:start] + checkpoint[start:].replace(old_bank, new_bank)
    (ROOT / CHECKPOINT).write_text(changed)
    qualified = json.loads(json.dumps(bank))
    for name in (READER, CHECKPOINT):
        qualified['producers'][name] = pin((ROOT / name).read_bytes())
    qualified['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
    assert qualified['inputs'] == bank['inputs']
    assert qualified['original_inputs'] == bank['original_inputs']
    assert qualified['historical_producers'] == bank['historical_producers']
    assert qualified['archive'] == bank['archive']
    (OUT / 'inputs_qualified.json').write_text(json.dumps(qualified, indent=2) + '\n')
    raw = (OUT / 'command-1.log').read_bytes()
    expected = expected_results
    before = runpy.run_path(str(revision / Path(READER).name))
    after = runpy.run_path(str(ROOT / READER))
    try:
        before['native'](raw, expected)
    except AssertionError:
        old_refused = True
    else:
        raise AssertionError('old frame assertion did not reproduce its failure')
    actual = after['native'](raw, expected)
    for row in actual['rows']:
        before['state'](row)
        after['state'](row)
    text = raw.decode()
    segment = text.split('PRUNE_WINDOW_BEGIN date_overflow', 1)[1].split('PRUNE_WINDOW_JSON ', 1)[0]
    assert 'chrono-0.4.45' not in segment
    source = (ROOT / 'crates/reasonbraid-server/src/authority/node_admin.rs').read_text().splitlines()
    assert source[1730].strip() == 'let cutoff = at - Duration::seconds(min_age_seconds);'
    report = dict(returncode=0, old_native_refused=old_refused, new_native_accepted=True,
                  unchanged_state_predicates=True, all_seven_states_pass_both_readers=True,
                  actual_caller_frame='crates/reasonbraid-server/src/authority/node_admin.rs:1731:26',
                  native_summary=actual['summary'], runtime_inputs=len(bank['inputs']),
                  historical_producers=len(bank['historical_producers']),
                  old_producers={name: bank['producers'][name] for name in originals},
                  qualified_producers={name: qualified['producers'][name] for name in originals},
                  actual_bank=pin((OUT / 'inputs.json').read_bytes()),
                  qualified_bank=pin((OUT / 'inputs_qualified.json').read_bytes()))
    (OUT / 'observer_revision_verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print('V1 exact frame rejection reproduced; V2 actual caller frame accepted/all seven states unchanged')


def source_only(destination):
    return observer_sources.generate(ROOT, destination, Path(__file__).relative_to(ROOT).as_posix())


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/observers.json')
    args = parser.parse_args(arguments)
    try:
        if args.source_only is None:
            legacy_main()
        else:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
    except (OSError, ValueError, SyntaxError, AssertionError, subprocess.SubprocessError) as error:
        print(f'frozen observer preparation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
