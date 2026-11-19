"""Reconstruct and retain an ignored adjudication archive from authored source."""
import json
from pathlib import Path
import subprocess
import tempfile

import admin_adjudication_recipe as recipe
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity

ARTIFACTS = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = tuple(ARTIFACTS + name for name in (
    'adjudication_archive_source.py', 'admin_adjudication_recipe.py', 'recruitment_fixture_recipe.py',
    'historical_patch_support.py', 'recruitment_identity_recipe.py',
    'recruitment_close_guard_recipe.py', 'admission_predicate_comparison.py',
    'pg_preparation_profiles_inputs.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')


def producer_inputs(root):
    return {name: identity((root / name).read_bytes()) for name in SOURCE_FILES}


def archive_path(root, entry):
    path = output_path(root, Path(entry['path']))
    if path.is_symlink() or not path.is_file() or path.stat().st_dev != root.stat().st_dev:
        raise ValueError('regular same-volume target archive required')
    if identity(path.read_bytes()) != {key: entry[key] for key in ('bytes', 'sha256')}:
        raise ValueError('adjudication archive identity changed')
    return path


def prepare(root, destination=None):
    if destination is None:
        parent = output_path(root, Path('target/peer_adjud_r0759/archive-source/receipt')).parent
        work = Path(tempfile.mkdtemp(dir=parent, prefix='adjudication-archive-'))
        output = work / 'source.json'
    else:
        output = output_path(root, destination)
        if output.exists() or output.is_symlink():
            raise ValueError('fresh adjudication archive source receipt required')
        work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjudication-archive-'))
    receipt = {'qualified': False, 'receipt': output.relative_to(root).as_posix(),
               'scope': 'Original adjudication source and archive mechanics only; no Rust compilation, '
                        'PostgreSQL, native input bank, historical raw evidence or production qualification.'}
    try:
        sources = producer_inputs(root)
        receipt['producer_inputs'] = sources
        patch = work / 'original.patch'
        reconstruction = recipe.generate(root, patch.relative_to(root))
        receipt['source_reconstruction'] = reconstruction
        archive = identity(patch.read_bytes())
        if not reconstruction['qualified'] or archive != reconstruction['published_patch']:
            raise ValueError('complete source reconstruction must qualify the archive')
        if producer_inputs(root) != sources:
            raise ValueError('adjudication archive sources changed during reconstruction')
        receipt.update(archive={'path': patch.relative_to(root).as_posix(), **archive}, qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def materialize(root, destination, receipt):
    """Use fresh source reconstruction to create or verify a stable bank archive."""
    output = output_path(root, destination)
    if output.is_symlink():
        raise ValueError('linked adjudication archive destination refused')
    reconstruction = receipt['source_reconstruction']
    mechanics = reconstruction['mechanics']
    if (not receipt['qualified'] or not reconstruction['qualified'] or len(mechanics) != 6
            or any(row['returncode'] != 0 for row in mechanics)):
        raise ValueError('qualified six-state adjudication reconstruction required')
    if receipt['producer_inputs'] != producer_inputs(root):
        raise ValueError('adjudication archive producer inputs changed')
    source = output_path(root, Path(receipt['archive']['path']))
    if source.is_symlink() or not source.is_file() or source.stat().st_dev != root.stat().st_dev:
        raise ValueError('regular same-volume regenerated archive required')
    body = source.read_bytes()
    expected = reconstruction['published_patch']
    if identity(body) != expected or {key: receipt['archive'][key] for key in expected} != expected:
        raise ValueError('regenerated adjudication archive identity changed')
    if output.exists():
        if not output.is_file() or output.stat().st_dev != root.stat().st_dev:
            raise ValueError('regular same-volume existing archive required')
        if output.read_bytes() != body:
            raise ValueError('existing adjudication archive differs; retain it without overwrite')
    else:
        with output.open('xb') as stream:
            stream.write(body)
    return {'path': output.relative_to(root).as_posix(), **expected}
