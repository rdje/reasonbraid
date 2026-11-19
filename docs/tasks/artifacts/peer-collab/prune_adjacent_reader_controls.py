"""Replay adjacent parser controls with checked source/input custody.

Retained mode uses nine authenticated prior logs and two synthetic source
populations; full mode additionally requires the original focused prerequisite.
Neither mode establishes a new native outcome.
"""
import argparse
import ast
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import prune_adjacent_expected_sources as plans
import prune_adjacent_verify as reader

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/adjacent'
MODULE = 'docs/tasks/artifacts/peer-collab/prune_adjacent_reader_controls.py'
READER = 'docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py'
SOURCE_FILES = (*plans.SOURCE_FILES, MODULE)
SCOPES = {
    'retained': 'Nine authenticated prior logs and two synthetic source populations only; no focused-bank reuse or new native outcome.',
    'full': 'Original focused prerequisite plus nine authenticated prior logs and two synthetic source populations; no new native outcome.',
}
parse = reader.native


def producer_inputs(root):
    return {name: plans.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def falsify(text, row):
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
    return refused


def source_contract(root):
    revision = plans.registry.resolve(root, plans.UNIT)
    original = plans.registry.GitSources(root, revision)
    raw = original.read(MODULE)
    before = ast.parse(raw.decode())
    current = ast.parse((root / MODULE).read_bytes().decode())
    def assignment(node, name):
        return isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == name for t in node.targets)
    start = [index for index, node in enumerate(before.body) if assignment(node, 'name')]
    end = [index for index, node in enumerate(before.body) if assignment(node, 'record')]
    functions = [node for node in current.body if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == 'falsify']
    if len(start) != 1 or len(end) != 1 or len(functions) != 1 or type(functions[0]) is not ast.FunctionDef:
        raise ValueError('one original adjacent falsifier block/function required')
    function = functions[0]
    signature = ast.parse('def falsify(text, row): pass').body[0]
    if (ast.dump(function.args) != ast.dump(signature.args) or function.decorator_list
            or function.returns is not None or getattr(function, 'type_params', [])):
        raise ValueError('exact bounded adjacent falsifier signature required')
    expected = before.body[start[0]:end[0]] + [ast.Return(value=ast.Name(id='refused', ctx=ast.Load()))]
    def block(nodes):
        return ast.dump(ast.Module(body=nodes, type_ignores=[]))
    if block(function.body) != block(expected):
        raise ValueError('complete original eight adjacent falsifiers must remain exact')
    aliases = [node for node in current.body if assignment(node, 'parse')]
    if len(aliases) != 1 or ast.dump(aliases[0]) != ast.dump(ast.parse('parse = reader.native').body[0]):
        raise ValueError('adjacent parse alias must select the unchanged native predicate')
    def selected(text):
        nodes = [node for node in ast.parse(text).body
                 if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) and node.name in {'native', 'focused'}]
        if len(nodes) != 2 or {node.name for node in nodes} != {'native', 'focused'} or any(type(node) is not ast.FunctionDef or node.decorator_list for node in nodes):
            raise ValueError('exact undecorated adjacent reader predicates required')
        return {node.name: ast.get_source_segment(text, node) for node in nodes}
    reader_raw = original.read(READER)
    if selected(reader_raw.decode()) != selected((root / READER).read_bytes().decode()):
        raise ValueError('original adjacent native/focused predicates changed')
    return {'unit': plans.UNIT, 'revision': revision, 'original': dict(path=MODULE, **plans.registry.pin(raw)),
        'reader': dict(path=READER, **plans.registry.pin(reader_raw)), 'falsifier_statements': len(expected) - 1,
        'scope': 'Complete original eight-fault AST block plus return bridge and exact native/focused source; no native execution.'}


def current_population_sources(root, rows):
    for row in rows[9:]:
        entry = row['population_source']
        if plans.registry.pin((root / entry['path']).read_bytes()) != {key: entry[key] for key in ('bytes', 'sha256')}:
            raise ValueError('full controls require the exact current native population sources')


def focused(root, rows):
    current_population_sources(root, rows)
    retained = reader.focused()
    assert retained['summary'] == ['ok', '87', '0', '0', '0', '0']
    assert retained == json.loads(json.dumps(retained)), 'focused return boundary must use JSON-stable types'
    return retained


def exercise(root, rows):
    prior = rows[:9]
    for row in prior:
        path = plans.registry.checked_output(root, row['previous_raw'])
        parse(path.read_text(), row)
    synthetic = []
    for row in rows[9:]:
        names = row['named_results']
        expected = dict(summary=row['summary'], named_results=names)
        text = ''.join(f'test {name} ... ok\n' for name in names)
        text += f'test result: ok. {len(names)} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n'
        parse(text, expected)
        synthetic.append(dict(suite=row['suite'], count=len(names)))
    row = prior[0]
    text = plans.registry.checked_output(root, row['previous_raw']).read_text()
    return synthetic, falsify(text, row)


def contents(root, report, full=False):
    required = {'format_version', 'qualified', 'native_qualification', 'mode', 'scope', 'receipt', 'work',
        'source_inputs', 'source_contract', 'expected_source', 'retained_inputs', 'synthetic_populations',
        'copied_faults', 'focused_reused'}
    if (type(report) is not dict or set(report) != required or type(report.get('format_version')) is not int
            or report['format_version'] != 1 or report.get('qualified') is not True
            or report.get('native_qualification') is not False or type(report.get('mode')) is not str
            or report['mode'] not in SCOPES or report.get('scope') != SCOPES[report['mode']]
            or type(report.get('receipt')) is not str or type(report.get('work')) is not str
            or report.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified adjacent parser control receipt required')
    if full and report['mode'] != 'full':
        raise ValueError('native adjacent preparation requires full focused controls')
    if report['source_contract'] != source_contract(root):
        raise ValueError('adjacent control/predicate source contract changed')
    rows = plans.verified(root, report['expected_source'])
    if report['expected_source']['result']['path'] != report['work'] + '/plan.json':
        raise ValueError('control plan must belong to its declared work')
    if report['retained_inputs'] != report['expected_source']['source']['retained_inputs']:
        raise ValueError('adjacent controls must bind every authenticated prior input')
    synthetic, faults = exercise(root, rows)
    if report['synthetic_populations'] != synthetic or report['copied_faults'] != faults:
        raise ValueError('adjacent protocol controls changed')
    expected_focused = focused(root, rows) if report['mode'] == 'full' else None
    if report['focused_reused'] != expected_focused:
        raise ValueError('adjacent focused prerequisite changed')
    return rows


def verified(root, report, full=False):
    rows = contents(root, report, full)
    encoded = (json.dumps(report, indent=2, sort_keys=True) + '\n').encode()
    plans.registry.checked_output(root, dict(path=report['receipt'], **plans.registry.pin(encoded)))
    return rows


def producer_files(root, report, full=False):
    verified(root, report, full)
    result = plans.producer_files(root, report['expected_source'])
    result.update(producer_inputs(root))
    result[report['receipt']] = plans.registry.pin((root / report['receipt']).read_bytes())
    return result


def prepare(root, destination, mode):
    if type(mode) is not str or mode not in SCOPES:
        raise ValueError('reviewed adjacent control mode required')
    output = plans.registry.output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh adjacent control receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjacent-controls-'))
    report = {'format_version': 1, 'qualified': False, 'native_qualification': False, 'mode': mode,
        'scope': SCOPES[mode], 'receipt': output.relative_to(root).as_posix(), 'work': work.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        report['source_inputs'] = inputs
        report['source_contract'] = source_contract(root)
        report['expected_source'] = plans.generate(root, (work / 'plan.json').relative_to(root))
        rows = plans.verified(root, report['expected_source'])
        report['retained_inputs'] = report['expected_source']['source']['retained_inputs']
        report['focused_reused'] = focused(root, rows) if mode == 'full' else None
        report['synthetic_populations'], report['copied_faults'] = exercise(root, rows)
        report['qualified'] = True
        contents(root, report)
        if producer_inputs(root) != inputs:
            raise ValueError('adjacent control sources changed during preparation')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        report.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(report, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return report


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--retained-controls', metavar='target/FRESH/controls')
    args = parser.parse_args(arguments)
    try:
        if args.retained_controls is not None:
            directory = plans.registry.output_path(ROOT, Path(args.retained_controls))
            if directory.exists() or directory.is_symlink():
                raise ValueError('fresh adjacent retained-control directory required')
            directory.mkdir(mode=0o700)
            report = prepare(ROOT, (directory / 'verified.json').relative_to(ROOT), 'retained')
        else:
            report = prepare(ROOT, (OUT / 'reader_controls_verified.json').relative_to(ROOT), 'full')
        print(json.dumps(report, sort_keys=True))
        return 0
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjacent parser controls refused: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
