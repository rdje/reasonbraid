"""Checked original-window source expectations for native-bank consumers.

Source preparation starts no native job and needs no historical raw output.
The original native completion, archive, restoration and closure checks remain
separate prerequisites; this receipt cannot establish them.
"""
import ast
import copy
import json
from pathlib import Path
import subprocess
import tempfile

import expected_registry_sources as registries
import prune_window_retained_custody as retained

ART = 'docs/tasks/artifacts/peer-collab/'
SELF = ART + 'prune_window_original_expectations.py'
COLLECTOR = ART + 'prune_window_run.py'
CHECKPOINT = ART + 'prune_window_checkpoint.py'
QUALIFIER = ART + 'prune_window_qualify_observer.py'
FINAL = ART + 'prune_window_final.py'
SOURCE_FILES = (*retained.SOURCE_FILES, SELF, COLLECTOR, CHECKPOINT, QUALIFIER, FINAL)
SCOPE = ('Original-window source membership, authored outcomes and complete collector/checkpoint/reader/observer/final '
         'source bridges only; no raw/native input, compiler, PG, closure or historical final join.')
CHECKPOINT_ENTRY = '''def main(arguments=None):
    commands = {'freeze': freeze, 'seal': seal, 'restore': restore}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='?', choices=commands)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--source-only', metavar='target/FRESH/source.json')
    modes.add_argument('--expectations-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.source_only is not None or args.expectations_only is not None:
        if args.command is not None:
            parser.error('choose a checkpoint command or one bounded source mode')
        try:
            result = (source_only(args.source_only) if args.source_only is not None
                      else expectations.prepare(ROOT, args.expectations_only))
            print(json.dumps(result, sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'checkpoint source preparation refused: {error}', file=sys.stderr)
            return 1
        return 0
    if args.command is None:
        parser.error('a checkpoint command or bounded source mode is required')
    return commands[args.command]() or 0
'''


def collector_contract(original, current):
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current window collector required') from error
    body = copy.deepcopy(after.body)
    addition = ast.parse('import prune_window_original_expectations as expectations').body[0]
    positions = [i for i, node in enumerate(body) if ast.dump(node) == ast.dump(addition)]
    if len(positions) != 1:
        raise ValueError('one original-window expectation import required')
    body.pop(positions[0])
    banks = [i for i, node in enumerate(body) if isinstance(node, ast.Assign)
             and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name)
             and node.targets[0].id == 'BANK']
    guard = ast.parse('expectations.verify_bank(ROOT, BANK)').body[0]
    if (len(banks) != 1 or banks[0] + 1 >= len(body)
            or ast.dump(body[banks[0] + 1]) != ast.dump(guard)):
        raise ValueError('window expectation guard required immediately after bank load')
    body.pop(banks[0] + 1)
    if ast.dump(ast.Module(body=body, type_ignores=[])) != ast.dump(before):
        raise ValueError('complete original-window collector AST must remain exact')
    return {'original_statements': len(before.body), 'declared_imports': 1,
            'immediate_bank_guards': 1, 'complete_original_module_ast': True}


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise ValueError('one declared checkpoint source seam required: ' + old[:70])
    return source.replace(old, new, 1)


def checkpoint_contract(original, current):
    """Preserve POL0054's whole source/archive workflow with explicit custody seams."""
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current window checkpoint required') from error
    expected = replace_once(original, 'import prune_window_archive_source as archive_source\n',
        'import prune_window_archive_source as archive_source\nimport prune_window_original_expectations as expectations\n')
    expected = replace_once(expected, 'def seal():\n',
        "def seal():\n    assert not (OUT / 'inputs.json').exists(), 'preserve existing native bank'\n")
    seam = "    assert not proof.exists(), 'preserve existing public replay custody'\n"
    expected = replace_once(expected, seam, seam
        + "    expected_source = expectations.prepare(ROOT, (OUT / 'expected_source.json').relative_to(ROOT))\n")
    expected = replace_once(expected,
        "    producers[ART + '/prune_window_expected.json'] = pin((ROOT / ART / 'prune_window_expected.json').read_bytes())",
        '    producers.update(expectations.producer_files(ROOT, expected_source))')
    expected = replace_once(expected, "                expected_suites=[dict(suite='node_inbox')])",
        "                expected_source=expected_source,\n"
        "                expected_suites=[dict(suite='node_inbox', named_results=expectations.verified(ROOT, expected_source))])")
    seam = "def restore():\n    bank = json.loads((OUT / ('inputs_qualified.json' if (OUT / 'inputs_qualified.json').exists() else 'inputs.json')).read_text())\n"
    expected = replace_once(expected, seam, seam + '    expectations.verify_bank(ROOT, bank)\n')
    main = [node for node in before.body if isinstance(node, ast.FunctionDef) and node.name == 'main']
    if len(main) != 1:
        raise ValueError('one complete checkpoint entry required')
    expected = replace_once(expected, ast.get_source_segment(original, main[0]), CHECKPOINT_ENTRY.rstrip())
    if ast.dump(ast.parse(expected)) != ast.dump(after):
        raise ValueError('complete original checkpoint and declared custody bridge must remain exact')
    return {'original_statements': len(before.body), 'complete_original_module_ast': True,
            'existing_native_bank_guard': True, 'restore_guard_before_source_or_inverse': True}


def historical_consumer_contract(original, current, kind):
    """Allow only early checked population injection into the frozen workflows."""
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable original/current historical window consumer required') from error
    if kind not in ('observer', 'final'):
        raise ValueError('reviewed historical window consumer required')
    expected = copy.deepcopy(before)
    mains = [node for node in expected.body if isinstance(node, ast.FunctionDef) and node.name == 'legacy_main']
    if len(mains) != 1:
        raise ValueError('one complete historical window entry required')
    main, = mains
    main.body.insert(0, ast.parse('import prune_window_original_expectations as expectations').body[0])
    bank_file = 'inputs.json' if kind == 'observer' else 'inputs_published.json'
    bank = ast.parse(f"bank = json.loads((OUT / '{bank_file}').read_text())").body[0]
    positions = [i for i, node in enumerate(main.body) if ast.dump(node) == ast.dump(bank)]
    if len(positions) != 1:
        raise ValueError('one original historical bank read required')
    binding = 'expected_results' if kind == 'observer' else 'expected'
    main.body.insert(positions[0] + 1, ast.parse(f'{binding} = expectations.verify_bank(ROOT, bank)').body[0])
    population = ast.parse("expected = json.loads((ROOT / ART / 'prune_window_expected.json').read_text())").body[0]
    positions = [i for i, node in enumerate(main.body) if ast.dump(node) == ast.dump(population)]
    if len(positions) != 1:
        raise ValueError('one original historical population read required')
    position, = positions
    if kind == 'observer':
        # Original producer loops bind `expected` to each pin. Keep their body
        # intact and inject the previously checked result map after those loops.
        main.body[position] = ast.parse('expected = expected_results').body[0]
    else:
        main.body.pop(position)
    if ast.dump(expected) != ast.dump(after):
        raise ValueError('complete historical window workflow and early expectation bridge must remain exact')
    return {'original_statements': len(before.body), 'complete_original_module_ast': True,
            'guard_immediately_after_bank_read': True, 'frozen_source_native_and_closure_guards_preserved': True}


def observer_contract(original, current):
    return historical_consumer_contract(original, current, 'observer')


def final_contract(original, current):
    return historical_consumer_contract(original, current, 'final')


def source_contract(root):
    contracts = {}
    for label, unit, path, check in (
            ('collector', 'REASONBRAID-DOC-0302', COLLECTOR, collector_contract),
            ('checkpoint', 'REASONBRAID-POLICY-0054', CHECKPOINT, checkpoint_contract),
            ('observer', 'REASONBRAID-POLICY-0058', QUALIFIER, observer_contract),
            ('final', 'REASONBRAID-POLICY-0059', FINAL, final_contract)):
        revision = registries.resolve(root, unit)
        original = registries.GitSources(root, revision).read(path)
        contracts[label] = check(original.decode(), (root / path).read_text())
        contracts[label]['original'] = {'unit': unit, 'revision': revision, 'path': path, **registries.pin(original)}
    frozen = retained.observers.load(root)
    contracts['reader'] = retained.control_contract(frozen['v2'][retained.observers.READER].decode(),
                                                    (root / retained.observers.READER).read_text())
    contracts['reader']['frozen'] = {'unit': frozen['unit'], 'revision': frozen['revision'],
                                   'v2': registries.pin(frozen['v2'][retained.observers.READER])}
    return contracts


def producer_inputs(root):
    return {name: registries.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt', 'work',
                'producer_inputs', 'source_contract', 'expected_source'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or type(receipt.get('work')) is not str or receipt.get('producer_inputs') != producer_inputs(root)):
        raise ValueError('qualified original-window source expectation receipt required')
    if json.dumps(receipt['source_contract'], sort_keys=True) != json.dumps(source_contract(root), sort_keys=True):
        raise ValueError('complete original-window source bridges required')
    expected = registries.verified(root, receipt['expected_source'], 'window-original')
    if receipt['expected_source']['result']['path'] != receipt['work'] + '/expected.json':
        raise ValueError('original window expectations must belong to their declared work')
    return expected


def verified(root, receipt):
    expected = contents(root, receipt)
    body = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registries.checked_output(root, {'path': receipt['receipt'], **registries.pin(body)})
    return expected


def producer_files(root, receipt):
    verified(root, receipt)
    names = [*SOURCE_FILES, receipt['receipt'], receipt['expected_source']['result']['path'],
             receipt['expected_source']['receipt']]
    return {name: registries.pin((root / name).read_bytes()) for name in names}


def verify_bank(root, bank):
    if type(bank) is not dict:
        raise ValueError('original-window input bank required')
    expected = verified(root, bank.get('expected_source'))
    if bank.get('expected_suites') != [{'suite': 'node_inbox', 'named_results': expected}]:
        raise ValueError('original-window bank differs from checked source population')
    for field in ('inputs', 'historical_producers', 'producers'):
        if type(bank.get(field)) is not dict or not bank[field]:
            raise ValueError('nonempty original-window input/history/producer custody required')
    required = producer_files(root, bank['expected_source'])
    if any(bank['producers'].get(name) != value for name, value in required.items()):
        raise ValueError('complete original-window expectation producer custody required')
    return expected


def prepare(root, destination):
    output = registries.output_path(root, Path(destination))
    if output.suffix != '.json' or output.exists() or output.is_symlink():
        raise ValueError('fresh original-window source expectation JSON receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='window-original-expectations-'))
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
               'scope': SCOPE, 'receipt': output.relative_to(root).as_posix(),
               'work': work.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        receipt.update(producer_inputs=inputs, source_contract=source_contract(root))
        receipt['expected_source'] = registries.generate(root, (work / 'expected.json').relative_to(root), 'window-original')
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('original-window expectation producers changed during execution')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt
