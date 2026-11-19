#!/usr/bin/env python3
"""Reconstruct the R0730 accepted-thread-spelling negative from authored source.

This generates a local diff and checks standalone source-image mechanics. It
does not run PostgreSQL or change production sources.
"""
import difflib
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path
import historical_patch_support as support

ROOT = Path(__file__).resolve().parents[4]
UNIT = 'REASONBRAID-REPAIR-0730'
SOURCE = 'crates/reasonbraid-server/src/api/recruitment_open.rs'


def negative_source(before):
    """Reverse only the original five canonical-spelling uses, failing on drift."""
    source = before.decode('utf-8')
    for checked, original in (
            ('            let thread_wire = thread.to_string();\n', ''),
            ('.bind(&thread_wire)', '.bind(thread.to_string())'),
            ('target: Some(&thread_wire)', 'target: Some(&req.thread_id)'),
            ('thread_id: &thread_wire', 'thread_id: &req.thread_id'),
            ('"thread_id": thread_wire', '"thread_id": req.thread_id')):
        if source.count(checked) != 1:
            raise ValueError('one exact R0730 checked-spelling use required: ' + checked.strip())
        source = source.replace(checked, original)
    return source.encode('utf-8')


def source_patch(before, after):
    # The original producer used the standard unified format, without Git's
    # index/header/function-context additions. Diff bytes are derived afresh.
    return ''.join(difflib.unified_diff(
        before.decode().splitlines(keepends=True), after.decode().splitlines(keepends=True),
        fromfile='a/' + SOURCE, tofile='b/' + SOURCE)).encode()


def identity(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def generate(root, destination):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and adjacent receipt required')
    revision = resolve(root, UNIT)
    before = GitSources(root, revision).read(SOURCE)
    after = negative_source(before)
    body = source_patch(before, after)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='identity-source-'))
    with output.open('xb') as stream:
        stream.write(body)
    receipt = {'source_revision': revision, 'source_path': SOURCE,
               'checked_source': identity(before), 'negative_source': identity(after),
               'patch': identity(body), 'work': work.relative_to(root).as_posix(),
               'qualified': False,
               'scope': 'Exact source reconstruction and standalone patch mechanics only; '
                        'no new Rust compilation, PostgreSQL or runtime qualification.'}
    try:
        receipt['mechanics'] = support.apply_roundtrip(work, SOURCE, before, after, output)
        receipt['qualified'] = True
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main():
    if len(sys.argv) != 2:
        print('usage: recruitment_identity_recipe.py target/FRESH/identity.patch', file=sys.stderr)
        return 2
    try:
        result = generate(ROOT, Path(sys.argv[1]))
        print('Recruitment identity baseline regenerated: ' + str(result['patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'identity baseline regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
