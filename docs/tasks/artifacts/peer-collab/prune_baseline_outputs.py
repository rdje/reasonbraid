"""Write the original prune experiment outputs only in fresh ignored storage."""
import difflib
import json
from pathlib import Path
import subprocess
import tempfile

import admin_node_projection as preparation
import admin_prune_recipe as recipe
import historical_patch_support as support
import prune_baseline_projection as projection
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity

ARTIFACTS = 'docs/tasks/artifacts/peer-collab/'
PRIOR_EXPECTATIONS = ARTIFACTS + 'duplicate_replay_repaired_expected_results.json'
SOURCE_FILES = preparation.SOURCE_FILES + tuple(ARTIFACTS + name for name in (
    'admin_prune_recipe.py', 'prune_baseline_outputs.py', 'prune_baseline_projection.py',
    'prune_baseline_setup.py', 'prune_baseline_setup_from_git.py',
)) + (PRIOR_EXPECTATIONS,)


def expected_results(prior):
    if len(prior) != 80 or set(prior.values()) != {'ok'}:
        raise ValueError('exact original eighty passing predecessor expectations required')
    expected = dict(prior)
    for number, suffix in enumerate(('live', 'fresh_retired', 'queued_retired', 'earlier_action'), 1):
        name = f'admin_prune_retirement::case_6_{number}_prune_{suffix}'
        if name in expected:
            raise ValueError('prune case already present in predecessor expectations')
        expected[name] = 'ok' if number <= 2 else 'FAILED'
    return expected


def write_outputs(root, destination, original_main, candidate, prior):
    """The shared actual writer used by both legacy and source-only entry points."""
    archive = output_path(root, destination)
    raw_path = output_path(root, archive.parent.relative_to(root) / 'baseline_raw.patch')
    expectations = output_path(root, archive.parent.relative_to(root) / 'prune_baseline_expected_results.json')
    paths = (archive, raw_path, expectations)
    if len(set(paths)) != 3 or any(path.exists() or path.is_symlink() for path in paths):
        raise ValueError('fresh distinct prune output paths required')
    expected = expected_results(prior)
    registration = b'\n#[path = "support/admin_prune_retirement.rs"]\nmod admin_prune_retirement;\n'
    expanded = original_main + registration
    main_diff = ''.join(difflib.unified_diff(original_main.decode().splitlines(True),
        expanded.decode().splitlines(True), 'a/' + recipe.MAIN, 'b/' + recipe.MAIN))
    module_diff = ''.join(difflib.unified_diff([], candidate.decode().splitlines(True),
        '/dev/null', 'b/' + recipe.FIXTURE))
    raw = (f'diff --git a/{recipe.MAIN} b/{recipe.MAIN}\n' + main_diff
           + f'diff --git a/{recipe.FIXTURE} b/{recipe.FIXTURE}\nnew file mode 100644\n'
           + module_diff).encode()
    published = raw.replace(b'\n \n', b'\n\n')
    for path, body in ((raw_path, raw), (archive, published),
                       (expectations, (json.dumps(expected, indent=2) + '\n').encode())):
        with path.open('xb') as stream:
            stream.write(body)
    def pin(path):
        return {'path': path.relative_to(root).as_posix(), **identity(path.read_bytes())}
    return {'archive': pin(archive), 'raw': pin(raw_path), 'expectations': pin(expectations),
            'expected': expected}


def producer_inputs(root):
    return {name: identity((root / name).read_bytes()) for name in SOURCE_FILES}


def prepare(root, destination):
    output = output_path(root, destination)
    if output.exists() or output.is_symlink():
        raise ValueError('fresh prune preparation receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-baseline-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(),
               'scope': 'Source reconstruction, projection, formatting and output mechanics only; '
                        'no Rust compilation, PostgreSQL, historical proof replay or production mutation.'}
    try:
        sources = producer_inputs(root)
        receipt['producer_inputs'] = sources
        projected = preparation.prepare(root, (work / 'projection.json').relative_to(root),
            projection.project, ARTIFACTS + 'prune_baseline_projection.py')
        receipt['projection_receipt'] = projected
        candidate = (root / projected['work'] / 'candidate.rs').read_bytes()
        authored = recipe.driver.GitSources(root,
            recipe.driver.resolve(root, recipe.CONFIGURATION['authored_unit'])).read(recipe.FIXTURE)
        if not projected['qualified'] or candidate != recipe.experiment_source(authored):
            raise ValueError('projection must match the complete original prune source')
        original_main = recipe.driver.GitSources(root,
            recipe.driver.resolve(root, recipe.CONFIGURATION['base_unit'])).read(recipe.MAIN)
        prior = json.loads((root / PRIOR_EXPECTATIONS).read_text())
        outputs = write_outputs(root, (work / 'admin_prune_retirement_baseline.patch').relative_to(root),
                                original_main, candidate, prior)
        receipt['outputs'] = outputs
        registration = b'\n#[path = "support/admin_prune_retirement.rs"]\nmod admin_prune_retirement;\n'
        before = {recipe.MAIN: original_main}
        after = {recipe.MAIN: original_main + registration, recipe.FIXTURE: candidate}
        receipt['output_mechanics'] = support.tree_apply_roundtrip(work, before, after,
                                                                  root / outputs['archive']['path'])
        if producer_inputs(root) != sources:
            raise ValueError('prune preparation inputs changed during generation')
        receipt.update(formatted=identity(candidate), qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt
