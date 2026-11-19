"""Reconstruct the frozen DOC0288 diagnostic sources; never execute the probe."""
import argparse
import ast
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import historical_patch_support as support
from pg_preparation_profiles_inputs import output_path

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
INPUTS = ART + 'fcntl_reference_inputs/'
TARGET = 'target/peer_plain_replay_r0753/'
ORIGIN = {'unit': 'REASONBRAID-DOC-0288', 'revision': '2dd25f45b325aa2758aa86465fa5b19ed737ef7a'}
EXPECTED = {
    'fcntl_reference.py': {'bytes': 4052, 'sha256': '78bcb05dbe97a41cb46e656128ec6e477c8c1353128f799a7249efdf1cef3eea'},
    'fcntl_reference_child.py': {'bytes': 987, 'sha256': '3fecd083b8f7420ab0f6123af9c78989bca135a6f470cf002619be614722371c'},
    'fcntl_reference_lldb.py': {'bytes': 1934, 'sha256': '92b7887edc93f08b38e8fca4da426e6f60a1481c8d66568be352222e604899e0'},
}
PUBLISHED = {'bytes': 7830, 'sha256': '2751162e6a0b477166f2a9286b515688fa943a3c6b39d0bf9e175cb235b1b5a7'}
SOURCE_FILES = (ART + 'fcntl_reference_recipe.py', ART + 'historical_patch_support.py',
                ART + 'pg_preparation_profiles_inputs.py', '.githooks/check_source_reviews.py', 'scripts/project_env.py',
                *(INPUTS + name for name in EXPECTED))


def pin(body):
    return {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()}


def source_images(root):
    images = {}
    for name, expected in EXPECTED.items():
        path = root / INPUTS / name
        if path.is_symlink() or not path.is_file() or path.stat().st_dev != root.stat().st_dev:
            raise ValueError('regular same-volume authored fcntl input required')
        body = path.read_bytes()
        if pin(body) != expected:
            raise ValueError('exact frozen authored fcntl input required: ' + name)
        ast.parse(body)
        images[TARGET + name] = body
    return images


def publication(raw):
    lines = raw.splitlines(keepends=True)
    indexes = [line for line in lines if line.startswith(b'index ')]
    if len(indexes) != 3 or any(not re.fullmatch(rb'index 00000000\.\.[0-9a-f]{8}\n', line) for line in indexes):
        raise ValueError('exact three new-file index headers required')
    published = b''.join(line for line in lines if not line.startswith(b'index '))
    if pin(published) != PUBLISHED:
        raise ValueError('complete original fcntl publication required')
    return published


def producer_inputs(root):
    return {name: pin((root / name).read_bytes()) for name in SOURCE_FILES}


def generate(root, destination):
    output = output_path(root, Path(destination))
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if any(path.exists() or path.is_symlink() for path in (output, receipt_path)):
        raise ValueError('fresh fcntl patch and receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='fcntl-reference-source-'))
    receipt = {'qualified': False, 'origin': ORIGIN, 'work': work.relative_to(root).as_posix(),
               'scope': 'Frozen authored Python/source mechanics only; no child, LLDB attach, native lifecycle '
                        'or compiler syscall/file attribution qualification.'}
    try:
        sources = producer_inputs(root)
        receipt['producer_inputs'] = sources
        after = source_images(root)
        receipt['authored_inputs'] = {INPUTS + name: expected for name, expected in EXPECTED.items()}
        receipt['before'] = {}
        receipt['after'] = {name: pin(body) for name, body in after.items()}
        raw, _ = support.tree_patch_from_sources(work, {}, after)
        receipt['raw_patch'] = pin(raw)
        with (work / 'raw.patch').open('xb') as stream:
            stream.write(raw)
        published = publication(raw)
        with output.open('xb') as stream:
            stream.write(published)
        receipt['published_patch'] = pin(published)
        receipt['mechanics'] = support.tree_apply_roundtrip(work, {}, after, output)
        if producer_inputs(root) != sources:
            raise ValueError('fcntl source producers changed during reconstruction')
        receipt['qualified'] = True
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', metavar='target/FRESH/fcntl.patch')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(generate(ROOT, args.output), sort_keys=True))
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'fcntl source reconstruction refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
