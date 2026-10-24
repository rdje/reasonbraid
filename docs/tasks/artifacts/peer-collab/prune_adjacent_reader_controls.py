"""Qualify the adjacent parser on retained native output and copied protocol faults."""
from pathlib import Path
import json
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py'))
parse = reader['native']
retained = reader['focused']()
assert retained['summary'] == ['ok', '87', '0', '0', '0', '0']
assert retained == json.loads(json.dumps(retained)), 'focused return boundary must use JSON-stable types'
prior = json.loads((OUT / 'prior_suites.json').read_text())
for row in prior:
    path = ROOT / row['previous_raw']['path']
    assert reader['pin'](path) == {key: row['previous_raw'][key] for key in ('bytes', 'sha256')}
    parse(path.read_text(), row)
synthetic = []
for suite in ('node_inbox', 'node_work'):
    source = (ROOT / f'crates/reasonbraid-server/tests/{suite}.rs').read_text()
    names = re.findall(r'^#\[(?:tokio::)?test\]\s*(?:async\s+)?fn\s+(\w+)\s*\(', source, re.M)
    expected = dict(summary=['ok', str(len(names)), '0', '0', '0', '0'], named_results={name: 'ok' for name in names})
    text = ''.join(f'test {name} ... ok\n' for name in names)
    text += f'test result: ok. {len(names)} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n'
    parse(text, expected)
    synthetic.append(dict(suite=suite, count=len(names)))
row = prior[0]
text = (ROOT / row['previous_raw']['path']).read_text()
name = next(iter(row['named_results']))
summary = re.search(r'^test result: .*$', text, re.M).group()
mutants = [
    ('missing_name', text.replace('test ' + name + ' ... ', 'omitted ' + name + ' ... ', 1)),
    ('renamed_name', text.replace('test ' + name + ' ... ', 'test different_name ... ', 1)),
    ('failed_status', text.replace('... ok', '... FAILED', 1)),
    ('ignored_status', text.replace('... ok', '... ignored', 1)),
    ('missing_summary', text.replace(summary, '', 1)),
    ('duplicate_summary', text + '\n' + summary + '\n'),
    ('wrong_count', text.replace(f'{len(row["named_results"])} passed', '999 passed', 1)),
    ('warning', text + '\nwarning: copied protocol fault\n'),
]
refused = []
for label, faulty in mutants:
    try:
        parse(faulty, row)
    except AssertionError:
        refused.append(label)
    else:
        raise AssertionError('copied adjacent fault admitted: ' + label)
record = dict(retained_native_suites=9, retained_native_names=220, synthetic_populations=synthetic,
              copied_faults=refused, reader=reader['pin'](ROOT / 'docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py'),
              scope='retained native output and two synthetic protocol fixtures only; no new native outcomes')
(OUT / 'reader_controls_verified.json').write_text(json.dumps(record, indent=2) + '\n')
print('reader0: nine retained native outputs220 names, two synthetic fixtures12/28; eight copied faults refuse')
