"""Check the exact adjacent collector bridge and its source-plan custody.

Scoped preparation checks source and retained inputs only. It never invokes a
collector, compiler, native listing, observer or PostgreSQL run.
"""
import argparse
import ast
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import prune_adjacent_expected_sources as plans
import prune_adjacent_reader_controls as controls

ART = 'docs/tasks/artifacts/peer-collab/'
COLLECTOR = ART + 'prune_adjacent_run_and_collect.py'
SOURCE_FILES = (*controls.SOURCE_FILES, ART + 'adjacent_collector_custody.py', COLLECTOR)
SCOPE = ('Adjacent collector source bridge and authenticated source/retained-input plan only; '
         'no native bank, collector invocation, compilation, listing or new PostgreSQL result.')


def producer_inputs(root):
    return {name: plans.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def collector_contract(original, current):
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current adjacent collector required') from error
    def imports(tree):
        return sorted(ast.dump(node) for node in tree.body if isinstance(node, (ast.Import, ast.ImportFrom)))
    additions = ast.parse('import adjacent_collector_custody as expectations\n')
    if imports(after) != sorted([*imports(before), *imports(additions)]):
        raise ValueError('only original imports and declared adjacent entry dependencies allowed')
    def functions(tree):
        nodes = [node for node in tree.body if isinstance(node, ast.FunctionDef)]
        selected = {node.name: node for node in nodes}
        if len(nodes) != len(selected):
            raise ValueError('unique adjacent collector functions required')
        return selected
    old, new = functions(before), functions(after)
    if set(old) != {'save', 'pin'} or set(new) != {'save', 'pin', 'run', 'main'}:
        raise ValueError('exact adjacent helpers and bounded entry functions required')
    for name in old:
        if (old[name].decorator_list or new[name].decorator_list
                or ast.get_source_segment(original, old[name]) != ast.get_source_segment(current, new[name])):
            raise ValueError('original adjacent helper declaration/source changed')
    for name, signature in (('run', 'def run(): pass'), ('main', 'def main(arguments=None): pass')):
        node = new[name]
        if (ast.dump(node.args) != ast.dump(ast.parse(signature).body[0].args)
                or node.decorator_list or node.returns is not None or getattr(node, 'type_params', [])):
            raise ValueError('bounded adjacent collector signature required')
    entry_function = ast.parse('def main(arguments=None):\n    return expectations.entry(ROOT, run, arguments)\n').body[0]
    if ast.dump(new['main']) != ast.dump(entry_function):
        raise ValueError('exact adjacent entry delegation required')
    def assignment(node, name):
        return (isinstance(node, ast.Assign) and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name) and node.targets[0].id == name)
    starts = [index for index, node in enumerate(before.body) if assignment(node, 'BANK')]
    if len(starts) != 1:
        raise ValueError('one original adjacent bank prelude required')
    native = [node for node in before.body[starts[0]:] if not isinstance(node, ast.FunctionDef)]
    terminal = native[-1]
    if (not isinstance(terminal, ast.Raise) or terminal.cause is not None
            or not isinstance(terminal.exc, ast.Call) or not isinstance(terminal.exc.func, ast.Name)
            or terminal.exc.func.id != 'SystemExit' or len(terminal.exc.args) != 1 or terminal.exc.keywords):
        raise ValueError('original adjacent terminal exit required')
    native[-1] = ast.Return(value=terminal.exc.args[0])
    guard = ast.parse('expectations.verify_native_bank(ROOT, BANK)').body[0]
    actual = list(new['run'].body)
    positions = [index for index, node in enumerate(actual) if ast.dump(node) == ast.dump(guard)]
    if positions != [1]:
        raise ValueError('one adjacent custody guard immediately after bank load required')
    actual.pop(1)
    def block(nodes):
        return ast.dump(ast.Module(body=nodes, type_ignores=[]))
    if block(actual) != block(native):
        raise ValueError('complete original adjacent native collector body required')
    roots = [node for node in before.body if assignment(node, 'ROOT') or assignment(node, 'OUT')]
    entry = ast.parse("if __name__ == '__main__':\n    raise SystemExit(main())\n").body[0]
    top = [node for node in after.body if not isinstance(node, (ast.Import, ast.ImportFrom, ast.FunctionDef))
        and not (isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant) and type(node.value.value) is str)]
    if block(top) != block([*roots, entry]):
        raise ValueError('adjacent collector import must not read custody or execute jobs')
    return {'helpers': sorted(old), 'native_statements': len(native), 'expectation_guards': 1,
        'terminal_raise_to_return': 1, 'entry_delegate': 'expectations.entry(ROOT, run, arguments)',
        'scope': 'Exact original native AST, undecorated helpers, declared imports and fixed entry delegation; only a pre-setup custody guard and terminal return bridge. No native execution.'}


def collector_source(root):
    revision = plans.registry.resolve(root, plans.UNIT)
    original = plans.registry.GitSources(root, revision).read(COLLECTOR)
    result = collector_contract(original.decode(), (root / COLLECTOR).read_bytes().decode())
    result['original'] = dict(unit=plans.UNIT, revision=revision, path=COLLECTOR, **plans.registry.pin(original))
    return result


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt',
                'source_inputs', 'collector_source', 'expected_source'}
    if (type(receipt) is not dict or set(receipt) != required or type(receipt.get('format_version')) is not int
            or receipt['format_version'] != 1 or receipt.get('qualified') is not True
            or receipt.get('native_qualification') is not False or receipt.get('scope') != SCOPE
            or receipt.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified adjacent collector source/plan receipt required')
    if receipt['collector_source'] != collector_source(root):
        raise ValueError('adjacent collector source bridge metadata changed')
    return plans.verified(root, receipt['expected_source'])


def verified(root, receipt):
    values = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    plans.registry.checked_output(root, dict(path=receipt['receipt'], **plans.registry.pin(encoded)))
    return values


def producer_files(root, receipt):
    verified(root, receipt)
    result = plans.producer_files(root, receipt['expected_source'])
    result.update(producer_inputs(root))
    result[receipt['receipt']] = plans.registry.pin((root / receipt['receipt']).read_bytes())
    return result


def verify_bank(root, bank):
    plans.reader.verify_manifest(root, bank)
    values = verified(root, bank.get('collector_source'))
    if bank.get('expected_source') != bank['collector_source']['expected_source']:
        raise ValueError('adjacent bank plan must match its collector source receipt')
    required = producer_files(root, bank['collector_source'])
    if any(bank.get('producers', {}).get(name) != pin for name, pin in required.items()):
        raise ValueError('adjacent native bank must bind complete collector source custody')
    return values


def verify_native_bank(root, bank):
    values = verify_bank(root, bank)
    report = bank.get('controls_source')
    controls.verified(root, report, full=True)
    if report['expected_source'] != bank['expected_source']:
        raise ValueError('native adjacent plan must match full focused controls')
    required = controls.producer_files(root, report, full=True)
    if any(bank.get('producers', {}).get(name) != pin for name, pin in required.items()):
        raise ValueError('native adjacent bank must bind full control custody')
    return values


def prepare(root, destination, expected_source=None):
    output = plans.registry.output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh adjacent collector source receipt required')
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
               'scope': SCOPE, 'receipt': output.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        receipt['source_inputs'] = inputs
        receipt['collector_source'] = collector_source(root)
        if expected_source is None:
            work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjacent-collector-'))
            expected_source = plans.generate(root, (work / 'plan.json').relative_to(root))
        receipt['expected_source'] = expected_source
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('adjacent collector producers changed during preparation')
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
    parser.add_argument('--expectations-only', metavar='target/FRESH/collector.json')
    args = parser.parse_args(arguments)
    try:
        if args.expectations_only is not None:
            print(json.dumps(prepare(root, args.expectations_only), sort_keys=True))
            return 0
        return controller()
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjacent collector refused: {error}', file=sys.stderr)
        return 1
