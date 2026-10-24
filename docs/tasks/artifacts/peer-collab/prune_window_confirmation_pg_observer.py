"""Qualify neutral control-input labels without changing native predicates."""
from copy import deepcopy
from pathlib import Path
import argparse
import ast
import hashlib
import json

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/adjacent'
REVISION = OUT / 'observer_revision'
SCOPE = 'real native log inputs and synthetic completion controls; no new test execution'
EDITS = {
    ART + 'prune_window_confirmation_pg_prepare.py': [
        ("checked['prior_named_outcomes']", "checked['native_named_outcomes']"),
    ],
    ART + 'prune_window_confirmation_pg_verify.py': [
        ('Real prior logs are parser inputs;', 'Real native logs are parser inputs;'),
        ('prior_named_outcomes=sum', 'native_named_outcomes=sum'),
        ('prior real native logs and synthetic completion controls; no new native outcome', SCOPE),
        ("bank = json.loads((OUT / 'inputs.json').read_text())",
         "bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())"),
    ],
}


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def inverse(old, current, saved):
    for name, edits in EDITS.items():
        text = current[name]
        for before, after in reversed(edits):
            assert text.count(after) == 1
            text = text.replace(after, before)
        assert text == saved[name]
        assert pin(text.encode()) == old['producers'][name]


def normalize(control):
    result = deepcopy(control)
    result['native_named_outcomes'] = result.pop('prior_named_outcomes')
    result['scope'] = SCOPE
    return result


def load_source(text, name):
    # Retained code uses its original project-relative location to derive ROOT.
    namespace = dict(__name__='retained_observer', __file__=str(ROOT / name))
    exec(compile(text, str(ROOT / name), 'exec'), namespace)
    return namespace


def function_text(text, name):
    node = next(n for n in ast.parse(text).body if isinstance(n, ast.FunctionDef) and n.name == name)
    return ast.get_source_segment(text, node)


def prove(old, qualified):
    assert old['inputs'] == qualified['inputs'] and len(old['inputs']) == 520
    assert old['historical_producers'] == qualified['historical_producers']
    assert len(old['historical_producers']) == 21
    assert old['expected_suites'] == qualified['expected_suites']
    saved = {name: (REVISION / 'sources' / name).read_text() for name in EDITS}
    current = {name: (ROOT / name).read_text() for name in EDITS}
    inverse(old, current, saved)
    name = ART + 'prune_window_confirmation_pg_verify.py'
    assert function_text(saved[name], 'completed') == function_text(current[name], 'completed')
    original = load_source(saved[name], name)
    corrected = load_source(current[name], name)
    expected = old['expected_suites']
    raws = [(OUT / 'native' / f'command-{i}.log').read_bytes() for i in range(1, len(expected) + 1)]
    outer = (OUT / 'native/pg.log').read_bytes()
    result = json.loads((OUT / 'native/result.json').read_text())
    tool = json.loads((OUT / 'pg_tool_result.json').read_text())
    assert original['completed'](result, tool, raws, outer, expected) == corrected['completed'](result, tool, raws, outer, expected)
    before = original['controls'](expected, raws)
    after = corrected['controls'](expected, raws)
    assert normalize(before) == after
    assert before == json.loads((REVISION / 'verified.json').read_text())['controls']
    assert after['native_named_outcomes'] == 220
    assert len(after['protocol_faults']) == len(after['completion_faults']) == 8
    faults = []
    damaged = deepcopy(current)
    damaged[next(iter(damaged))] = '?' + damaged[next(iter(damaged))]
    try:
        inverse(old, damaged, saved)
    except AssertionError:
        faults.append('source_inverse')
    else:
        raise AssertionError('missed inverse corruption')
    for label in ('outcome_value', 'fault_membership'):
        damaged_control = deepcopy(after)
        if label == 'outcome_value':
            damaged_control['native_named_outcomes'] += 1
        else:
            damaged_control['protocol_faults'].pop()
        assert normalize(before) != damaged_control
        faults.append(label)
    return dict(returncode=0, source_inputs=520, historical_archives=21,
                native_named_outcomes=220, inverse_exact=True, completed_predicate_exact=True,
                parsed_outcomes_and_faults_equal=True, copied_faults=faults,
                retained={name: pin((REVISION / name).read_bytes()) for name in
                          ('inputs.json', 'verified.json', 'reader_controls.json')},
                changed_producers=sorted(EDITS), producer=pin(Path(__file__).read_bytes()),
                scope='metadata labels and qualified-bank loader only; no new native execution')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--apply', action='store_true')
    args = parser.parse_args()
    old = json.loads((OUT / 'inputs.json').read_text())
    if args.apply:
        assert not REVISION.exists() and not (OUT / 'inputs_qualified.json').exists()
        for field in ('inputs', 'historical_producers', 'producers'):
            for name, expected in old[field].items():
                assert pin((ROOT / name).read_bytes()) == expected, name
        tool = json.loads((OUT / 'pg_tool_result.json').read_text())
        assert tool['exit_code'] == 0 and tool['consumed'] is True
        assert json.loads((OUT / 'native/native_closed.json').read_text())['returncode'] == 0
        REVISION.mkdir()
        for name in ('inputs.json', 'verified.json', 'reader_controls.json'):
            data = (OUT / name).read_bytes()
            (REVISION / name).write_bytes(data)
            assert (REVISION / name).read_bytes() == data
        for name, edits in EDITS.items():
            data = (ROOT / name).read_text()
            saved = REVISION / 'sources' / name
            saved.parent.mkdir(parents=True, exist_ok=True)
            saved.write_text(data)
            for before, after in edits:
                assert data.count(before) == 1
                data = data.replace(before, after)
            (ROOT / name).write_text(data)
        qualified = deepcopy(old)
        for name in EDITS:
            qualified['producers'][name] = pin((ROOT / name).read_bytes())
        qualified['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
        report = prove(old, qualified)
        report_path = REVISION / 'verified_correction.json'
        report_path.write_text(json.dumps(report, indent=2) + '\n')
        qualified['observer_revision'] = dict(path=report_path.relative_to(ROOT).as_posix(), **pin(report_path.read_bytes()))
        (OUT / 'inputs_qualified.json').write_text(json.dumps(qualified, indent=2) + '\n')
    else:
        qualified = json.loads((OUT / 'inputs_qualified.json').read_text())
        report = prove(old, qualified)
        report_path = REVISION / 'verified_correction.json'
        assert json.loads(report_path.read_text()) == report
        assert qualified['observer_revision'] == dict(path=report_path.relative_to(ROOT).as_posix(), **pin(report_path.read_bytes()))
    print('Control labels neutral; exact observer inverse, completed predicate and all220 parsed outcomes/16 faults preserved; three copied faults refuse')


if __name__ == '__main__':
    main()
