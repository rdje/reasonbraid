"""Reconsume four retained R0747 prune states and falsify the new reader.

The detached Rust-debug value parser is copied from the retained original
observer; this tool never executes that observer's historical record writes.
"""
import argparse
import ast
import copy
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile

import expected_registry_sources as registries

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


def run_controls(work, expected):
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
    (work / 'historical_prune_rows.json').write_text(json.dumps(rows, indent=2) + '\n')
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
    text = ''.join('ADMIN_PRUNE_JSON ' + json.dumps(row) + '\n' for row in rows)
    text += ''.join('test ' + name + ' ... ' + outcome + '\n' for name, outcome in expected.items())
    text += 'test result: FAILED. 82 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n'
    fixture = work / 'synthetic_native.log'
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
    return result


SELF = 'docs/tasks/artifacts/peer-collab/prune_historical_controls.py'
UNIT = 'REASONBRAID-DOC-0299'
SOURCE_FILES = (*registries.SOURCE_FILES, SELF,
    'docs/tasks/artifacts/peer-collab/prune_readbacks.py',
    'docs/tasks/artifacts/peer-collab/duplicate_replay_readbacks.py')
MASTER = {'path': 'target/peer_node_admin_retirement_proof.json', 'bytes': 281214,
          'sha256': 'de9ef2603fbdcd56209c6b4dd7936029897f0330d3e225b61f969a0ff8cdd67a'}
READBACKS = {'path': 'target/peer_node_admin_retirement_v2_readbacks.json', 'bytes': 410716,
            'sha256': '7650d975d4e0bffd221879bc85375f2c4de52b16259a36101e3a7a9ccbb49730'}
SCOPE = ('Retained original prune states and copied/synthetic reader controls only; '
         'no new native test, compiler, PG or full restored-bank qualification.')


def control_contract(original, current):
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current prune controls required') from error
    def definitions(tree):
        nodes = [node for node in tree.body if isinstance(node, (ast.ClassDef, ast.FunctionDef))]
        result = {node.name: node for node in nodes}
        if len(result) != len(nodes):
            raise ValueError('unique prune control definitions required')
        return result
    old, new = definitions(before), definitions(after)
    if set(old) != {'Parser', 'reply', 'wait', 'main'}:
        raise ValueError('exact original prune helper/control declarations required')
    helpers = ('Parser', 'reply', 'wait')
    for name in helpers:
        if (name not in old or name not in new
                or ast.get_source_segment(original, old[name]) != ast.get_source_segment(current, new[name])):
            raise ValueError('original prune parser helper changed: ' + name)
    expected = copy.deepcopy(old['main'])
    expected.name = 'run_controls'
    expected.args = ast.parse('def run_controls(work, expected): pass').body[0].args
    population = ast.parse("expected = json.loads((ROOT / 'docs/tasks/artifacts/peer-collab/prune_baseline_expected_results.json').read_text())").body[0]
    positions = [index for index, node in enumerate(expected.body) if ast.dump(node) == ast.dump(population)]
    if len(positions) != 1:
        raise ValueError('one original stored-population input required')
    expected.body.pop(positions[0])
    terminal = ast.parse("(OUT / 'historical_controls.json').write_text(json.dumps(result, indent=2) + '\\n')\nprint(json.dumps(result, indent=2))").body
    if [ast.dump(node) for node in expected.body[-2:]] != [ast.dump(node) for node in terminal]:
        raise ValueError('exact original control report terminal required')
    expected.body[-2:] = [ast.Return(value=ast.Name(id='result', ctx=ast.Load()))]
    class OutputDirectory(ast.NodeTransformer):
        def visit_Name(self, node):
            if node.id == 'OUT':
                return ast.copy_location(ast.Name(id='work', ctx=node.ctx), node)
            return node
    expected = OutputDirectory().visit(expected)
    if 'run_controls' not in new or ast.dump(new['run_controls']) != ast.dump(expected):
        raise ValueError('complete original prune control body must remain exact')
    loops = [node for node in old['main'].body if isinstance(node, ast.For)
             and isinstance(node.target, ast.Name) and node.target.id == 'label']
    if any(not isinstance(node.iter, ast.Tuple) or any(not isinstance(item, ast.Constant)
           or type(item.value) is not str for item in node.iter.elts) for node in loops):
        raise ValueError('literal original prune fault declarations required')
    labels = [[item.value for item in node.iter.elts] for node in loops]
    if len(labels) != 2 or [len(items) for items in labels] != [12, 6]:
        raise ValueError('complete original state/protocol fault declarations required')
    return {'parser_helpers': list(helpers), 'original_main_statements': len(old['main'].body),
            'state_faults': labels[0], 'protocol_faults': labels[1],
            'scope': 'Complete original control AST; only map injection, fresh output directory and returned report replace legacy I/O.'}


def source_contract():
    revision = registries.resolve(ROOT, UNIT)
    original = registries.GitSources(ROOT, revision).read(SELF)
    result = control_contract(original.decode(), Path(__file__).read_text())
    result['original'] = {'unit': UNIT, 'revision': revision, 'path': SELF, **registries.pin(original)}
    return result


def source_inputs():
    return {name: registries.pin((ROOT / name).read_bytes()) for name in SOURCE_FILES}


def retained_inputs():
    master_path = registries.checked_output(ROOT, MASTER)
    registries.checked_output(ROOT, READBACKS)
    master = json.loads(master_path.read_text())
    if {key: master['v2']['readbacks'][key] for key in ('path', 'bytes', 'sha256')} != READBACKS:
        raise ValueError('original retained prune input chain required')
    return {entry['path']: {key: entry[key] for key in ('bytes', 'sha256')} for entry in (MASTER, READBACKS)}


def contents(receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt', 'work',
                'source_inputs', 'retained_inputs', 'source_contract', 'expected_source', 'outputs', 'controls'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or type(receipt.get('work')) is not str or receipt.get('source_inputs') != source_inputs()
            or receipt.get('retained_inputs') != retained_inputs()
            or receipt.get('source_contract') != source_contract()
            or type(receipt.get('outputs')) is not dict or set(receipt['outputs']) != {'rows', 'synthetic'}):
        raise ValueError('qualified retained prune control receipt required')
    expected = registries.verified(ROOT, receipt['expected_source'], 'prune-original')
    if receipt['expected_source']['result']['path'] != receipt['work'] + '/expected.json':
        raise ValueError('original expectations must belong to the retained control work')
    paths = {}
    for label, filename in (('rows', 'historical_prune_rows.json'), ('synthetic', 'synthetic_native.log')):
        entry = receipt['outputs'][label]
        paths[label] = registries.checked_output(ROOT, entry)
        if entry['path'] != receipt['work'] + '/' + filename:
            raise ValueError('retained control outputs must belong to their declared work')
    rows = json.loads(paths['rows'].read_text())
    if len(rows) != 4 or {row['order'] for row in rows} != {'Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'}:
        raise ValueError('four complete original prune states required')
    for row in rows:
        (reader['desired'] if row['order'] in ('Live', 'FreshRetired') else reader['unsafe_original'])(row)
    parsed = reader['native'](paths['synthetic'], expected)
    if parsed['readbacks'] != rows:
        raise ValueError('synthetic protocol rows must equal the retained snapshots')
    controls = receipt['controls']
    control_fields = {'returncode', 'retained_prune_rows', 'desired_positives', 'qualified_unsafe_states',
                      'copied_state_faults', 'synthetic_protocol_faults', 'historical_source',
                      'producer_sha256', 'scope'}
    if (type(controls) is not dict or set(controls) != control_fields
            or type(controls.get('returncode')) is not int or controls['returncode'] != 0
            or controls.get('retained_prune_rows') != 4
            or controls.get('desired_positives') != ['Live', 'FreshRetired']
            or controls.get('qualified_unsafe_states') != ['QueuedRetired', 'EarlierAction']
            or controls.get('copied_state_faults') != receipt['source_contract']['state_faults']
            or controls.get('synthetic_protocol_faults') != receipt['source_contract']['protocol_faults']
            or controls.get('historical_source') != json.loads((ROOT / MASTER['path']).read_text())['v2']['readbacks']
            or controls.get('producer_sha256') != receipt['source_inputs'][SELF]['sha256']
            or controls.get('scope') != 'historical readbacks and copied/synthetic reader controls, not new native tests'):
        raise ValueError('complete original prune control outcomes required')
    return controls


def verified(receipt):
    controls = contents(receipt)
    body = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registries.checked_output(ROOT, {'path': receipt['receipt'], **registries.pin(body)})
    return controls


def producer_files(receipt):
    verified(receipt)
    names = [*SOURCE_FILES, *receipt['retained_inputs'], receipt['receipt'],
             receipt['expected_source']['result']['path'], receipt['expected_source']['receipt']]
    names.extend(entry['path'] for entry in receipt['outputs'].values())
    return {name: registries.pin((ROOT / name).read_bytes()) for name in names}


def prepare(destination):
    output = registries.output_path(ROOT, Path(destination))
    if output.suffix != '.json' or output.exists() or output.is_symlink():
        raise ValueError('fresh retained prune control JSON receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-retained-controls-'))
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
               'scope': SCOPE, 'receipt': output.relative_to(ROOT).as_posix(),
               'work': work.relative_to(ROOT).as_posix()}
    try:
        inputs = source_inputs()
        retained = retained_inputs()
        receipt.update(source_inputs=inputs, retained_inputs=retained, source_contract=source_contract())
        source = registries.generate(ROOT, (work / 'expected.json').relative_to(ROOT), 'prune-original')
        receipt['expected_source'] = source
        receipt['controls'] = run_controls(work, registries.verified(ROOT, source, 'prune-original'))
        receipt['outputs'] = {label: {'path': (work / filename).relative_to(ROOT).as_posix(),
            **registries.pin((work / filename).read_bytes())}
            for label, filename in (('rows', 'historical_prune_rows.json'), ('synthetic', 'synthetic_native.log'))}
        receipt['qualified'] = True
        contents(receipt)
        if source_inputs() != inputs or retained_inputs() != retained:
            raise ValueError('retained prune control sources or inputs changed during execution')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--retained-controls', required=True, metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(prepare(args.retained_controls), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'retained prune controls refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
