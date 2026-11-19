"""Shared source-only driver for historical server fixture recipes."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, history_tip, resolve
from pg_preparation_profiles_inputs import output_path
from recruitment_identity_recipe import identity
from recruitment_close_guard_recipe import replace_one
import historical_patch_support as support

PROFILES = 'crates/reasonbraid-server/tests/profiles.rs'
SUPPORT = 'crates/reasonbraid-server/tests/support/'


def source_images(profiles, fixture, module, transform, *, placement='before_imports', main_source=PROFILES):
    relative = Path(main_source)
    if (relative.is_absolute() or relative.as_posix() != main_source
            or '..' in relative.parts or '\\' in main_source or relative.suffix != '.rs'):
        raise ValueError('one canonical repository-relative Rust test source required')
    if not re.fullmatch(r'[a-z][a-z0-9_]*', module):
        raise ValueError('one plain Rust fixture module name required')
    if f'mod {module};'.encode() in profiles:
        raise ValueError('original profiles source without experiment required')
    registration = f'#[path = "support/{module}.rs"]\nmod {module};\n\n'
    if placement == 'before_imports':
        expanded = replace_one(profiles.decode(), 'use std::net::SocketAddr;\n',
                               registration + 'use std::net::SocketAddr;\n').encode()
    elif placement == 'append' and profiles.endswith(b'\n'):
        expanded = profiles + b'\n' + registration.rstrip('\n').encode() + b'\n'
    else:
        raise ValueError('known registration placement and complete profiles source required')
    return {main_source: profiles}, {main_source: expanded, SUPPORT + module + '.rs': transform(fixture)}


def generate(root, destination, *, base_unit, authored_unit, fixture, module, transform,
             blank_context=True, placement='before_imports', main_source=PROFILES,
             additional_fixtures=(), patch_transform=None, source_history='HEAD'):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct patch and receipt paths required')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and receipt required')
    history = history_tip(root, source_history)
    base = resolve(root, base_unit, history=history)
    authored = resolve(root, authored_unit, history=history)
    original = GitSources(root, base).read(main_source)
    authored_source = GitSources(root, authored).read(fixture)
    if len(set(additional_fixtures)) != len(additional_fixtures) or fixture in additional_fixtures:
        raise ValueError('distinct additional authored fixture paths required')
    additional = {name: GitSources(root, authored).read(name) for name in additional_fixtures}
    compose = (lambda source: transform(source, additional)) if additional else transform
    before, after = source_images(original, authored_source, module, compose,
                                  placement=placement, main_source=main_source)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='recruitment-source-'))
    raw, published = support.tree_patch_from_sources(work, before, after, blank_context=blank_context)
    if patch_transform is not None:
        raw, published = patch_transform(raw), patch_transform(published)
    with output.open('xb') as stream:
        stream.write(published)
    (work / 'raw.patch').write_bytes(raw)
    receipt = {'source_history': history, 'base_revision': base, 'authored_revision': authored, 'authored_fixture_path': fixture,
               'authored_fixture': identity(authored_source),
               'additional_authored_fixtures': {name: identity(body) for name, body in additional.items()},
               'before': {name: identity(body) for name, body in before.items()},
               'after': {name: identity(body) for name, body in after.items()},
               'raw_patch': identity(raw), 'published_patch': identity(published),
               'patch_transform': patch_transform.__name__ if patch_transform is not None else None,
               'work': work.relative_to(root).as_posix(), 'qualified': False,
               'scope': 'Source reconstruction and standalone multi-file mechanics only; '
                        'no new Rust compilation, PostgreSQL or runtime qualification.'}
    try:
        receipt['mechanics'] = support.tree_apply_roundtrip(work, before, after, output)
        receipt['qualified'] = True
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(root, arguments, recipe_name, **configuration):
    if len(arguments) != 1:
        print(f'usage: {recipe_name} target/FRESH/baseline.patch', file=sys.stderr)
        return 2
    try:
        result = generate(root, Path(arguments[0]), **configuration)
        print('Historical fixture regenerated: ' + str(result['published_patch']))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'historical fixture regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0
