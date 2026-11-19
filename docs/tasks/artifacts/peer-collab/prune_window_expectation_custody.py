"""Checked expectation custody for the R0758 seal and native-result readers."""
import json
from pathlib import Path
import subprocess
import tempfile

import prune_window_expected_sources as sources
import prune_window_repair_prepare as writer

ART = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = (*sources.SOURCE_FILES, ART + 'prune_window_expectation_custody.py',
                ART + 'prune_window_repair_verify.py', ART + 'prune_window_readbacks.py')
SCOPE = ('PG/library/original-window expectation custody, authored source and authenticated '
         'retained-library input only; no full native bank, seal, compilation or new Rust/PG result.')


def producer_inputs(root):
    return {name: sources.registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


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
                'scope', 'source_inputs', 'writer', 'original'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('scope') != SCOPE or type(receipt.get('work')) is not str
            or type(receipt.get('receipt')) is not str
            or receipt.get('source_inputs') != producer_inputs(root)):
        raise ValueError('qualified expectation-custody source receipt required')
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
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'receipt': output.relative_to(root).as_posix(), 'work': work.relative_to(root).as_posix(), 'scope': SCOPE}
    try:
        inputs = producer_inputs(root)
        receipt['source_inputs'] = inputs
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
