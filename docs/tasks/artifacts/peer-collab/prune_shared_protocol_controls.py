"""Reproduce the original framing bug and falsify the corrected native reader."""
from pathlib import Path
import hashlib
import json
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/repair'
SOURCE = ROOT / 'docs/tasks/artifacts/peer-collab/prune_shared_readbacks.py'
text = (OUT / 'native/command-1.log').read_text()
current = SOURCE.read_text()
old_expression = "re.findall(r'^ADMIN_PRUNE_SHARED_JSON (.*)$', text, re.M)"
new_expression = "re.findall(r'ADMIN_PRUNE_SHARED_JSON (\\{[^\\n]*\\})', text)"
assert current.count(new_expression) == 1
original = current.replace(new_expression, old_expression)
original_pin = dict(bytes=len(original.encode()), sha256=hashlib.sha256(original.encode()).hexdigest())
bank = json.loads((OUT / 'inputs.json').read_text())
assert original_pin == dict(bytes=4639, sha256='5dffc485088ab76ec984c00c071edfee55f0048b038968ace54ec7e9a765673c')
stored_reader = bank['producers'][SOURCE.relative_to(ROOT).as_posix()]
current_pin = dict(bytes=len(current.encode()), sha256=hashlib.sha256(current.encode()).hexdigest())
assert stored_reader in (original_pin, current_pin), 'only the recorded original/current observer is supported'
old = {}
exec(compile(original, '<exact-original-shared-reader>', 'exec'), old)
try:
    old['readbacks'](text)
except AssertionError:
    original_refused = True
else:
    raise AssertionError('original column-zero defect failed to reproduce')
reader = runpy.run_path(str(SOURCE))
rows = reader['readbacks'](text)
for row in rows:
    reader['desired'](row)
marker = 'ADMIN_PRUNE_SHARED_JSON '
lines = text.splitlines(True)
assert sum(marker in line for line in lines) == 3
unprefixed = ''.join(line[line.index(marker):] if marker in line else line for line in lines)
prefixed = ''.join('test diagnostic::holder ... ' + line[line.index(marker):]
                   if marker in line else line for line in lines)
for value in (unprefixed, prefixed):
    assert reader['readbacks'](value) == rows
raw_record = re.search(r'ADMIN_PRUNE_SHARED_JSON (\{[^\n]*\})', text).group()
faults = [
    ('missing', text.replace(marker, 'REMOVED ', 1)),
    ('duplicate', text + '\n' + marker + json.dumps(rows[0]) + '\n'),
    ('malformed', text.replace(raw_record, marker + '{not-json}', 1)),
]
refused = []
for label, faulty in faults:
    try:
        reader['readbacks'](faulty)
    except (AssertionError, json.JSONDecodeError):
        refused.append(label)
    else:
        raise AssertionError('copied framing fault admitted: ' + label)
report = dict(original_reader=original_pin, original_actual_refusal=original_refused,
              current_reader=dict(bytes=SOURCE.stat().st_size, sha256=hashlib.sha256(SOURCE.read_bytes()).hexdigest()),
              actual_rows=3, prefixed_and_unprefixed_equal=True, copied_protocol_faults=refused,
              copied_state_faults=reader['falsify'](rows),
              source_delta='only readbacks framing regex; all state predicates unchanged',
              scope='actual raw replay and copied protocol/state faults; no additional native tests')
(OUT / 'shared_protocol_verified.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
