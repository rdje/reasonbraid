"""Publish the original adjudication projection only in fresh ignored storage."""
import json
from pathlib import Path
import re
import subprocess
import tempfile

import admin_node_projection as preparation
import admin_adjudication_recipe as recipe
import adjudication_projection as projection
import expected_registry_sources as registries
import historical_patch_support as support
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity

ARTIFACTS = 'docs/tasks/artifacts/peer-collab/'
APPEND = b'\n#[path = "support/admin_adjudication_retirement_baseline.rs"]\nmod admin_adjudication_retirement_baseline;\n'
MODULE = recipe.driver.SUPPORT + recipe.MODULE + '.rs'
SOURCE_FILES = tuple(dict.fromkeys(
    preparation.SOURCE_FILES + registries.SOURCE_FILES + tuple(ARTIFACTS + name for name in (
        'adjudication_baseline_outputs.py', 'admin_adjudication_recipe.py',
        'adjudication_projection.py', 'adjudication_baseline.py', 'adjudication_seal.py',
        'adjudication_readbacks.py', 'adjudication_controls.py', 'prune_historical_controls.py',
        'prune_readbacks.py', 'duplicate_replay_readbacks.py',
    ))))


def predecessor(root, destination):
    return registries.generate(root, destination, 'prune-repaired')


def predecessor_values(root, source):
    return registries.verified(root, source, 'prune-repaired')


def original_candidate(root):
    authored = recipe.driver.GitSources(root,
        recipe.driver.resolve(root, recipe.CONFIGURATION['authored_unit'])).read(recipe.FIXTURE)
    return recipe.experiment_source(authored)


def pin_file(root, path):
    return {'path': path.relative_to(root).as_posix(), **identity(path.read_bytes())}


def regular_target(root, relative):
    path = output_path(root, relative)
    if path.is_symlink() or not path.is_file() or path.stat().st_dev != root.stat().st_dev:
        raise ValueError('regular same-volume target file required')
    return path


def archive_path(root, entry):
    path = regular_target(root, Path(entry['path']))
    if identity(path.read_bytes()) != {key: entry[key] for key in ('bytes', 'sha256')}:
        raise ValueError('adjudication archive identity changed')
    return path


def source_image(root, outputs, label, name):
    return regular_target(root, Path(outputs['source_trees'][label]) / name)


def expected_results(prior, candidate):
    if (type(prior) is not dict or len(prior) != 87
            or any(type(value) is not str or value != 'ok' for value in prior.values())):
        raise ValueError('exact eighty-seven passing predecessor expectations required')
    profile = registries.profile('prune-repaired')
    if identity((json.dumps(prior, indent=2) + '\n').encode()) != {
            'bytes': profile['size'], 'sha256': profile['digest']}:
        raise ValueError('exact original prune predecessor names and ordering required')
    wrappers = re.findall(rb'async fn (case_7_\w+)\(\) \{\s*run\(Order::(\w+)\)\.await;', candidate)
    if len(wrappers) != 4 or {order for _, order in wrappers} != {b'Live', b'FreshRetired', b'QueuedRetired', b'EarlierAction'}:
        raise ValueError('exact four original adjudication wrappers required')
    expected = dict(prior)
    for name, order in wrappers:
        key = recipe.MODULE + '::' + name.decode()
        if key in expected:
            raise ValueError('adjudication case already present in predecessor expectations')
        expected[key] = 'FAILED' if order in (b'QueuedRetired', b'EarlierAction') else 'ok'
    return expected


def write_outputs(root, destination, original_main, candidate):
    """The actual native writer shared by full and source-only preparation."""
    archive = output_path(root, destination)
    if archive.exists() or archive.is_symlink():
        raise ValueError('fresh ignored adjudication archive required')
    work = Path(tempfile.mkdtemp(dir=archive.parent, prefix='adjudication-diff-'))
    for directory, contents in (('before_tree', {recipe.MAIN: original_main}),
            ('after_tree', {recipe.MAIN: original_main + APPEND, MODULE: candidate})):
        for name, body in contents.items():
            path = work / directory / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open('xb') as stream:
                stream.write(body)
    command = ['git', '-c', 'core.attributesFile=/dev/null', '-c', 'diff.algorithm=myers',
        'diff', '--no-index', '--binary', '--no-ext-diff', '--no-textconv', '--no-color',
        '--no-renames', '--abbrev=7', '--src-prefix=a/', '--dst-prefix=b/', 'before_tree', 'after_tree']
    native = subprocess.run(command, cwd=work, env=support.environment(work), capture_output=True, timeout=30)
    generated = work / 'generated_raw.patch'
    generated.write_bytes(native.stdout)
    (work / 'diff.stderr.log').write_bytes(native.stderr)
    native_receipt = work / 'native_diff.json'
    native_result = {'command': command, 'returncode': native.returncode}
    native_receipt.write_text(json.dumps(native_result, indent=2) + '\n')
    if native.returncode != 1 or native.stderr:
        raise ValueError('one completed adjudication source diff required; native output retained')
    lines = []
    for line in native.stdout.splitlines(keepends=True):
        if line.startswith((b'diff --git ', b'--- ', b'+++ ')):
            for prefix in (b'a/before_tree/', b'a/after_tree/', b'b/before_tree/', b'b/after_tree/'):
                line = line.replace(prefix, prefix[:2])
        lines.append(line)
    raw = b''.join(lines)
    executed = work / 'executed_raw.patch'
    executed.write_bytes(raw)
    blanks = [index for index, line in enumerate(lines) if line == b' \n']
    published = b''.join(b'\n' if line == b' \n' else line for line in lines)
    with archive.open('xb') as stream:
        stream.write(published)
    return {'archive': pin_file(root, archive), 'generated_raw': pin_file(root, generated),
            'executed_raw': pin_file(root, executed), 'work': work.relative_to(root).as_posix(),
            'blank_context_markers_removed': blanks,
            'native_diff': native_result, 'native_receipt': pin_file(root, native_receipt),
            'source_trees': {label: (work / directory).relative_to(root).as_posix()
                for label, directory in (('before', 'before_tree'), ('after', 'after_tree'))}}


def producer_inputs(root, source):
    predecessor_values(root, source)
    names = (*SOURCE_FILES, source['result']['path'], source['receipt'])
    return {name: identity((root / name).read_bytes()) for name in names}


def verify_predecessor(root, bank):
    if type(bank) is not dict:
        raise ValueError('adjudication source/native input record required')
    source = bank.get('predecessor_source')
    prior = predecessor_values(root, source)
    required = producer_inputs(root, source)
    producers = bank.get('producers')
    if type(producers) is not dict or any(producers.get(name) != pin for name, pin in required.items()):
        raise ValueError('complete adjudication predecessor producer custody required')
    return prior


def verify_bank(root, bank):
    prior = verify_predecessor(root, bank)
    expected = expected_results(prior, original_candidate(root))
    if bank.get('expected_suites') != [{'suite': 'administrative_effects', 'named_results': expected}]:
        raise ValueError('adjudication native bank differs from checked original expectations')
    return expected


def prepare(root, destination):
    output = output_path(root, destination)
    if output.exists() or output.is_symlink():
        raise ValueError('fresh adjudication preparation receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjudication-baseline-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(),
        'scope': 'Source reconstruction, projection, formatting and archive mechanics only; '
        'no Rust compilation, PostgreSQL, historical proof replay or production mutation.'}
    try:
        source = predecessor(root, (work / 'predecessor.json').relative_to(root))
        receipt['predecessor_source'] = source
        sources = producer_inputs(root, source)
        receipt['producer_inputs'] = sources
        projected = preparation.prepare(root, (work / 'projection.json').relative_to(root),
            projection.project, ARTIFACTS + 'adjudication_projection.py')
        receipt['projection_receipt'] = projected
        candidate = (root / projected['work'] / 'candidate.rs').read_bytes()
        if not projected['qualified'] or candidate != original_candidate(root):
            raise ValueError('complete projected adjudication source must match the authored original')
        original_main = recipe.driver.GitSources(root,
            recipe.driver.resolve(root, recipe.CONFIGURATION['base_unit'])).read(recipe.MAIN)
        outputs = write_outputs(root, (work / 'baseline.patch').relative_to(root), original_main, candidate)
        receipt['outputs'] = outputs
        receipt['expected'] = expected_results(predecessor_values(root, source), candidate)
        before, after = {recipe.MAIN: original_main}, {recipe.MAIN: original_main + APPEND, MODULE: candidate}
        receipt['output_mechanics'] = support.tree_apply_roundtrip(root / outputs['work'], before, after,
                                                                  archive_path(root, outputs['archive']))
        if producer_inputs(root, source) != sources:
            raise ValueError('adjudication preparation inputs changed during generation')
        receipt.update(formatted=identity(candidate), qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt
