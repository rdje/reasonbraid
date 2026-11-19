"""Prepare a source-only projection of the original seven-kind node program."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import admin_node_recipe
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity

ORIGINAL_MODULE = 'crates/reasonbraid-server/tests/support/admin_node_retirement_baseline.rs'
ARTIFACTS = 'docs/tasks/artifacts/peer-collab/'
# Explicit own Python source closure; no transitive compiler/toolchain claim.
SOURCE_FILES = tuple(ARTIFACTS + name for name in (
    'admin_node_projection.py', 'admin_node_recipe.py', 'admin_node_inputs.py',
    'recruitment_fixture_recipe.py', 'historical_patch_support.py',
    'recruitment_identity_recipe.py', 'recruitment_close_guard_recipe.py',
    'admission_predicate_comparison.py', 'pg_preparation_profiles_inputs.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')


def producer_inputs(root):
    return {name: identity((root / name).read_bytes()) for name in SOURCE_FILES}


def reconstruct_original(root, destination):
    sources = producer_inputs(root)
    receipt = admin_node_recipe.generate(root, destination)
    source = admin_node_recipe.original_controls(root)
    if not receipt['qualified'] or identity(source) != receipt['after'][ORIGINAL_MODULE]:
        raise ValueError('source reconstruction must match the complete checked module')
    if producer_inputs(root) != sources:
        raise ValueError('source recipe inputs changed during reconstruction')
    receipt['source_recipe_inputs'] = sources
    return source, receipt


def prepare(root, destination, project, projector):
    output = output_path(root, destination)
    if output.exists() or output.is_symlink():
        raise ValueError('fresh projection receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='node-projection-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(),
               'scope': 'Source reconstruction, projection and formatting only; '
                        'no Rust compilation, PostgreSQL, historical proof replay or production mutation.'}
    try:
        original, reconstruction = reconstruct_original(root, (work / 'original.patch').relative_to(root))
        (work / 'original.rs').write_bytes(original)
        candidate, report = project(original.decode())
        unformatted = candidate.encode()
        (work / 'unformatted.rs').write_bytes(unformatted)
        formatted = work / 'candidate.rs'
        formatted.write_bytes(unformatted)
        command = ['rustfmt', '--edition', '2021', formatted.relative_to(root).as_posix()]
        native = subprocess.run(command, cwd=root, capture_output=True)
        (work / 'rustfmt.log').write_bytes(native.stdout + native.stderr)
        receipt.update(original_source=identity(original), source_reconstruction=reconstruction,
                       projector={'path': projector, **identity((root / projector).read_bytes())},
                       unformatted=identity(unformatted), projection=report,
                       rustfmt={'argv': command, 'returncode': native.returncode})
        if native.returncode:
            raise ValueError('rustfmt failed; native result/log retained')
        receipt['formatted'] = identity(formatted.read_bytes())
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def run_cli(prepare_source, destination):
    try:
        result = prepare_source(destination)
        print('Source projection prepared: ' + str(result['formatted']))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'source projection refused: {error}', file=sys.stderr)
        return 1
    return 0
