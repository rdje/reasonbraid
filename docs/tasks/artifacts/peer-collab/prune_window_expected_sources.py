"""Regenerate R0758 expectations from authored sources and authenticated prior raw.

The library profile requires its declared retained native input. Neither profile
establishes a new Rust test result or substitutes for the full historical seal.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

import expected_registry_sources as registry
import prune_window_repair_readbacks as reader
from prune_baseline_projection import body

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
SOURCE_FILES = (*registry.SOURCE_FILES, ART + 'prune_window_expected_sources.py',
                ART + 'prune_window_repair_readbacks.py', ART + 'prune_window_repair_prepare.py',
                ART + 'prune_window_archive_source.py', ART + 'prune_window_checkpoint.py')
UNIT = 'REASONBRAID-REPAIR-0758'
RANGE_SOURCE = 'crates/reasonbraid-server/src/authority/node_admin.rs'
RANGE_UNIT = 'authority::node_admin::prune_window_tests::cutoff_checks_ranges_and_preserves_the_finite_timestamp_edges'
ADDED_WINDOW_CASES = ('prune_window::h_supported_bc_window', 'prune_window::i_store_boundary_codec')
PRIOR_NATIVE = {'path': 'target/peer_plain_replay_r0753/repair/library.log', 'bytes': 24667,
    'sha256': 'afe7d23f1ab350e0ba5cd3576a6db238d6ccdc74a69efbd031e0ae8cee395af6'}
PROFILES = {
    'pg': {'filename': 'prune_window_repair_expected.json', 'bytes': 10520,
        'sha256': 'b4f9e66a9f4ed5d5bf527e5e0d4f115d85a07efcfe676ae7ca318d4018fd6b85',
        'scope': 'Authored source membership and all-pass rules only; no native input, compilation, test listing or runtime qualification.'},
    'library': {'filename': 'prune_window_repair_library_expected.json', 'bytes': 24668,
        'sha256': '03edf9a9fd0f9c6ca378bf884a3b41fe15f5e1873143f7839632dd806067e747',
        'scope': 'Authenticated retained297-name population plus authored range-edge pass rule; no new compilation, test listing or runtime qualification.'},
}


def profile(name):
    if type(name) is not str or name not in PROFILES:
        raise ValueError('reviewed prune-window expectation profile required')
    return PROFILES[name]


def producer_inputs(root):
    return {name: registry.pin((root / name).read_bytes()) for name in SOURCE_FILES}


def range_unit(source):
    code = registry.mask(source)
    if len(re.findall(r'#\[cfg\(test\)\]\s*mod prune_window_tests\s*\{', code)) != 1:
        raise ValueError('one declared range-edge test module required')
    module = body(source, 'mod prune_window_tests').encode()
    tests = registry.enumerate_tests(lambda _: module, set(), RANGE_SOURCE,
        prefix='authority::node_admin::prune_window_tests::')
    if tests != {RANGE_UNIT: 'ok'}:
        raise ValueError('exact authored range-edge test required')


def library_population(raw):
    """Parse retained framing after the caller authenticates the complete raw pin."""
    rows = re.findall(rb'^test (\S+) \.\.\. (ok|FAILED|ignored)(?:,.*)?$', raw, re.M)
    if len(rows) != len(dict(rows)) or len(rows) != 297:
        raise ValueError('exact297 unique retained library outcomes required')
    values = {name.decode(): result.decode() for name, result in rows}
    if RANGE_UNIT in values:
        raise ValueError('new range-edge unit must be absent from the prior corpus')
    parsed = reader.native(raw, values)
    if parsed['summary'] != ['ok', '293', '0', '4', '0', '0']:
        raise ValueError('retained library293 passes/four ignores required')
    values[RANGE_UNIT] = 'ok'
    return {'named_results': values, 'new_unit': RANGE_UNIT, 'prior_native': dict(PRIOR_NATIVE)}


def population(root, name):
    selected = profile(name)
    revision = registry.resolve(root, UNIT)
    view = registry.GitSources(root, revision)
    sources = {}
    def read(path):
        raw = view.read(registry.source_path(path))
        sources[path] = registry.pin(raw)
        return raw
    provenance = {'authored_unit': UNIT, 'revision': revision, 'files': sources}
    retained = {}
    if name == 'pg':
        original, _, original_source = registry.population(root, 'window-original')
        inbox = {case: 'ok' for case in original}
        inbox.update({case: 'ok' for case in ADDED_WINDOW_CASES})
        current = registry.enumerate_tests(read, view.paths, 'crates/reasonbraid-server/tests/node_inbox.rs')
        work = registry.enumerate_tests(read, view.paths, 'crates/reasonbraid-server/tests/node_work.rs')
        effects, _, effects_source = registry.population(root, 'prune-repaired')
        if current != inbox or [len(inbox), len(work), len(effects)] != [21, 28, 87]:
            raise ValueError('complete authored21/28/87 PG populations required')
        values = [{'suite': suite, 'named_results': cases} for suite, cases in (
            ('node_inbox', inbox), ('node_work', dict(sorted(work.items()))), ('administrative_effects', effects))]
        provenance.update(original_window=original_source, prior_effects=effects_source,
                          added_window_cases=list(ADDED_WINDOW_CASES))
    else:
        range_unit(read(RANGE_SOURCE).decode())
        raw_path = registry.checked_output(root, PRIOR_NATIVE)
        raw = raw_path.read_bytes()
        if registry.pin(raw) != {key: PRIOR_NATIVE[key] for key in ('bytes', 'sha256')}:
            raise ValueError('retained library input changed during read')
        values = library_population(raw)
        retained = {'prior_library': dict(PRIOR_NATIVE)}
        provenance['required_new_unit'] = RANGE_UNIT
    encoded = (json.dumps(values, indent=2) + '\n').encode()
    if registry.pin(encoded) != {key: selected[key] for key in ('bytes', 'sha256')}:
        raise ValueError('complete original prune-window expectation identity required')
    return values, encoded, provenance, retained


def verified(root, receipt, name):
    selected = profile(name)
    required = {'format_version', 'qualified', 'native_qualification', 'profile', 'original_filename',
                'receipt', 'scope', 'producer_inputs', 'source', 'retained_inputs', 'result'}
    if (type(receipt) is not dict or set(receipt) != required
            or type(receipt.get('format_version')) is not int or receipt['format_version'] != 1
            or receipt.get('qualified') is not True or receipt.get('native_qualification') is not False
            or receipt.get('profile') != name or receipt.get('original_filename') != selected['filename']
            or receipt.get('scope') != selected['scope']):
        raise ValueError('qualified prune-window expectation receipt required')
    if receipt['producer_inputs'] != producer_inputs(root):
        raise ValueError('prune-window expectation producers changed')
    values, encoded, sources, retained = population(root, name)
    if receipt['source'] != sources or receipt['retained_inputs'] != retained:
        raise ValueError('prune-window expectation source/native-input provenance changed')
    output = registry.checked_output(root, receipt['result'])
    if output.read_bytes() != encoded:
        raise ValueError('prune-window expectation differs from its source/input rules')
    paired = output.with_name(output.stem + '.receipt.json').relative_to(root).as_posix()
    if receipt['receipt'] != paired:
        raise ValueError('paired prune-window expectation receipt required')
    body = (json.dumps(receipt, indent=2, sort_keys=True) + '\n').encode()
    registry.checked_output(root, {'path': paired, **registry.pin(body)})
    return values


def generate(root, destination, name):
    selected = profile(name)
    output = registry.output_path(root, Path(destination))
    if output.suffix != '.json':
        raise ValueError('JSON expectation destination required')
    paired = output.with_name(output.stem + '.receipt.json')
    if any(path.exists() or path.is_symlink() for path in (output, paired)):
        raise ValueError('fresh expectation data and receipt required')
    receipt = {'format_version': 1, 'qualified': False, 'native_qualification': False,
        'profile': name, 'original_filename': selected['filename'],
        'receipt': paired.relative_to(root).as_posix(), 'scope': selected['scope']}
    try:
        producers = producer_inputs(root)
        receipt['producer_inputs'] = producers
        _, encoded, sources, retained = population(root, name)
        receipt.update(source=sources, retained_inputs=retained)
        with output.open('xb') as stream:
            stream.write(encoded)
        receipt['result'] = {'path': output.relative_to(root).as_posix(), **registry.pin(encoded)}
        if producer_inputs(root) != producers:
            raise ValueError('prune-window expectation producers changed during generation')
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with paired.open('x') as stream:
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
        print(f'prune-window expectation generation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
