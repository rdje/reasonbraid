"""Regenerate historical expected registries from authored tests and outcome rules.

Supports only the reviewed historical profiles. This is source enumeration,
not Rust compilation, native test discovery or runtime qualification.
"""
import argparse
import hashlib
import json
from pathlib import Path
import posixpath
import re
import subprocess
import sys

from admission_predicate_comparison import GitSources, resolve
import admin_duplicate_replay_recipe as duplicate
import admin_prune_recipe as prune
import prune_window_recipe as window
from pg_preparation_profiles_inputs import output_path
from prune_baseline_projection import mask

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
TEST_ROOT = 'crates/reasonbraid-server/tests/'
SERVER_ROOT = 'crates/reasonbraid-server/'
MAIN = TEST_ROOT + 'administrative_effects.rs'
SOURCE_FILES = tuple(ART + name for name in (
    'expected_registry_sources.py', 'prune_baseline_projection.py',
    'admin_duplicate_replay_recipe.py', 'admin_prune_recipe.py', 'prune_window_recipe.py',
    'recruitment_fixture_recipe.py', 'historical_patch_support.py',
    'recruitment_identity_recipe.py', 'recruitment_close_guard_recipe.py',
    'admission_predicate_comparison.py', 'pg_preparation_profiles_inputs.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')

# These are authored checkpoint selections and required outcomes, not catalogs.
PROFILES = {
    'plain-repaired': dict(filename='plain_replay_expected_results.json', unit='REASONBRAID-REPAIR-0753',
        main=MAIN, count=73, recipe=None, failures=(), size=5499,
        digest='748495e5a67bc7fd6dcb123122abae121b9fba794f765ade6fc99d689780d2a6'),
    'duplicate-repaired': dict(filename='duplicate_replay_repaired_expected_results.json', unit='REASONBRAID-REPAIR-0756',
        main=MAIN, count=80, recipe=None, failures=(), size=6126,
        digest='1a1aba4e50cc0257e250f5b557a5343ead6e100a5d96591221db63ce4074b93f'),
    'prune-repaired': dict(filename='prune_repaired_expected_results.json', unit='REASONBRAID-REPAIR-0757',
        main=MAIN, count=87, recipe=None, failures=(), size=6632,
        digest='60cf0ea1193fbad8291cc667d44a105510de10a91c3799c26c43ed3ef3be29e1'),
    'adjudication-repaired': dict(filename='adjudication_repaired_expected_results.json', unit='REASONBRAID-REPAIR-0759',
        main=MAIN, count=94, recipe=None, failures=(), size=7207,
        digest='6fcb0444abea22e4c267f84030ba34897dccb2193310ddfc32ff3f6fafa2724a'),
    'duplicate-original': dict(filename='duplicate_replay_baseline_expected_results.json', unit='REASONBRAID-DOC-0292',
        main=MAIN, count=77, recipe=duplicate, failures=(
            'admin_duplicate_replay_retirement::case_5_3_duplicate_replay_queued_retired',
            'admin_duplicate_replay_retirement::case_5_4_duplicate_replay_earlier_action'), size=5844,
        digest='67e00c186f89fee5c5bdce1f5968971fd8e94215c87d7d51b713de46eeffeb4b'),
    'prune-original': dict(filename='prune_baseline_expected_results.json', unit='REASONBRAID-DOC-0298',
        main=MAIN, count=84, recipe=prune, failures=(
            'admin_prune_retirement::case_6_3_prune_queued_retired',
            'admin_prune_retirement::case_6_4_prune_earlier_action'), size=6383,
        digest='e546e52f3eb2c0825b973afc66f0aa6c4da07f0502d0d08afeaae9a080c2925c'),
    'window-original': dict(filename='prune_window_expected.json', unit='REASONBRAID-DOC-0301',
        main=window.MAIN, count=19, recipe=window, failures=(
            'prune_window::e_duration_overflow', 'prune_window::f_date_overflow',
            'prune_window::g_store_unsupported'), size=1114,
        digest='2f37df9832c3f6f1cc312d5f2cd93609ea3324af239f65d89d58d9e4cf50b698'),
}
IDENTIFIER = r'[A-Za-z_][A-Za-z0-9_]*'
ATTRIBUTES = r'(?:#\[[^\]]*\]\s*)+'
FUNCTION = re.compile(r'(' + ATTRIBUTES + r')(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(' + IDENTIFIER + r')\s*\(')
MODULE = re.compile(r'(' + ATTRIBUTES + r')?(?:pub(?:\([^)]*\))?\s+)?\bmod\s+(' + IDENTIFIER + r')\s*;')
PATH_MODULE = re.compile(r'#\[path\s*=\s*"([^"\\]+)"\]\s*(?:pub\s+)?mod\s+(' + IDENTIFIER + r')\s*;')
SCOPE = ('Authored outcome rules and source membership only; no old JSON/native input, '
         'Rust compilation, native test listing or runtime qualification.')


def pin(body):
    return {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()}


def profile(name):
    if type(name) is not str or name not in PROFILES:
        raise ValueError('reviewed expected-registry profile required')
    return PROFILES[name]


def source_path(path):
    if (type(path) is not str or not path.startswith(SERVER_ROOT) or posixpath.normpath(path) != path
            or '\\' in path or not path.endswith('.rs')):
        raise ValueError(f'canonical owned server source required: {path!r}')
    return path


def enumerate_tests(read, available, path, overlays=None, prefix='', ancestors=(), module_directory=None):
    """Enumerate the reviewed external-module grammar; refuse unsupported forms.

    Explicit path attributes are relative to the containing source directory:
    https://doc.rust-lang.org/reference/items/modules.html#the-path-attribute
    Nested implicit lookup under a path-loaded module needs separate review.
    """
    source_path(path)
    if path in ancestors:
        raise ValueError('cyclic test module source')
    overlays = {} if overlays is None else overlays
    raw = overlays[path] if path in overlays else read(path)
    source, code = raw.decode(), mask(raw.decode())
    if re.search(r'\bmod\s+' + IDENTIFIER + r'\s*\{', code):
        raise ValueError('inline test modules require a reviewed profile')
    depth = 0
    for char in code:
        depth += (char == '{') - (char == '}')
        if depth < 0:
            raise ValueError('balanced test source required')
    if depth:
        raise ValueError('balanced test source required')
    def top_level(position):
        return code.count('{', 0, position) == code.count('}', 0, position)
    results, test_attributes = {}, 0
    for item in FUNCTION.finditer(code):
        attrs = re.findall(r'#\[([^\]]*)\]', item[1])
        tests = [attr for attr in attrs if attr == 'test' or attr.startswith('tokio::test')]
        if not tests:
            continue
        test_attributes += len(tests)
        if (len(tests) != 1 or not top_level(item.start())
                or any(attr.startswith(('cfg', 'ignore')) for attr in attrs)):
            raise ValueError('one unconditional module-level nonignored test required')
        name = prefix + item[2]
        if name in results:
            raise ValueError('duplicate registered test: ' + name)
        results[name] = 'ok'
    expected_attributes = len(re.findall(r'#\[(?:test\s*\]|tokio::test(?:\s*\(|\s*\]))', code))
    if test_attributes != expected_attributes:
        raise ValueError('unsupported test declaration')
    explicit = {}
    for item in PATH_MODULE.finditer(source):
        if code[item.start()] != '#':
            continue
        if not top_level(item.start()) or item[2] in explicit:
            raise ValueError('one module-level path registration required')
        explicit[item[2]] = source_path(posixpath.normpath(posixpath.join(posixpath.dirname(path), item[1])))
    registered = set()
    directory = posixpath.dirname(path) if not ancestors else module_directory
    for item in MODULE.finditer(code):
        attrs, name = item[1] or '', item[2]
        if not top_level(item.start()) or name in registered:
            raise ValueError('one module-level registration required: ' + name)
        if re.search(r'#\[\s*cfg', attrs):
            raise ValueError('conditional module registration requires a reviewed profile')
        if '#[path' in attrs and name not in explicit:
            raise ValueError('unsupported explicit module path syntax')
        registered.add(name)
        if name in explicit:
            target, child_directory = explicit[name], None
        else:
            if directory is None:
                raise ValueError('nested implicit module under path attribute requires review')
            child_directory = posixpath.join(directory, name)
            candidates = [child_directory + '.rs', posixpath.join(child_directory, 'mod.rs')]
            found = [candidate for candidate in candidates if candidate in overlays or candidate in available]
            if len(found) != 1:
                raise ValueError('one available external module source required: ' + name)
            target = source_path(found[0])
        nested = enumerate_tests(read, available, target, overlays, prefix + name + '::',
                                 ancestors + (path,), child_directory)
        if results.keys() & nested.keys():
            raise ValueError('duplicate qualified test names')
        results.update(nested)
    if explicit.keys() - registered:
        raise ValueError('unconsumed module path registration')
    return results


def population(root, name):
    selected = profile(name)
    provenance = {}
    def view(unit):
        revision = resolve(root, unit)
        source = GitSources(root, revision)
        record = provenance.setdefault(unit, {'revision': revision, 'files': {}})
        if record['revision'] != revision:
            raise ValueError('authored registry revision changed')
        def read(path):
            body = source.read(source_path(path))
            identity = pin(body)
            if path in record['files'] and record['files'][path] != identity:
                raise ValueError('authored test source changed during enumeration')
            record['files'][path] = identity
            return body
        return source, read
    original, read = view(selected['unit'])
    overlays, recipe = {}, selected['recipe']
    if recipe is not None:
        _, authored = view(recipe.CONFIGURATION['authored_unit'])
        _, overlays = recipe.driver.source_images(read(selected['main']), authored(recipe.FIXTURE),
            recipe.MODULE, recipe.experiment_source, placement=recipe.CONFIGURATION.get('placement', 'before_imports'),
            main_source=selected['main'])
    names = enumerate_tests(read, original.paths, selected['main'], overlays)
    if len(names) != selected['count'] or not set(selected['failures']) <= names.keys():
        raise ValueError('complete reviewed registry population and failure cases required')
    names.update({case: 'FAILED' for case in selected['failures']})
    order = sorted(names)
    if recipe is not None:
        prefix = recipe.MODULE + '::'
        before = sorted(case for case in names if not case.startswith(prefix))
        after = sorted(case for case in names if case.startswith(prefix))
        if len(after) != (7 if recipe is window else 4):
            raise ValueError('exact original fixture case extent required')
        order = before + after
    values = {case: names[case] for case in order}
    body = (json.dumps(values, indent=2) + '\n').encode()
    if pin(body) != {'bytes': selected['size'], 'sha256': selected['digest']}:
        raise ValueError('complete original registry identity required')
    return values, body, {'authored_sources': provenance,
        'source_overlays': {path: pin(raw) for path, raw in overlays.items()},
        'required_failures': list(selected['failures']), 'expected_count': selected['count']}


def producer_inputs(root):
    return {name: pin((root / name).read_bytes()) for name in SOURCE_FILES}


def checked_output(root, entry):
    if (type(entry) is not dict or set(entry) != {'path', 'bytes', 'sha256'}
            or type(entry['path']) is not str or type(entry['bytes']) is not int or entry['bytes'] < 0
            or type(entry['sha256']) is not str or not re.fullmatch(r'[0-9a-f]{64}', entry['sha256'])):
        raise ValueError('complete expected-registry output identity required')
    path = output_path(root, Path(entry['path']))
    if path.is_symlink() or not path.is_file() or path.stat().st_dev != root.stat().st_dev:
        raise ValueError('regular same-volume target registry required')
    if pin(path.read_bytes()) != {key: entry[key] for key in ('bytes', 'sha256')}:
        raise ValueError('expected-registry output identity changed')
    return path


def verified(root, receipt, name):
    selected = profile(name)
    required = {'format_version', 'qualified', 'native_qualification', 'profile', 'original_filename',
                'receipt', 'scope', 'producer_inputs', 'source', 'result'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('profile') != name or receipt.get('original_filename') != selected['filename']
            or receipt.get('scope') != SCOPE):
        raise ValueError('qualified source-only registry receipt required')
    if receipt.get('producer_inputs') != producer_inputs(root):
        raise ValueError('expected-registry producer inputs changed')
    values, body, provenance = population(root, name)
    if receipt.get('source') != provenance:
        raise ValueError('expected-registry authored provenance changed')
    output = checked_output(root, receipt['result'])
    if output.read_bytes() != body:
        raise ValueError('registry output differs from authored source and rules')
    paired = output.with_name(output.stem + '.receipt.json').relative_to(root).as_posix()
    if receipt['receipt'] != paired:
        raise ValueError('paired registry source receipt required')
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    checked_output(root, {'path': paired, **pin(encoded)})
    return values


def generate(root, destination, name):
    selected = profile(name)
    output = output_path(root, Path(destination))
    if output.suffix != '.json':
        raise ValueError('JSON registry destination required')
    receipt_path = output.with_name(output.stem + '.receipt.json')
    if any(path.exists() or path.is_symlink() for path in (output, receipt_path)):
        raise ValueError('fresh registry and source receipt required')
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'profile': name, 'original_filename': selected['filename'],
        'receipt': receipt_path.relative_to(root).as_posix(),
        'scope': SCOPE}
    try:
        producers = producer_inputs(root)
        receipt['producer_inputs'] = producers
        _, body, provenance = population(root, name)
        receipt['source'] = provenance
        with output.open('xb') as stream:
            stream.write(body)
        receipt['result'] = {'path': output.relative_to(root).as_posix(), **pin(body)}
        if producer_inputs(root) != producers:
            raise ValueError('expected-registry producers changed during generation')
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2, sort_keys=True)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profile', choices=sorted(PROFILES))
    parser.add_argument('output', metavar='target/FRESH/expected.json')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(generate(ROOT, args.output, args.profile), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'expected-registry source generation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
