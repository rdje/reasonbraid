"""Check the shared nine-suite adjacent selection without old native banks.

This projects authenticated source/input metadata only. It does not execute
PostgreSQL, reconsume a focused bank or establish a new native outcome.
"""
import argparse
import ast
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import prune_adjacent_expected_sources as plans

ROOT = Path(__file__).resolve().parents[4]
MODULE = 'docs/tasks/artifacts/peer-collab/adjacent_selection_source.py'
NATIVE_SOURCES = (
    ('REASONBRAID-DOC-0303', 'docs/tasks/artifacts/peer-collab/prune_window_confirmation_pg_run.py', None),
    ('REASONBRAID-DOC-0307', 'docs/tasks/artifacts/peer-collab/adjudication_adjacent_run.py', None),
    ('REASONBRAID-DOC-0303', 'docs/tasks/artifacts/peer-collab/prune_window_confirmation_pg_verify.py', 'main'),
    ('REASONBRAID-DOC-0307', 'docs/tasks/artifacts/peer-collab/adjudication_adjacent_verify.py', 'main'),
)
SOURCE_FILES = (*plans.SOURCE_FILES, MODULE, *(row[1] for row in NATIVE_SOURCES))
SUITES = tuple(row[0] for row in plans.PRIOR)
SCOPE = ('Checked first-nine adjacent selection/220 names, complete original collector/qualifier source bridges and input custody only; '
         'no old native-bank read, focused reconsumption, compiler, PostgreSQL or new native outcome.')


def producer_inputs(root):
    return {name: plans.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def bridge_contract(original, current, entry=None):
    """Permit only one declared import and one immediate post-bank guard."""
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable adjacent native source bridge required') from error
    dependency = ast.parse('import adjacent_selection_source as selection').body[0]
    imports = [index for index, node in enumerate(after.body) if ast.dump(node) == ast.dump(dependency)]
    if len(imports) != 1:
        raise ValueError('one declared adjacent selection import required')
    after.body.pop(imports[0])
    def body(tree):
        if entry is None:
            return tree.body
        functions = [node for node in tree.body
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) and node.name == entry]
        if len(functions) != 1 or type(functions[0]) is not ast.FunctionDef:
            raise ValueError('one original adjacent qualifier entry required')
        return functions[0].body
    old, new = body(before), body(after)
    bank = 'BANK' if entry is None else 'bank'
    def assignment(node):
        return (isinstance(node, ast.Assign) and len(node.targets) == 1
            and isinstance(node.targets[0], ast.Name) and node.targets[0].id == bank)
    starts = [index for index, node in enumerate(new) if assignment(node)]
    guard = ast.parse(f'selection.verify_bank(ROOT, {bank})').body[0]
    guards = [index for index, node in enumerate(new) if ast.dump(node) == ast.dump(guard)]
    if len(starts) != 1 or guards != [starts[0] + 1]:
        raise ValueError('one adjacent selection guard immediately after bank load required')
    new.pop(guards[0])
    if ast.dump(before) != ast.dump(after):
        raise ValueError('complete original adjacent module AST must remain exact')
    original_start = next(index for index, node in enumerate(old) if assignment(node))
    return {'guard_scope': entry or 'module', 'guards': 1, 'declared_imports': 1,
        'guarded_statements': sum(not isinstance(node, ast.FunctionDef) for node in old[original_start:]),
        'scope': 'Complete original module AST including declarations, imports, native bodies and entry; only selection import/post-bank guard. No native execution.'}


def source_contracts(root):
    views, contracts = {}, {}
    for unit, name, entry in NATIVE_SOURCES:
        if unit not in views:
            revision = plans.registry.resolve(root, unit)
            views[unit] = (revision, plans.registry.GitSources(root, revision))
        revision, view = views[unit]
        original = view.read(name)
        contracts[name] = {'unit': unit, 'revision': revision,
            'original': dict(path=name, **plans.registry.pin(original)),
            'bridge': bridge_contract(original.decode(), (root / name).read_bytes().decode(), entry)}
    return contracts


def selection(root, expected_source):
    rows = plans.verified(root, expected_source)[:len(SUITES)]
    if (len(SUITES) != 9 or tuple(row['suite'] for row in rows) != SUITES
            or sum(len(row['named_results']) for row in rows) != 220
            or any(set(row['named_results'].values()) != {'ok'} for row in rows)):
        raise ValueError('exact original nine-suite220 selection required')
    return [dict(suite=row['suite'], named_results=dict(row['named_results'])) for row in rows]


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt',
                'source_inputs', 'source_contracts', 'expected_source', 'expected_suites'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 2
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or receipt.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified adjacent selection receipt required')
    if receipt['source_contracts'] != source_contracts(root):
        raise ValueError('adjacent collector/qualifier source bridge changed')
    expected = selection(root, receipt['expected_source'])
    if receipt['expected_suites'] != expected:
        raise ValueError('adjacent selection differs from its checked source plan')
    return expected


def verified(root, receipt):
    expected = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    plans.registry.checked_output(root, dict(path=receipt['receipt'], **plans.registry.pin(encoded)))
    return expected


def producer_files(root, receipt):
    verified(root, receipt)
    files = plans.producer_files(root, receipt['expected_source'])
    files.update(producer_inputs(root))
    files[receipt['receipt']] = plans.registry.pin((root / receipt['receipt']).read_bytes())
    return files


def verify_bank(root, bank):
    if type(bank) is not dict:
        raise ValueError('adjacent selection bank required')
    expected = verified(root, bank.get('selection_source'))
    if bank.get('expected_suites') != expected:
        raise ValueError('native bank suites differ from checked adjacent selection')
    files = producer_files(root, bank['selection_source'])
    if type(bank.get('producers')) is not dict or any(bank['producers'].get(name) != pin for name, pin in files.items()):
        raise ValueError('native bank must bind complete adjacent selection custody')
    return expected


def prepare(root, destination, expected_source=None):
    output = plans.registry.output_path(root, Path(destination))
    if output.suffix != '.json':
        raise ValueError('JSON adjacent selection receipt required')
    if output.exists() or output.is_symlink():
        raise ValueError('fresh adjacent selection receipt required')
    receipt = {'format_version': 2, 'qualified': False, 'native_qualification': False,
        'scope': SCOPE, 'receipt': output.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        receipt['source_inputs'] = inputs
        receipt['source_contracts'] = source_contracts(root)
        if expected_source is None:
            work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjacent-selection-'))
            expected_source = plans.generate(root, (work / 'plan.json').relative_to(root))
        receipt['expected_source'] = expected_source
        receipt['expected_suites'] = selection(root, expected_source)
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('adjacent selection sources changed during preparation')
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
    parser.add_argument('output', metavar='target/FRESH/selection.json')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(prepare(ROOT, args.output), sort_keys=True))
        return 0
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjacent selection refused: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
