"""DOC0307: seal the original adjacent scopes on the committed caller repair.

All old custody is read-only. Reconsumption is a source/raw check of completed
gates, not another execution. A replay requires its own namespace and task.
"""
from pathlib import Path
import argparse
import ast
import hashlib
import json
import runpy
import subprocess
import sys

import adjudication_history_source as archive_history

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ARCHIVE = 'target/peer_adjud_r0759_confirmation/archive-source/admin_adjudication_retirement_baseline.patch'
OUT = ROOT / 'target/peer_adjud_r0759_confirmation/adjacent'
REPAIR = ROOT / 'target/peer_adjud_r0759/repair'
BASE = 'a60772115f1afa0d672e908bb496a7d088175c52'
PRIOR = '2fe5fa14a27ae1bddad5a7011738f4f52d029841'
REFERENCE = ROOT / 'target/peer_prune_window_r0758/confirmation/reference/candidate'
SUITES = ['node_enrollment', 'node_channel', 'node_replacement', 'retirement',
          'authority', 'authority_transaction', 'command_api', 'command_ordering', 'mcp_write']
ENVIRONMENT = {'RB_DEMO': '0', 'CARGO_BUILD_JOBS': '1', 'CARGO_BUILD_TARGET': None}


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def read(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def repair_evidence():
    """Re-derive retained semantics and raw identities without writing old proof."""
    rust = runpy.run_path(str(ART / 'adjudication_repair_rust.py'))
    bank = read(REPAIR / 'rust/inputs.json')
    rust['verify'](bank)
    rust['custody'](bank)
    final = read(REPAIR / 'final_verified.json')
    assert final['returncode'] == 0
    assert (final['inputs'], final['archives'], final['pg_names'], final['lifetime_rows'],
            final['shared_rows'], final['library_names']) == (521, 22, 94, 4, 3, 298)
    for field, path in {
        'bank': 'rust/inputs.json', 'pg': 'pg_verified.json', 'pg_closed': 'pg_native_closed.json',
        'rust': 'rust/verified.json', 'rust_closed': 'rust/native_closed.json',
        'source': 'source_checks/verified.json', 'controls': 'controls/verified.json',
    }.items():
        assert pin((REPAIR / path).read_bytes()) == final[field], path
        assert read(REPAIR / path).get('returncode', 0) == 0
    for name in ('pg_tool_result.json', 'qualification_tool_result.json', 'pg_close_tool_result.json',
                 'final_tool_result.json', 'rust/tool_result.json', 'rust/qualification_tool_result.json',
                 'rust/close_tool_result.json'):
        tool = read(REPAIR / name)
        assert tool['exit_code'] == 0 and tool['consumed'] is True, name
    pg_bank = read(REPAIR / 'baseline_inputs.json')
    pg = read(REPAIR / 'pg_verified.json')
    result, tool = read(REPAIR / 'result.json'), read(REPAIR / 'pg_tool_result.json')
    raw, outer = ((REPAIR / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    assert result['public_returncode'] == tool['exit_code'] == 0
    assert result['diagnostic_error'] is None and outer.count(raw) == 1
    assert result['raw_commands'] == {'command-1.log': pin(raw)}
    assert pg['raw'] == pin(raw) and pg['outer'] == result['outer'] == pin(outer)
    lifetime = runpy.run_path(str(ART / 'adjudication_readbacks.py'))
    shared = runpy.run_path(str(ART / 'adjudication_shared_readbacks.py'))
    parsed = lifetime['native'](REPAIR / 'command-1.log', pg_bank['expected_suites'][0]['named_results'])
    assert parsed['named_results'] == pg['named_results']
    assert parsed['readbacks'] == pg['lifetime_readbacks'] and len(parsed['readbacks']) == 4
    for row in parsed['readbacks']:
        lifetime['desired'](row)
    rows = shared['readbacks'](raw.decode())
    assert rows == pg['shared_readbacks'] and len(rows) == 3
    for row in rows:
        shared['desired'](row)
    logs = {name: (REPAIR / 'rust' / (name + '.log')).read_bytes() for name, _ in rust['COMMANDS']}
    library = rust['check'](read(REPAIR / 'rust/rust_gates.json'), read(REPAIR / 'rust/tool_result.json'),
                            logs, bank['rust_expected'])
    assert library == read(REPAIR / 'rust/verified.json')['library']
    return dict(returncode=0, focused_pg=94, lifetime_rows=4, shared_rows=3,
                library_passed=294, library_ignored=4, strict_lint=0, fmt=0,
                final=pin((REPAIR / 'final_verified.json').read_bytes()),
                scope='retained native proof reconsumed; no fresh focused or Rust execution')


def verify_bank(bank):
    import adjacent_selection_source as selection
    selection.verify_bank(ROOT, bank)
    for field in ('inputs', 'historical_producers', 'producers', 'protected_custody'):
        for name, expected in bank[field].items():
            path = ROOT / name
            assert not path.is_symlink() and path.is_file(), name
            assert pin(path.read_bytes()) == expected, name
    manifest = read(REFERENCE / 'artifact_manifests.json')
    assert len(manifest['book']) == 1971
    artifact = REFERENCE / 'artifact'
    actual = {p.relative_to(artifact).as_posix() for p in artifact.rglob('*') if p.is_file()}
    assert actual == set(manifest['book'])
    for name, expected in manifest['book'].items():
        path = artifact / name
        assert not path.is_symlink() and pin(path.read_bytes()) == expected, name


def copied_sources():
    """Authenticate scope-only collector/closure edits and exact reader predicates."""
    import adjacent_selection_source as selection
    contracts = selection.source_contracts(ROOT)
    result = []
    for kind in ('run', 'close'):
        old = ART / f'prune_window_confirmation_pg_{kind}.py'
        current = ART / f'adjudication_adjacent_{kind}.py'
        name = old.relative_to(ROOT).as_posix()
        if kind == 'run':
            original = contracts[name]['original']
            assert {key: original[key] for key in ('bytes', 'sha256')} == pin(git('show', BASE + ':' + name))
        else:
            assert old.read_bytes() == git('show', BASE + ':' + name)
        expected = old.read_text().replace('DOC0303', 'DOC0307').replace('checked-prune', 'adjudication')
        expected = expected.replace('target/peer_prune_window_r0758/confirmation/adjacent',
                                    'target/peer_adjud_r0759_confirmation/adjacent')
        assert current.read_text() == expected, kind
        result.append(kind + '_scope_inverse')
    def functions(path):
        source = path.read_text()
        return {node.name: ast.get_source_segment(source, node) for node in ast.parse(source).body
                if isinstance(node, ast.FunctionDef) and node.name in ('pin', 'completed', 'controls')}
    assert functions(ART / 'adjudication_adjacent_verify.py') == functions(ART / 'prune_window_confirmation_pg_verify.py')
    result.append('completed_controls_exact')
    return result


def prepare_full_bank():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists(), 'preserve existing custody; declare a new replay namespace'
    import adjacent_selection_source as selection
    copied = copied_sources()
    carried = repair_evidence()
    old = read(REPAIR / 'rust/inputs.json')
    assert len(old['inputs']) == 521 and len(old['historical_producers']) == 22
    for name, expected in old['inputs'].items():
        assert pin(git('show', BASE + ':' + name)) == expected, name
    regeneration, archive = archive_history.prepare_archive(ROOT, Path(ARCHIVE))
    historical = archive_history.historical_inputs(ROOT, old['historical_producers'], BASE, git, archive)
    selection_source = selection.prepare(ROOT, (OUT.parent / 'adjacent_selection_source.json').relative_to(ROOT))
    rows = selection.plans.verified(ROOT, selection_source['expected_source'])[:len(SUITES)]
    assert [row['suite'] for row in rows] == SUITES
    assert sum(len(row['named_results']) for row in rows) == 220
    assert all(set(row['named_results'].values()) == {'ok'} for row in rows)
    registry_inputs, prior_logs = {}, []
    for row in rows:
        name = 'crates/reasonbraid-server/tests/' + row['suite'] + '.rs'
        data = (ROOT / name).read_bytes()
        assert data == git('show', PRIOR + ':' + name), name
        registry_inputs[name] = pin(data)
        previous = row['previous_raw']
        raw = (ROOT / previous['path']).read_bytes()
        assert pin(raw) == {key: previous[key] for key in ('bytes', 'sha256')}
        prior_logs.append(raw)
    expected = [dict(suite=row['suite'], named_results=row['named_results']) for row in rows]
    verifier = runpy.run_path(str(ART / 'adjudication_adjacent_verify.py'))
    checked = verifier['controls'](expected, prior_logs)
    assert checked['native_named_outcomes'] == 220
    producers = dict(old['producers'])
    producers.update(archive_history.producer_inputs(ROOT, Path(__file__).relative_to(ROOT).as_posix()))
    producers[regeneration['receipt']] = pin((ROOT / regeneration['receipt']).read_bytes())
    producers.update(selection.producer_files(ROOT, selection_source))
    for path in [REFERENCE / 'artifact_manifests.json',
                 *[ART / ('adjudication_adjacent_' + kind + '.py') for kind in ('prepare', 'run', 'verify', 'close')],
                 *[ART / ('prune_window_confirmation_pg_' + kind + '.py') for kind in ('run', 'verify', 'close')]]:
        producers[path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    protected = {}
    custody = ROOT / 'target/peer_adjud_r0759'
    for path in custody.rglob('*'):
        assert not path.is_symlink(), path
        if path.is_file():
            protected[path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
        else:
            assert path.is_dir(), path
    bank = dict(base=BASE, inputs=old['inputs'], historical_producers=historical,
                producers=producers, protected_custody=protected, repair_reconsumed=carried,
                expected_suites=expected, selection_source=selection_source, verification_environment=ENVIRONMENT,
                registry_inputs_unchanged_from=PRIOR, registry_inputs=registry_inputs,
                copied_sources=copied)
    verify_bank(bank)
    (OUT / 'native').mkdir(parents=True)
    (OUT / 'reader_controls.json').write_text(json.dumps(checked, indent=2) + '\n')
    bank['controls'] = pin((OUT / 'reader_controls.json').read_bytes())
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    (OUT / 'native/before_runs.json').write_text(json.dumps(sorted(
        p.name for p in (ROOT / 'target/pg-tests').glob('run-*')), indent=2) + '\n')
    print(json.dumps(dict(returncode=0, inputs=521, historical_archives=22,
                         protected_files=len(protected), reference_files=1971,
                         expected_suites=9, expected_names=220, controls=checked), indent=2))


def source_only(destination):
    return archive_history.source_only(ROOT, destination, Path(__file__).relative_to(ROOT).as_posix())


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--source-only', metavar='target/FRESH/source.json')
    modes.add_argument('--expectations-only', metavar='target/FRESH/selection.json')
    args = parser.parse_args(arguments)
    if args.expectations_only is not None:
        import adjacent_selection_source as selection
        try:
            print(json.dumps(selection.prepare(ROOT, args.expectations_only), sort_keys=True))
            return 0
        except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
            print(f'adjudication adjacent selection refused: {error}', file=sys.stderr)
            return 1
    if args.source_only is None:
        prepare_full_bank()
        return 0
    try:
        print(json.dumps(source_only(args.source_only), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'archive source preparation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
