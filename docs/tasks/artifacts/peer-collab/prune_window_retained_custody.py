"""Authenticate original-window retained reader controls without renewing native proof."""
import ast
import copy
import json
from pathlib import Path
import subprocess
import tempfile

import expected_registry_sources as registries
import prune_window_observer_sources as observers
import prune_window_readbacks as reader

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
SELF = ART + 'prune_window_retained_custody.py'
SOURCE_FILES = (*registries.SOURCE_FILES, SELF, observers.READER, ART + 'prune_window_observer_sources.py')
RETAINED = {
    'command-1.log': {'bytes': 137509, 'sha256': '9bf0de505ba71a05b5d655ca8453d2023dc5621801aa2a7b2b5e5a803010e480'},
    'pg.log': {'bytes': 137844, 'sha256': '7c39b4237707e899881887f07487400b2b7bc96d3113a4362c15649845ce6598'},
    'result.json': {'bytes': 473, 'sha256': '5a19b4af48f178e3afc4649e3cebfec70ec1bfd6cdc830dfe7c52b0d57460a75'},
    'driver_tool_result.json': {'bytes': 90, 'sha256': 'ebd27dd05324da653acc84fa9b6941855878c07017c14dc4101df8b227a87cbe'},
}
SCOPE = ('Retained original-window readbacks and copied reader controls only; '
         'no new native test, compiler, PG, observer mutation, closure or full historical join.')

# The whole entry is checked, including the default historical dispatch. Native
# execution remains in legacy_main; retained mode cannot call it.
ENTRY = '''def main(arguments=None):
    import argparse
    import subprocess
    import sys
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--retained-controls', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    if args.retained_controls:
        import prune_window_retained_custody as custody
        try:
            print(json.dumps(custody.prepare(args.retained_controls), sort_keys=True))
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'retained window controls refused: {error}', file=sys.stderr)
            return 1
        return 0
    legacy_main()
    return 0
'''


def control_contract(original, current):
    """Allow only extraction of the complete controls and an explicit CLI bridge."""
    try:
        before, after = ast.parse(original), ast.parse(current)
    except SyntaxError as error:
        raise ValueError('parseable frozen/current window reader required') from error
    definitions = [node for node in before.body if isinstance(node, ast.FunctionDef)]
    if [node.name for node in definitions] != [
            'pin', 'instant', 'new_rows', 'admission', 'state', 'native', 'completed', 'main']:
        raise ValueError('exact frozen window reader declarations required')
    old = definitions[-1]
    boundary = ast.parse('parsed = completed(result, tool, raw, outer, expected)').body[0]
    positions = [i for i, node in enumerate(old.body) if ast.dump(node) == ast.dump(boundary)]
    if len(positions) != 1:
        raise ValueError('one complete frozen window control body required')
    start, = positions
    controls = ast.parse('def run_controls(result, tool, raw, outer, expected): pass').body[0]
    controls.body = copy.deepcopy(old.body[start:-2]) + [ast.Return(ast.Name('report', ast.Load()))]
    legacy = copy.deepcopy(old)
    legacy.name = 'legacy_main'
    legacy.body = (copy.deepcopy(old.body[:start])
                   + ast.parse('report = run_controls(result, tool, raw, outer, expected)').body
                   + copy.deepcopy(old.body[-2:]))
    legacy.body.insert(0, ast.parse('import prune_window_original_expectations as expectations').body[0])
    legacy.body[2] = ast.parse('expected = expectations.verify_bank(ROOT, bank)').body[0]
    expected = copy.deepcopy(before)
    position = expected.body.index(next(node for node in expected.body
        if isinstance(node, ast.FunctionDef) and node.name == 'main'))
    expected.body[position:position + 1] = [controls, legacy, ast.parse(ENTRY).body[0]]
    expected.body[-1] = ast.parse("if __name__ == '__main__':\n    raise SystemExit(main())").body[0]
    if ast.dump(expected) != ast.dump(after):
        raise ValueError('complete frozen reader, extracted controls and entry bridge must remain exact')
    for node in definitions[:-1]:
        actual = next(n for n in after.body if isinstance(n, ast.FunctionDef) and n.name == node.name)
        if ast.get_source_segment(original, node) != ast.get_source_segment(current, actual):
            raise ValueError('byte-exact original window predicate required: ' + node.name)
    loops = [node for node in controls.body if isinstance(node, ast.For)]
    state_labels = ast.literal_eval(loops[0].iter)
    completion_labels = ast.literal_eval(loops[1].iter)
    diagnostic_labels = [pair[0] for pair in ast.literal_eval(loops[2].iter)]
    if [len(state_labels), len(completion_labels), len(diagnostic_labels)] != [7, 5, 3]:
        raise ValueError('all fifteen original window faults required')
    return {'predicates': [node.name for node in definitions[:-1]],
            'original_main_statements': len(old.body), 'control_statements': len(controls.body),
            'copied_faults': [*state_labels, *completion_labels, *diagnostic_labels]}


def source_contract():
    frozen = observers.load(ROOT)
    result = control_contract(frozen['v2'][observers.READER].decode(), (ROOT / observers.READER).read_text())
    result['frozen'] = {'unit': frozen['unit'], 'revision': frozen['revision'],
                        'authored_sources': frozen['authored_sources'],
                        'readers': {version: registries.pin(frozen[version][observers.READER])
                                    for version in ('v1', 'v2')}}
    return result


def source_inputs():
    return {name: registries.pin((ROOT / name).read_bytes()) for name in SOURCE_FILES}


def retained_inputs():
    result = {}
    for name, expected in RETAINED.items():
        entry = {'path': 'target/peer_prune_window_r0758/original/' + name, **expected}
        registries.checked_output(ROOT, entry)
        result[entry['path']] = expected
    return result


def run_controls(expected):
    # Full identities are checked before parsing, not just the raw/outer pins
    # asserted by the historical completion predicate.
    retained_inputs()
    result, tool = (json.loads((reader.OUT / name).read_text())
                    for name in ('result.json', 'driver_tool_result.json'))
    raw, outer = ((reader.OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    return reader.run_controls(result, tool, raw, outer, expected)


def contents(receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt', 'work',
                'source_inputs', 'retained_inputs', 'source_contract', 'expected_source', 'report'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or type(receipt.get('work')) is not str or receipt.get('source_inputs') != source_inputs()
            or receipt.get('retained_inputs') != retained_inputs()
            or receipt.get('source_contract') != source_contract()):
        raise ValueError('qualified retained window control receipt required')
    expected = registries.verified(ROOT, receipt['expected_source'], 'window-original')
    if receipt['expected_source']['result']['path'] != receipt['work'] + '/expected.json':
        raise ValueError('original window expectations must belong to declared work')
    path = registries.checked_output(ROOT, receipt['report'])
    if receipt['report']['path'] != receipt['work'] + '/verified.json':
        raise ValueError('retained window report must belong to declared work')
    report = run_controls(expected)
    if path.read_bytes() != (json.dumps(report, indent=2) + '\n').encode():
        raise ValueError('complete original window report and fifteen fault outcomes required')
    return report


def verified(receipt):
    report = contents(receipt)
    body = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registries.checked_output(ROOT, {'path': receipt['receipt'], **registries.pin(body)})
    return report


def producer_files(receipt):
    verified(receipt)
    names = [*SOURCE_FILES, *receipt['retained_inputs'], receipt['receipt'], receipt['report']['path'],
             receipt['expected_source']['result']['path'], receipt['expected_source']['receipt']]
    return {name: registries.pin((ROOT / name).read_bytes()) for name in names}


def prepare(destination):
    output = registries.output_path(ROOT, Path(destination))
    if output.suffix != '.json' or output.exists() or output.is_symlink():
        raise ValueError('fresh retained window JSON receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='window-retained-controls-'))
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
               'scope': SCOPE, 'receipt': output.relative_to(ROOT).as_posix(),
               'work': work.relative_to(ROOT).as_posix()}
    try:
        inputs, retained = source_inputs(), retained_inputs()
        receipt.update(source_inputs=inputs, retained_inputs=retained, source_contract=source_contract())
        source = registries.generate(ROOT, (work / 'expected.json').relative_to(ROOT), 'window-original')
        receipt['expected_source'] = source
        report = run_controls(registries.verified(ROOT, source, 'window-original'))
        path = work / 'verified.json'
        path.write_text(json.dumps(report, indent=2) + '\n')
        receipt['report'] = {'path': path.relative_to(ROOT).as_posix(), **registries.pin(path.read_bytes())}
        receipt['qualified'] = True
        contents(receipt)
        if source_inputs() != inputs or retained_inputs() != retained:
            raise ValueError('retained window sources or inputs changed during execution')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt
