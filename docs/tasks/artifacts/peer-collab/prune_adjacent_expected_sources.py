"""Reconstruct the eleven-suite adjacent plan from retained raw and named sources.

This establishes source/input custody only, never a fresh native listing,
PostgreSQL result, complete historical bank or runtime qualification.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

import expected_registry_sources as registry
import prune_adjacent_verify as reader

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = (*registry.SOURCE_FILES, ART + 'prune_adjacent_expected_sources.py', ART + 'prune_adjacent_verify.py')
UNIT = 'REASONBRAID-DOC-0301'
FILENAME = 'prune_adjacent_expected_results.json'
EXPECTED = {'bytes': 23635, 'sha256': 'a381194d12edd6d92612c78b171ea7e954ae9d61919724b1781431215f66ad84'}
# Reviewed suite/input selection and all-pass judgments; names are regenerated.
PRIOR = (
    ('node_enrollment', 26, 2388, 'f12184ef5e9b60497bf55d00d0f8d40640fe48755c2f3ded518fb0e0d46220a3'),
    ('node_channel', 60, 6092, 'f6deb73986ccb1480c31b4a7f0b49332f7c3981a5ef822ca92fb8242d3c5c1d1'),
    ('node_replacement', 2, 2457, '34746f72d610c9c65951e89858f11e5e2b40a3d4216aca76ef617e1e1b14e739'),
    ('retirement', 34, 122116, 'be85e3d50751b60f5f243a7731af1b3a9db21d6f2342a458678d706cf92be195'),
    ('authority', 22, 1833, '0ce6fd24b689ead263c118b710d65ac025d36653f8dcf576ba3197d3d85619bb'),
    ('authority_transaction', 16, 1679, 'd04961fca289b2bfa9cfe3e11faaea791c5821121382f66811681f4d1927d9c9'),
    ('command_api', 46, 7132, '52fde388dbde4fcb512eedd0e132d422be6abfc2b6826b76561799b3d4a44def'),
    ('command_ordering', 7, 913, '52e3be493ebd7e8ce85e32b76b8f70883f57b957deb5f1ef9ce987c0dd58123e'),
    ('mcp_write', 7, 835, 'aab7a91b4dfeda03ffdb46cef78924e28a9e68bdc2a954a704c2316bfc44dbbd'),
)
PRIOR_DIRECTORY = 'target/peer_duplicate_replay_r0756/adjacent'
ADDED = (
    ('node_inbox', 12, 72126, '04a4e6708b085f8e4a88ceb0102932e894f38f316af2126d2141c39328d7e8d2'),
    ('node_work', 28, 147962, 'b2501200966ca8e5a078cc31d1b6d4e0019535177fcc13d39de5f512aafd6e1a'),
)
SCOPE = ('Authenticated nine prior raw populations plus two named authored source populations; '
         'no old JSON input, fresh listing, PostgreSQL result or full historical/native qualification.')


def producer_inputs(root):
    return {name: registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def retained_population(raw, count):
    text = raw.decode()
    names = re.findall(r'^test (\S+) \.\.\. ', text, re.M)
    if len(names) != len(set(names)) or len(names) != count:
        raise ValueError('complete unique retained adjacent population required')
    values = {name: 'ok' for name in sorted(names)}
    row = {'summary': ['ok', str(count), '0', '0', '0', '0'], 'named_results': values}
    reader.native(text, row)
    return row


def population(root):
    rows, retained = [], []
    for index, (suite, count, size, digest) in enumerate(PRIOR, 1):
        entry = {'path': f'{PRIOR_DIRECTORY}/command-{index}.log', 'bytes': size, 'sha256': digest}
        raw = registry.checked_output(root, entry).read_bytes()
        row = retained_population(raw, count)
        rows.append(dict(suite=suite, **row, previous_raw=entry))
        retained.append(entry)
    revision = registry.resolve(root, UNIT)
    source = registry.GitSources(root, revision)
    inputs = {}
    def read(path):
        raw = source.read(registry.source_path(path))
        inputs[path] = registry.pin(raw)
        return raw
    for suite, count, size, digest in ADDED:
        path = registry.TEST_ROOT + suite + '.rs'
        if registry.pin(read(path)) != {'bytes': size, 'sha256': digest}:
            raise ValueError('exact named adjacent population source required')
        names = registry.enumerate_tests(read, source.paths, path)
        if len(names) != count or set(names.values()) != {'ok'}:
            raise ValueError('complete reviewed adjacent source population required')
        rows.append(dict(suite=suite, summary=['ok', str(count), '0', '0', '0', '0'],
            named_results={name: names[name] for name in sorted(names)},
            population_source=dict(path=path, **inputs[path])))
    if len(rows) != 11 or len({row['suite'] for row in rows}) != 11 or sum(len(row['named_results']) for row in rows) != 260:
        raise ValueError('exact eleven-suite260 adjacent selection required')
    encoded = (json.dumps(rows, indent=2) + '\n').encode()
    if registry.pin(encoded) != EXPECTED:
        raise ValueError('complete original adjacent plan serialization required')
    return rows, encoded, {'unit': UNIT, 'revision': revision, 'files': inputs, 'retained_inputs': retained}


def contents(root, receipt):
    required = {'format_version', 'qualified', 'native_qualification', 'original_filename',
                'scope', 'receipt', 'producer_inputs', 'source', 'result'}
    if (type(receipt) is not dict or set(receipt) != required or type(receipt.get('format_version')) is not int
            or receipt['format_version'] != 1 or receipt.get('qualified') is not True
            or receipt.get('native_qualification') is not False or receipt.get('scope') != SCOPE
            or receipt.get('original_filename') != FILENAME or receipt.get('producer_inputs') != producer_inputs(root)):
        raise ValueError('qualified adjacent source/input receipt required')
    rows, encoded, provenance = population(root)
    if receipt['source'] != provenance:
        raise ValueError('adjacent source/input provenance changed')
    output = registry.checked_output(root, receipt['result'])
    if output.read_bytes() != encoded:
        raise ValueError('adjacent plan differs from source/input declarations')
    if receipt['receipt'] != output.with_name(output.stem + '.receipt.json').relative_to(root).as_posix():
        raise ValueError('adjacent paired receipt must match its data path')
    return rows


def verified(root, receipt):
    rows = contents(root, receipt)
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registry.checked_output(root, dict(path=receipt['receipt'], **registry.pin(encoded)))
    return rows


def producer_files(root, receipt):
    verified(root, receipt)
    names = [*SOURCE_FILES, receipt['receipt'], receipt['result']['path'],
             *(entry['path'] for entry in receipt['source']['retained_inputs'])]
    return {name: registry.pin((root / name).read_bytes()) for name in dict.fromkeys(names)}


def generate(root, destination):
    output = registry.output_path(root, Path(destination))
    if output.suffix != '.json':
        raise ValueError('JSON adjacent plan destination required')
    paired = output.with_name(output.stem + '.receipt.json')
    if any(path.exists() or path.is_symlink() for path in (output, paired)):
        raise ValueError('fresh adjacent plan and paired receipt required')
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'original_filename': FILENAME, 'scope': SCOPE, 'receipt': paired.relative_to(root).as_posix()}
    try:
        inputs = producer_inputs(root)
        receipt['producer_inputs'] = inputs
        _, encoded, provenance = population(root)
        receipt['source'] = provenance
        with output.open('xb') as stream:
            stream.write(encoded)
        receipt['result'] = dict(path=output.relative_to(root).as_posix(), **registry.pin(encoded))
        receipt['qualified'] = True
        contents(root, receipt)
        if producer_inputs(root) != inputs:
            raise ValueError('adjacent producers changed during generation')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt.update(qualified=False, error=str(error))
        raise
    finally:
        with paired.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', metavar='target/FRESH/plan.json')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(generate(ROOT, args.output), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjacent plan preparation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
