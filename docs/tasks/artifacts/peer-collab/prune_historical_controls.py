"""Reconsume four retained R0747 prune states and falsify the new reader.

The detached Rust-debug value parser is copied from the retained original
observer; this tool never executes that observer's historical record writes.
"""
import copy
import hashlib
import json
from pathlib import Path
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757'
reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/peer-collab/prune_readbacks.py'))

class Parser:

    def __init__(self, s):
        token = re.compile('\\s*("(?:[^"\\\\]|\\\\.)*"|[A-Za-z_][A-Za-z_0-9]*|-?\\d+(?:\\.\\d+)?|[{}\\[\\]():,])')
        self.t = []
        pos = 0
        while pos < len(s):
            if not s[pos:].strip():
                break
            m = token.match(s, pos)
            assert m, (pos, s[pos:pos + 60])
            self.t.append(m.group(1))
            pos = m.end()
        self.i = 0

    def take(self):
        v = self.t[self.i]
        self.i += 1
        return v

    def want(self, v):
        assert self.take() == v

    def value(self):
        v = self.take()
        if v in ['Snapshot', 'Object']:
            self.want('{')
            return self.mapping()
        if v == 'Array':
            self.want('[')
            return self.sequence(']')
        if v in ['String', 'Number', 'Bool']:
            self.want('(')
            r = self.value()
            self.want(')')
            return r
        if v == 'Null':
            return None
        if v in ['true', 'false']:
            return v == 'true'
        if v.startswith('"'):
            return json.loads(v)
        if v == '[':
            return self.sequence(']')
        if v == '(':
            return self.sequence(')')
        return json.loads(v)

    def sequence(self, end):
        vals = []
        while self.t[self.i] != end:
            vals.append(self.value())
            if self.t[self.i] != end:
                self.want(',')
        self.want(end)
        return vals

    def mapping(self):
        result = {}
        while self.t[self.i] != '}':
            key = self.take()
            key = json.loads(key) if key.startswith('"') else key
            self.want(':')
            assert key not in result
            result[key] = self.value()
            if self.t[self.i] != '}':
                self.want(',')
        self.want('}')
        return result

    def parse(self):
        v = self.value()
        assert self.i == len(self.t), (self.i, len(self.t))
        return v


def reply(text):
    if text == 'None':
        return None
    assert text.startswith('Some(') and text.endswith(')')
    text = text[5:-1]
    match = re.fullmatch(r'\((\d+), (None|Some\("(?:[^"\\]|\\.)*"\)), (.*)\)', text)
    assert match, text
    receipt = None if match[2] == 'None' else json.loads(match[2][5:-1])
    return [int(match[1]), receipt, Parser(match[3]).parse()]


def wait(text):
    if text == 'None':
        return None
    match = re.fullmatch(r'Some\(Wait \{ pid: (\d+), query: ("(?:[^"\\]|\\.)*"), blockers: (\[[^]]*\]) \}\)', text)
    assert match, text
    return {'pid': int(match[1]), 'query': json.loads(match[2]), 'blockers': json.loads(match[3])}


def main():
    master = json.loads((ROOT / 'target/peer_node_admin_retirement_proof.json').read_text())
    pin = master['v2']['readbacks']
    data = (ROOT / pin['path']).read_bytes()
    assert len(data) == pin['bytes'] and hashlib.sha256(data).hexdigest() == pin['sha256']
    cases = [item for item in json.loads(data) if item['verb'] == 'Prune']
    assert len(cases) == 4
    rows = []
    for case in cases:
        finished = case['writer_finished_raw']
        assert finished in ('None', 'Some(true)', 'Some(false)')
        writer = case['writer_wait_raw']
        assert writer in ('None', 'Some(Ok(None))')
        row = {key: case[key] for key in ('order', 'before', 'during', 'after')}
        row.update(reply=[case['status'], case['receipt'], case['body']],
                   retirement_reply=reply(case['retirement_reply_raw']),
                   observed=wait(case['observed_raw']),
                   writer_finished=None if finished == 'None' else finished == 'Some(true)',
                   writer_wait=None if writer == 'None' else {'ok': None})
        if row['order'] in ('Live', 'FreshRetired'):
            reader['desired'](row)
        else:
            reader['unsafe_original'](row)
        rows.append(row)
    assert {row['order'] for row in rows} == {'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}
    (OUT / 'historical_prune_rows.json').write_text(json.dumps(rows, indent=2) + '\n')
    live = next(row for row in rows if row['order'] == 'Live')
    faults = []
    for label in ('source', 'parent', 'actor', 'receipt', 'operation', 'class_count',
                  'quarantine_payload', 'quarantine_deleted', 'cursor', 'ledger', 'clock', 'epoch'):
        candidate = copy.deepcopy(live)
        after = candidate['after']
        if label == 'source': after['source']['status'] = 'revoked'
        elif label == 'parent': after['parent']['boundary_id'] = 'corrupt'
        elif label == 'actor': after['admissions'][0]['actor'] = 'corrupt'
        elif label == 'receipt': candidate['reply'][1] = 'corrupt'
        elif label == 'operation': after['effects'][0]['operation']['node_id'] = 'corrupt'
        elif label == 'class_count': candidate['reply'][2]['deleted_expired'] = 1
        elif label == 'quarantine_payload': after['target']['inbox'][0]['payload']['corrupt'] = True
        elif label == 'quarantine_deleted': after['target']['inbox'] = []
        elif label == 'cursor': after['target']['cursor'][0]['high_water'] += 1
        elif label == 'ledger': after['target']['reservations'].append({'unexpected': True})
        elif label == 'clock': candidate['reply'][2]['cutoff_at'] = after['admissions'][0]['decided_at']
        else:
            tenant = candidate['before']['source']['tenant_id']
            after['epochs'] = [[key, value + (key == tenant)] for key, value in after['epochs']]
        try:
            reader['desired'](candidate)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed copied state fault ' + label)
    expected = json.loads((ROOT / 'docs/tasks/artifacts/peer-collab/prune_baseline_expected_results.json').read_text())
    text = ''.join('ADMIN_PRUNE_JSON ' + json.dumps(row) + '\n' for row in rows)
    text += ''.join('test ' + name + ' ... ' + outcome + '\n' for name, outcome in expected.items())
    text += 'test result: FAILED. 82 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n'
    fixture = OUT / 'synthetic_native.log'
    fixture.write_text(text)
    reader['native'](fixture, expected)
    protocol_faults = []
    for label in ('missing_row', 'duplicate_row', 'bad_json', 'extra_name', 'summary', 'verdict'):
        lines = text.splitlines(True)
        if label == 'missing_row': damaged = ''.join(lines[1:])
        elif label == 'duplicate_row': damaged = text + lines[0]
        elif label == 'bad_json': damaged = text.replace('ADMIN_PRUNE_JSON {', 'ADMIN_PRUNE_JSON {broken', 1)
        elif label == 'extra_name': damaged = text.replace('test result:', 'test unexpected ... ok\ntest result:')
        elif label == 'summary': damaged = text.replace('82 passed; 2 failed;', '83 passed; 1 failed;')
        else: damaged = text.replace(' ... FAILED', ' ... ok', 1)
        fixture.write_text(damaged)
        try:
            reader['native'](fixture, expected)
        except (AssertionError, json.JSONDecodeError):
            protocol_faults.append(label)
        else:
            raise AssertionError('missed copied protocol fault ' + label)
    fixture.write_text(text)
    result = {'returncode': 0, 'retained_prune_rows': len(rows),
              'desired_positives': ['Live', 'FreshRetired'],
              'qualified_unsafe_states': ['QueuedRetired', 'EarlierAction'],
              'copied_state_faults': faults, 'synthetic_protocol_faults': protocol_faults,
              'historical_source': pin, 'producer_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': 'historical readbacks and copied/synthetic reader controls, not new native tests'}
    (OUT / 'historical_controls.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
