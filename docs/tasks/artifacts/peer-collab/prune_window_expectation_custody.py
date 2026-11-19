"""Checked expectation custody for the R0758 seal and native-result readers."""
import argparse
import ast
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import prune_window_expected_sources as sources
import prune_window_repair_prepare as writer

ART = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = (*sources.SOURCE_FILES, ART + 'prune_window_expectation_custody.py',
                ART + 'prune_window_repair_verify.py', ART + 'prune_window_readbacks.py',
                ART + 'prune_window_repair_run.py', ART + 'prune_window_repair_retry_verify.py',
                ART + 'prune_window_repair_retry.py')
COLLECTOR = ART + 'prune_window_repair_run.py'
COLLECTOR_UNIT = 'REASONBRAID-REPAIR-0758'
SCOPE = ('PG/library/original-window expectation custody, authored source and authenticated '
         'retained-library input only; no full native bank, seal, compilation or new Rust/PG result.')


def producer_inputs(root):
    return {name: sources.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def collector_contract(original, current):
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current PG collector required') from error
    def imports(tree):
        return sorted(ast.dump(node) for node in tree.body if isinstance(node, (ast.Import, ast.ImportFrom)))
    additions = ast.parse('import prune_window_expectation_custody as expectations\n')
    if imports(after) != sorted([*imports(before), *imports(additions)]):
        raise ValueError('only original imports and declared collector entry dependencies allowed')
    def functions(tree):
        nodes = [node for node in tree.body if isinstance(node, ast.FunctionDef)]
        result = {node.name: node for node in nodes}
        if len(nodes) != len(result):
            raise ValueError('unique collector function definitions required')
        return result
    old, new = functions(before), functions(after)
    if set(old) != {'save', 'pin'} or set(new) != {'save', 'pin', 'run', 'main'}:
        raise ValueError('exact original helpers and bounded collector entry points required')
    for name in old:
        if (old[name].decorator_list or new[name].decorator_list
                or ast.get_source_segment(original, old[name]) != ast.get_source_segment(current, new[name])):
            raise ValueError('original PG collector helper changed: ' + name)
    for name, signature in (('run', 'def run(): pass'), ('main', 'def main(arguments=None): pass')):
        if (ast.dump(new[name].args) != ast.dump(ast.parse(signature).body[0].args)
                or new[name].decorator_list or new[name].returns is not None or getattr(new[name], 'type_params', [])):
            raise ValueError('bounded collector function signature required')
    entry_function = ast.parse('def main(arguments=None):\n    return expectations.entry(ROOT, run, arguments)\n').body[0]
    if ast.dump(new['main']) != ast.dump(entry_function):
        raise ValueError('exact checked-window entry delegation required')
    def assignment(node, name):
        return (isinstance(node, ast.Assign) and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name) and node.targets[0].id == name)
    starts = [index for index, node in enumerate(before.body) if assignment(node, 'BANK')]
    if len(starts) != 1:
        raise ValueError('one original native bank prelude required')
    native = [node for node in before.body[starts[0]:] if not isinstance(node, ast.FunctionDef)]
    terminal = native[-1]
    if (not isinstance(terminal, ast.Raise) or terminal.cause is not None
            or not isinstance(terminal.exc, ast.Call) or not isinstance(terminal.exc.func, ast.Name)
            or terminal.exc.func.id != 'SystemExit' or len(terminal.exc.args) != 1 or terminal.exc.keywords):
        raise ValueError('one original native terminal exit required')
    native[-1] = ast.Return(value=terminal.exc.args[0])
    guard = ast.parse('expectations.verify_bank(ROOT, BANK)').body[0]
    actual = list(new['run'].body)
    positions = [index for index, node in enumerate(actual) if ast.dump(node) == ast.dump(guard)]
    if positions != [1]:
        raise ValueError('one checked expectation guard immediately after bank load required')
    actual.pop(1)
    def block(nodes):
        return ast.dump(ast.Module(body=nodes, type_ignores=[]))
    if block(actual) != block(native):
        raise ValueError('complete original native collector body must remain exact')
    roots = [node for node in before.body if assignment(node, 'ROOT') or assignment(node, 'OUT')]
    entry = ast.parse("if __name__ == '__main__':\n    raise SystemExit(main())\n").body[0]
    top = [node for node in after.body if not isinstance(node, (ast.Import, ast.ImportFrom, ast.FunctionDef))
           and not (isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)
                    and type(node.value.value) is str)]
    if block(top) != block([*roots, entry]):
        raise ValueError('collector import must not read native custody or execute jobs')
    return {'helpers': sorted(old), 'native_statements': len(native), 'expectation_guards': 1,
        'terminal_raise_to_return': 1,
        'entry_delegate': 'expectations.entry(ROOT, run, arguments)',
        'scope': 'Complete original native collector AST, exact undecorated helper source, declared imports and fixed whole-main delegation; one pre-environment input guard and terminal return bridge only. No PG execution.'}


def collector_source(root):
    revision = sources.registry.resolve(root, COLLECTOR_UNIT)
    original = sources.registry.GitSources(root, revision).read(COLLECTOR)
    result = collector_contract(original.decode(), (root / COLLECTOR).read_text())
    result['original'] = {'unit': COLLECTOR_UNIT, 'revision': revision, 'path': COLLECTOR,
                          **sources.registry.pin(original)}
    return result


def writer_values(root, report):
    required = {'qualified', 'native_qualification', 'work', 'scope', 'source_inputs', 'expectations'}
    if (type(report) is not dict or set(report) != required or report.get('qualified') is not True
            or report.get('native_qualification') is not False or report.get('scope') != writer.EXPECTED_SCOPE
            or report.get('source_inputs') != sources.producer_inputs(root)
            or type(report.get('expectations')) is not dict or set(report['expectations']) != {'pg', 'library'}
            or type(report.get('work')) is not str):
        raise ValueError('complete qualified expectation-writer receipt required')
    values = {name: sources.verified(root, report['expectations'][name], name) for name in ('pg', 'library')}
    for name in values:
        if report['expectations'][name]['result']['path'] != report['work'] + '/' + name + '.json':
            raise ValueError('writer output must belong to its declared work directory')
    encoded = (json.dumps(report, indent=2, sort_keys=True) + '\n').encode()
    sources.registry.checked_output(root, {'path': report['work'] + '/receipt.json', **sources.registry.pin(encoded)})
    return values


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'receipt', 'work',
                'scope', 'source_inputs', 'writer', 'original', 'collector_source'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 2
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('work')) is not str
            or type(receipt.get('receipt')) is not str
            or receipt.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified expectation-custody source receipt required')
    if receipt['collector_source'] != collector_source(root):
        raise ValueError('PG collector source contract changed')
    values = writer_values(root, receipt['writer'])
    original = sources.registry.verified(root, receipt['original'], 'window-original')
    if (receipt['writer']['work'] != receipt['work'] + '/expected'
            or receipt['original']['result']['path'] != receipt['work'] + '/original.json'):
        raise ValueError('expectation inputs must belong to the declared custody work')
    return dict(values, original=original)


def verified(root, receipt):
    values = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    sources.registry.checked_output(root, {'path': receipt['receipt'], **sources.registry.pin(encoded)})
    return values


def verify_bank(root, bank):
    values = verified(root, bank.get('expected_source'))
    if bank.get('expected_suites') != values['pg']:
        raise ValueError('sealed PG suites differ from checked source expectations')
    return values


def producer_files(root, receipt):
    verified(root, receipt)
    names = [*SOURCE_FILES, receipt['receipt'], receipt['writer']['work'] + '/receipt.json']
    for entry in (*receipt['writer']['expectations'].values(), receipt['original']):
        names.extend((entry['result']['path'], entry['receipt']))
    names.append(sources.PRIOR_NATIVE['path'])
    return {name: sources.registry.pin((root / name).read_bytes()) for name in dict.fromkeys(names)}


def prepare(root, destination):
    if root.resolve() != writer.ROOT:
        raise ValueError('current repository root required for the actual expectation writer')
    output = sources.registry.output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh expectation-custody receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-expectation-custody-'))
    receipt = {'format_version': 2, 'qualified': False, 'native_qualification': False,
        'receipt': output.relative_to(root).as_posix(), 'work': work.relative_to(root).as_posix(), 'scope': SCOPE}
    try:
        inputs = producer_inputs(root)
        receipt['source_inputs'] = inputs
        receipt['collector_source'] = collector_source(root)
        receipt['writer'] = writer.expected_only((work / 'expected').relative_to(root))
        receipt['original'] = sources.registry.generate(root, (work / 'original.json').relative_to(root), 'window-original')
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('expectation-custody producers changed during preparation')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt


def entry(root, controller, arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--expectations-only', metavar='target/FRESH/custody.json')
    args = parser.parse_args(arguments)
    try:
        if args.expectations_only is not None:
            print(json.dumps(prepare(root, args.expectations_only), sort_keys=True))
            return 0
        return controller()
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'checked-window collector refused: {error}', file=sys.stderr)
        return 1
