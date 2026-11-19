"""Authenticate the unchanged shared Rust controllers and retained library oracle.

This source/library foundation does not invoke a controller, change its entry
point, prepare a native bank or establish a fresh Rust result.
"""
import argparse
import ast
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import prune_window_expected_sources as library

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
PRIOR = ART + 'prune_window_repair_rust_gates.py'
CURRENT = ART + 'adjudication_repair_rust.py'
UNIT = 'REASONBRAID-DOC-0305'
NAMES = {'main', 'pin', 'verify'}
SOURCE_FILES = (*library.SOURCE_FILES, ART + 'rust_gate_expected_sources.py', PRIOR, CURRENT)
SCOPE = ('Unchanged shared Rust controller source and checked retained-library expectations only; '
         'no controller invocation, native bank, compilation or fresh Rust result.')


def producer_inputs(root):
    return {name: library.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def controller_contract(original, prior, current):
    if prior != original:
        raise ValueError('complete unchanged prior Rust controller required')
    def selected(text):
        try:
            nodes = [node for node in ast.parse(text).body
                     if isinstance(node, ast.FunctionDef) and node.name in NAMES]
        except SyntaxError as error:
            raise ValueError('parseable Rust gate controller source required') from error
        functions = {node.name: ast.get_source_segment(text, node) for node in nodes}
        if len(nodes) != 3 or set(functions) != NAMES:
            raise ValueError('exact three unique Rust gate functions required')
        return functions
    expected = selected(original)
    if selected(current) != expected:
        raise ValueError('copied Rust gate function source changed')
    return {'functions': sorted(expected), 'entry_bridge': 'unchanged',
        'function_sources': {name: library.registry.pin(text.encode()) for name, text in sorted(expected.items())},
        'scope': 'Complete prior controller and three copied function texts are unchanged; no Rust execution.'}


def controller_source(root):
    revision = library.registry.resolve(root, UNIT)
    original = library.registry.GitSources(root, revision).read(PRIOR)
    result = controller_contract(original.decode(), (root / PRIOR).read_bytes().decode(), (root / CURRENT).read_bytes().decode())
    result['original'] = {'unit': UNIT, 'revision': revision, 'path': PRIOR, **library.registry.pin(original)}
    return result


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'scope', 'receipt',
                'work', 'source_inputs', 'controller_source', 'library_source'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('receipt')) is not str
            or type(receipt.get('work')) is not str or receipt.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified shared Rust source/library receipt required')
    if receipt['controller_source'] != controller_source(root):
        raise ValueError('shared Rust controller source metadata changed')
    values = library.verified(root, receipt['library_source'], 'library')
    if receipt['library_source']['result']['path'] != receipt['work'] + '/library.json':
        raise ValueError('library output must belong to its declared source work')
    return values


def verified(root, receipt):
    values = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    library.registry.checked_output(root, {'path': receipt['receipt'], **library.registry.pin(encoded)})
    return values


def producer_files(root, receipt):
    verified(root, receipt)
    names = [*SOURCE_FILES, receipt['receipt'], receipt['library_source']['result']['path'],
             receipt['library_source']['receipt'], library.PRIOR_NATIVE['path']]
    return {name: library.registry.pin((root / name).read_bytes()) for name in dict.fromkeys(names)}


def prepare(root, destination):
    output = library.registry.output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh shared Rust source/library receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='rust-gate-source-'))
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'scope': SCOPE, 'receipt': output.relative_to(root).as_posix(), 'work': work.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        receipt['source_inputs'] = inputs
        receipt['controller_source'] = controller_source(root)
        receipt['library_source'] = library.generate(root, (work / 'library.json').relative_to(root), 'library')
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('shared Rust source/library producers changed during preparation')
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
    parser.add_argument('output', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(prepare(ROOT, args.output), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'shared Rust source/library preparation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
