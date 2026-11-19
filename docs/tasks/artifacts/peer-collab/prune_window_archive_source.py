"""Reconstruct and retain an ignored prune_window archive from authored source."""
import json
from pathlib import Path
import subprocess
import tempfile

import prune_window_recipe as recipe
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity

ARTIFACTS = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = tuple(ARTIFACTS + name for name in (
    'prune_window_archive_source.py', 'prune_window_recipe.py', 'recruitment_fixture_recipe.py',
    'historical_patch_support.py', 'recruitment_identity_recipe.py',
    'recruitment_close_guard_recipe.py', 'admission_predicate_comparison.py',
    'pg_preparation_profiles_inputs.py', 'prune_window_checkpoint.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')


def producer_inputs(root):
    return {name: identity((root / name).read_bytes()) for name in SOURCE_FILES}


def archive_path(root, entry):
    path = output_path(root, Path(entry['path']))
    if path.is_symlink() or not path.is_file() or path.stat().st_dev != root.stat().st_dev:
        raise ValueError('regular same-volume target archive required')
    if identity(path.read_bytes()) != {key: entry[key] for key in ('bytes', 'sha256')}:
        raise ValueError('prune_window archive identity changed')
    return path


def prepare(root, destination=None):
    if destination is None:
        parent = output_path(root, Path('target/peer_prune_window_r0758/archive-source/receipt')).parent
        work = Path(tempfile.mkdtemp(dir=parent, prefix='prune_window-archive-'))
        output = work / 'source.json'
    else:
        output = output_path(root, destination)
        if output.exists() or output.is_symlink():
            raise ValueError('fresh prune_window archive source receipt required')
        work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune_window-archive-'))
    receipt = {'qualified': False, 'receipt': output.relative_to(root).as_posix(),
               'scope': 'Original prune_window source and archive mechanics only; no Rust compilation, '
                        'PostgreSQL, native input bank, historical raw evidence or production qualification.'}
    try:
        sources = producer_inputs(root)
        receipt['producer_inputs'] = sources
        patch = work / 'published.patch'
        reconstruction = recipe.generate(root, patch.relative_to(root))
        receipt['source_reconstruction'] = reconstruction
        archive = identity(patch.read_bytes())
        if not reconstruction['qualified'] or archive != reconstruction['published_patch']:
            raise ValueError('complete source reconstruction must qualify the archive')
        if producer_inputs(root) != sources:
            raise ValueError('prune_window archive sources changed during reconstruction')
        raw = {'path': (Path(reconstruction['work']) / 'raw.patch').as_posix(), **reconstruction['raw_patch']}
        raw_path = archive_path(root, raw)
        if set(reconstruction['before']) != {recipe.MAIN} or set(reconstruction['after']) != {recipe.MAIN, recipe.FIXTURE}:
            raise ValueError('exact original prune-window source extent required')
        def images(group):
            result = {}
            for name, expected in reconstruction[group].items():
                entry = {'path': (Path(reconstruction['work']) / group / name).as_posix(), **expected}
                result[name] = archive_path(root, entry).read_bytes()
            return result
        raw_work = work / 'executed-mechanics'
        raw_work.mkdir()
        receipt['executed_mechanics'] = recipe.driver.support.tree_apply_roundtrip(
            raw_work, images('before'), images('after'), raw_path)
        if producer_inputs(root) != sources:
            raise ValueError('prune-window archive sources changed during executed mechanics')
        published = {'path': patch.relative_to(root).as_posix(), **archive}
        archive_path(root, published)
        receipt.update(archives={'published': published,
                                 'executed': raw}, qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def verified_reconstruction(root, receipt):
    reconstruction = receipt['source_reconstruction']
    for mechanics in (reconstruction['mechanics'], receipt['executed_mechanics']):
        if (not receipt['qualified'] or not reconstruction['qualified'] or len(mechanics) != 6
                or any(row['returncode'] != 0 for row in mechanics)):
            raise ValueError('qualified published and executed six-state reconstruction required')
    if receipt['producer_inputs'] != producer_inputs(root):
        raise ValueError('prune_window archive producer inputs changed')
    return reconstruction


def retain(root, destination, body):
    """Create or verify generated target bytes, never overwrite different bytes."""
    output = output_path(root, destination)
    if output.is_symlink():
        raise ValueError('linked prune_window archive destination refused')
    expected = identity(body)
    if output.exists():
        if not output.is_file() or output.stat().st_dev != root.stat().st_dev:
            raise ValueError('regular same-volume existing archive required')
        if output.read_bytes() != body:
            raise ValueError('existing prune_window archive differs; retain it without overwrite')
    else:
        with output.open('xb') as stream:
            stream.write(body)
    return {'path': output.relative_to(root).as_posix(), **expected}


def original_module(root, receipt):
    reconstruction = verified_reconstruction(root, receipt)
    entry = {'path': (Path(reconstruction['work']) / 'after' / recipe.FIXTURE).as_posix(),
             **reconstruction['after'][recipe.FIXTURE]}
    return archive_path(root, entry).read_bytes()


def materialize(root, destination, receipt, representation='executed'):
    """Use fresh source reconstruction to create or verify a stable bank archive."""
    if representation not in ('executed', 'published'):
        raise ValueError('declared executed or published representation required')
    reconstruction = verified_reconstruction(root, receipt)
    entry = receipt['archives'][representation]
    source = archive_path(root, entry)
    body = source.read_bytes()
    expected = reconstruction['raw_patch' if representation == 'executed' else 'published_patch']
    if identity(body) != expected:
        raise ValueError('regenerated prune_window archive identity changed')
    return retain(root, destination, body)
