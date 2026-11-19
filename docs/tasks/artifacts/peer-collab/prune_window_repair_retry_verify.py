"""Qualify interrupted-attempt custody and exact observer-only retry changes."""
from copy import deepcopy
from datetime import datetime
from pathlib import Path
import argparse
import hashlib
import json
import runpy
import subprocess
import sys

import prune_window_expectation_custody as expectations

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'
ART = 'docs/tasks/artifacts/peer-collab/'
CAPTURE = OUT / 'rust_restart'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def check(bank, old, receipt, before, after, producer_texts, changes):
    assert receipt['returncode'] == 0 and receipt['inverse_exact'] is True
    assert receipt['no_lint_verdict_from_attempt1'] is True
    assert receipt['interrupted_tool']['consumed'] is True and receipt['interrupted_tool']['exit_code'] == 130
    for field in ('inputs', 'original_inputs', 'historical_producers', 'expected_suites', 'source_identity', 'original_native', 'expected_source'):
        assert bank[field] == old[field], field
    assert len(bank['inputs']) == 520 and len(bank['historical_producers']) == 21
    assert bank['verification_environment'] == {'CARGO_BUILD_JOBS': '1'}
    assert after['returncode'] == 0 and not after['remaining'] and after['signal'] == 'SIGINT'
    assert before['pgid'] == after['pgid'] and before['own_ps_visible'] is True
    assert before['source_bank'] == pin((OUT / 'inputs.json').read_bytes())
    assert before['producer'] == bank['producers'][ART + 'prune_window_repair_retry.py']
    assert f'n{ROOT}\n' in before['cwd_projection']
    gates = json.loads((CAPTURE / 'attempt1/rust_gates.json').read_text())
    assert len(gates) == 1 and gates[0]['state'] == 'running'
    elapsed = datetime.fromisoformat(before['at']) - datetime.fromisoformat(gates[0]['started_at'])
    assert elapsed.total_seconds() >= 7200
    for name, recorded in receipt['retained_files'].items():
        assert pin((CAPTURE / 'attempt1' / name).read_bytes()) == recorded, name
    assert (CAPTURE / 'attempt1/inputs.json').read_bytes() == (OUT / 'inputs.json').read_bytes()
    changed = {name for name in old['producers'] if bank['producers'][name] != old['producers'][name]}
    assert changed == set(changes) == set(receipt['changed_producers'])
    for name, edits in changes.items():
        source = producer_texts[name]
        assert pin(source.encode()) == bank['producers'][name]
        for previous, current in reversed(edits):
            assert source.count(current) == 1
            source = source.replace(current, previous)
        assert pin(source.encode()) == old['producers'][name]
        assert (CAPTURE / 'attempt1/producers' / name).read_text() == source
    for name in ('crates/reasonbraid-server/src/api.rs',
                 'crates/reasonbraid-server/src/authority/node_admin.rs',
                 'crates/reasonbraid-server/tests/node_inbox.rs',
                 'crates/reasonbraid-server/tests/support/prune_window.rs'):
        saved = (CAPTURE / 'attempt1/sources' / name).read_bytes()
        assert pin(saved) == old['inputs'][name] == pin((ROOT / name).read_bytes())


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--register', action='store_true')
    modes.add_argument('--expectations-only', metavar='target/FRESH/custody.json')
    args = parser.parse_args(arguments)
    if args.expectations_only is not None:
        try:
            print(json.dumps(expectations.prepare(ROOT, args.expectations_only), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'checked-window retry expectation preflight refused: {error}', file=sys.stderr)
            return 1
        return 0
    bank_path = OUT / 'inputs_qualified.json'
    bank = json.loads(bank_path.read_text())
    old = json.loads((OUT / 'inputs.json').read_text())
    expectations.verify_bank(ROOT, bank)
    expectations.verify_bank(ROOT, old)
    receipt = json.loads((CAPTURE / 'retry_prepared.json').read_text())
    before = json.loads((CAPTURE / 'retirement_before.json').read_text())
    after = json.loads((CAPTURE / 'retirement_after.json').read_text())
    helper = runpy.run_path(str(ROOT / ART / 'prune_window_repair_retry.py'))
    changes = helper['edits']()
    texts = {name: (ROOT / name).read_text() for name in changes}
    check(bank, old, receipt, before, after, texts, changes)
    faults = []
    for label in ('tool_exit', 'source_bank', 'live_group', 'observer_inverse'):
        new_bank, new_receipt, new_after, new_texts = map(deepcopy, (bank, receipt, after, texts))
        if label == 'tool_exit': new_receipt['interrupted_tool']['exit_code'] = 0
        elif label == 'source_bank': new_bank['inputs']['Cargo.lock']['sha256'] = '0' * 64
        elif label == 'live_group': new_after['remaining'] = ['still-running']
        else:
            name = next(iter(new_texts))
            new_texts[name] = '?' + new_texts[name][1:]
        try: check(new_bank, old, new_receipt, before, new_after, new_texts, changes)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed retry custody fault ' + label)
    dependencies = ['inputs.json', 'rust_attempt1_tool_result.json',
                    'rust_restart/retry_prepared.json', 'rust_restart/retirement_before.json',
                    'rust_restart/retirement_after.json']
    report = dict(returncode=0, interrupted_exit=130, source_inputs=520, historical_archives=21,
                  changed_producers=sorted(changes), inverses_exact=True, copied_faults=faults,
                  verification_environment={'CARGO_BUILD_JOBS': '1'},
                  inputs={name: pin((OUT / name).read_bytes()) for name in dependencies},
                  producer=pin(Path(__file__).read_bytes()),
                  scope='interrupted lifecycle/source custody; no lint or causal performance verdict')
    report_path = OUT / 'retry_verified.json'
    if args.register:
        assert not report_path.exists()
        report_path.write_text(json.dumps(report, indent=2) + '\n')
        bank['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
        bank['retry_verification'] = dict(path=report_path.relative_to(ROOT).as_posix(), **pin(report_path.read_bytes()))
        bank_path.write_text(json.dumps(bank, indent=2) + '\n')
    else:
        assert json.loads(report_path.read_text()) == report
        assert bank['retry_verification'] == dict(path=report_path.relative_to(ROOT).as_posix(), **pin(report_path.read_bytes()))
    print('Interrupted130/group absence/source520/history21/three exact producer inverses/four custody faults qualified')


if __name__ == '__main__':
    main()
