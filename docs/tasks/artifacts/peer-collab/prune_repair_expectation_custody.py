"""Source-only custody for original and repaired prune expectation populations."""
import ast
import json
from pathlib import Path
import subprocess
import tempfile

import expected_registry_sources as registries

ART = 'docs/tasks/artifacts/peer-collab/'
COLLECTOR = ART + 'prune_repair_run_and_collect.py'
COLLECTOR_UNIT = 'REASONBRAID-REPAIR-0757'
SOURCE_FILES = (*registries.SOURCE_FILES, *(ART + name for name in (
    'prune_repair_expectation_custody.py', 'prune_repair_prepare.py',
    'prune_repair_run_and_collect.py', 'prune_qualify_repair.py',
    'prune_readbacks.py', 'prune_shared_readbacks.py', 'plain_replay_readbacks.py',
    'duplicate_replay_readbacks.py', 'prune_source_identity.py',
)))
SCOPE = ('Original/repaired prune source membership, authored outcomes and collector source '
         'custody only; no full native bank, historical build replay, compilation or new PG result.')


def producer_inputs(root):
    return {name: registries.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def collector_contract(original, current):
    """Permit only the declared import and immediate pre-environment bank guard."""
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current prune collector required') from error
    body = list(after.body)
    addition = ast.parse('import prune_repair_expectation_custody as expectations').body[0]
    imports = [index for index, node in enumerate(body) if ast.dump(node) == ast.dump(addition)]
    if len(imports) != 1:
        raise ValueError('one declared prune collector import required')
    body.pop(imports[0])
    banks = [index for index, node in enumerate(body) if isinstance(node, ast.Assign)
             and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name)
             and node.targets[0].id == 'BANK']
    guard = ast.parse('expectations.verify_bank(ROOT, BANK)').body[0]
    if (len(banks) != 1 or banks[0] + 1 >= len(body)
            or ast.dump(body[banks[0] + 1]) != ast.dump(guard)):
        raise ValueError('prune expectation guard required immediately after bank load')
    body.pop(banks[0] + 1)
    if ast.dump(ast.Module(body=body, type_ignores=[])) != ast.dump(before):
        raise ValueError('complete original prune collector AST must remain exact')
    return {'original_statements': len(before.body), 'declared_imports': 1,
            'immediate_bank_guards': 1, 'complete_original_module_ast': True}


def collector_source(root):
    revision = registries.resolve(root, COLLECTOR_UNIT)
    original = registries.GitSources(root, revision).read(COLLECTOR)
    result = collector_contract(original.decode(), (root / COLLECTOR).read_text())
    result['original'] = {'unit': COLLECTOR_UNIT, 'revision': revision, 'path': COLLECTOR,
                          **registries.pin(original)}
    return result


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'receipt', 'work',
                'scope', 'producer_inputs', 'collector_source', 'registries'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or type(receipt.get('work')) is not str
            or receipt.get('producer_inputs') != producer_inputs(root)
            or type(receipt.get('registries')) is not dict
            or set(receipt['registries']) != {'original', 'repaired'}):
        raise ValueError('qualified prune expectation-custody receipt required')
    if receipt['collector_source'] != collector_source(root):
        raise ValueError('prune collector source contract changed')
    values = {}
    for label, profile in (('original', 'prune-original'), ('repaired', 'prune-repaired')):
        source = receipt['registries'][label]
        values[label] = registries.verified(root, source, profile)
        if source['result']['path'] != receipt['work'] + '/' + label + '.json':
            raise ValueError('prune registry must belong to its declared custody work')
    return values


def verified(root, receipt):
    values = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registries.checked_output(root, {'path': receipt['receipt'], **registries.pin(encoded)})
    return values


def producer_files(root, receipt):
    verified(root, receipt)
    names = [*SOURCE_FILES, receipt['receipt']]
    for source in receipt['registries'].values():
        names.extend((source['result']['path'], source['receipt']))
    return {name: registries.pin((root / name).read_bytes()) for name in names}


def verify_bank(root, bank):
    if type(bank) is not dict:
        raise ValueError('prune repair input bank required')
    source = bank.get('expected_source')
    values = verified(root, source)
    expected = [{'suite': 'administrative_effects', 'named_results': values['repaired']}]
    if bank.get('expected_suites') != expected:
        raise ValueError('prune repair bank differs from checked source population')
    producers = bank.get('producers')
    required = producer_files(root, source)
    if type(producers) is not dict or any(producers.get(name) != pin for name, pin in required.items()):
        raise ValueError('complete prune repair expectation producer custody required')
    return values


def prepare(root, destination):
    output = registries.output_path(root, Path(destination))
    if output.suffix != '.json' or output.exists() or output.is_symlink():
        raise ValueError('fresh prune expectation-custody JSON receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-expectations-'))
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'receipt': output.relative_to(root).as_posix(), 'work': work.relative_to(root).as_posix(),
        'scope': SCOPE}
    try:
        inputs = producer_inputs(root)
        receipt['producer_inputs'] = inputs
        receipt['collector_source'] = collector_source(root)
        receipt['registries'] = {label: registries.generate(root,
            (work / (label + '.json')).relative_to(root), profile)
            for label, profile in (('original', 'prune-original'), ('repaired', 'prune-repaired'))}
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('prune expectation producers changed during generation')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt
