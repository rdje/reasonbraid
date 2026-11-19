"""Join restored DOC0302 sources, native results, observer inverse and closure."""
import argparse
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

import prune_window_archive_source as archive_source
import prune_window_observer_sources as observer_sources
import prune_window_publish_archive as publisher

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
ART = 'docs/tasks/artifacts/peer-collab/'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def check_publication(published, executed, publication):
    original = archive_source.archive_path(ROOT, executed).read_bytes()
    normalized = archive_source.archive_path(ROOT, published).read_bytes()
    assert published['path'] != executed['path']
    assert publication['returncode'] == 0 and publication['candidate_payload_exact'] is True
    assert publication['executed_archive'] == executed and publication['published_archive'] == published
    assert publication['zero_based_context_positions'] == [7, 13] and publication['removed_bytes'] == 2
    assert len(publication['public_git_operations']) == 6
    assert all(row['returncode'] == 0 for row in publication['public_git_operations'])
    assert publication['copied_faults'] == ['executed_bytes', 'published_bytes', 'missing_context', 'extra_context']
    publisher.inverse(original, normalized, [7, 13], pin(original))


def check_publication_copies(work, executed, inputs):
    backup = dict(executed, path=(work / 'archive_v1.patch').relative_to(ROOT).as_posix())
    archive_source.archive_path(ROOT, backup)
    names = {archive_source.recipe.MAIN, archive_source.recipe.FIXTURE}
    for name in names:
        entry = dict(inputs[name], path=(work / 'public_replay' / name).relative_to(ROOT).as_posix())
        archive_source.archive_path(ROOT, entry)
    paths = list((work / 'public_replay').rglob('*'))
    assert not any(path.is_symlink() for path in paths)
    assert {path.relative_to(work / 'public_replay').as_posix() for path in paths if path.is_file()} == names


def check_observers(receipt, frozen):
    assert receipt['qualified'] is True and receipt['reader_state_prefix_exact'] is True
    for field in ('unit', 'revision', 'authored_sources'):
        assert receipt[field] == frozen[field], field
    assert receipt['producer_inputs'] == observer_sources.producer_inputs(ROOT, ART + Path(__file__).name)
    assert receipt['transformation_literals'] == {name: pin(value.encode()) for name, value in frozen['transforms'].items()}
    assert receipt['copied_faults'] == ['reader_frame', 'checkpoint_bank', 'duplicate_literal', 'nontext_literal', 'authored_source_pin']
    assert set(receipt['observers']) == {'v1', 'v2'}
    for version in ('v1', 'v2'):
        assert set(receipt['observers'][version]) == set(frozen[version])
        for name, body in frozen[version].items():
            assert archive_source.archive_path(ROOT, receipt['observers'][version][name]).read_bytes() == body


def check_frozen_inverse(actual, frozen):
    for name, body in frozen['v1'].items():
        assert pin(body) == actual['producers'][name], name
        entry = dict(pin(body), path=(OUT / 'observer_revision' / Path(name).name).relative_to(ROOT).as_posix())
        assert archive_source.archive_path(ROOT, entry).read_bytes() == body


def producer_inputs():
    names = set(archive_source.SOURCE_FILES) | set(observer_sources.SOURCE_FILES)
    names.update((ART + Path(__file__).name, ART + 'prune_window_publish_archive.py'))
    return {name: pin((ROOT / name).read_bytes()) for name in sorted(names)}


def source_only(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh final source preflight receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-final-source-'))
    receipt = {'qualified': False, 'native_final_join': False, 'work': work.relative_to(ROOT).as_posix(),
               'scope': 'Source/publication preflight only; no native bank, raw output, runtime outcome or closure qualification.'}
    try:
        sources = producer_inputs()
        receipt['producer_inputs'] = sources
        publication = publisher.source_only((work / 'publication.json').relative_to(ROOT))
        receipt['publication'] = publication
        observers = observer_sources.generate(ROOT, (work / 'observers.json').relative_to(ROOT), ART + Path(__file__).name)
        receipt['frozen_observers'] = observers
        assert publication['qualified'] is True and publication['source_inputs'] == publisher.producer_inputs()
        reconstruction = archive_source.verified_reconstruction(ROOT, publication['archive_source'])
        report = publication['publication']
        assert report['executed_archive'] == publication['archive_source']['archives']['executed']
        assert pin(archive_source.archive_path(ROOT, report['published_archive']).read_bytes()) == reconstruction['published_patch']
        check_publication(report['published_archive'], report['executed_archive'], report)
        check_publication_copies(ROOT / publication['work'], report['executed_archive'], reconstruction['after'])
        check_observers(observers, observer_sources.load(ROOT))
        if producer_inputs() != sources:
            raise ValueError('final preflight producers changed')
        receipt['qualified'] = True
    except (OSError, ValueError, SyntaxError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def check(bank, actual, restored, closed, revision):
    assert len(bank['original_inputs']) == restored['original_inputs'] == 519
    assert len(bank['inputs']) == 520 and len(bank['historical_producers']) == 20
    assert restored['temporary_module_absent'] is True
    assert not (ROOT / 'crates/reasonbraid-server/tests/support/prune_window.rs').exists()
    for field in ('original_inputs', 'producers', 'historical_producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    archive_source.archive_path(ROOT, bank['archive'])
    for field in ('inputs', 'original_inputs', 'historical_producers'):
        assert bank[field] == actual[field]
    publication_path = archive_source.archive_path(ROOT, bank['publication_record'])
    publication = json.loads(publication_path.read_text())
    check_publication(bank['archive'], actual['archive'], publication)
    check_publication_copies(publication_path.parent, actual['archive'], bank['inputs'])
    assert closed['returncode'] == 0 and not closed['remaining']
    assert closed['sampled_identities_absent'] > 0
    assert closed['own_ps_visible'] is True and closed['known_repo_file_visible'] is True
    assert closed['port_connect_ex'] == 61
    receipt = closed['retained_stopped_receipt']
    assert receipt['state'] == 'stopped' and receipt['command_exit'] == 101
    assert receipt['workspace'] == closed['cluster']
    assert (ROOT / closed['cluster']).is_dir()
    assert not (ROOT / closed['cluster'] / 'data/postmaster.pid').exists()
    for key in ('old_native_refused', 'new_native_accepted', 'unchanged_state_predicates',
                'all_seven_states_pass_both_readers'):
        assert revision[key] is True, key
    assert revision['actual_bank'] == pin((OUT / 'inputs.json').read_bytes())
    assert revision['qualified_bank'] == pin((OUT / 'inputs_qualified.json').read_bytes())


def legacy_main():
    import prune_window_original_expectations as expectations
    if not OUT.is_dir():
        raise ValueError('existing native custody required')
    output = archive_source.output_path(ROOT, (OUT / 'final_verified.json').relative_to(ROOT))
    if output.exists() or output.is_symlink():
        raise ValueError('preserve existing final evidence')
    bank = json.loads((OUT / 'inputs_published.json').read_text())
    expected = expectations.verify_bank(ROOT, bank)
    actual = json.loads((OUT / 'inputs.json').read_text())
    restored = json.loads((OUT / 'restored.json').read_text())
    closed = json.loads((OUT / 'native_closed.json').read_text())
    revision = json.loads((OUT / 'observer_revision_verified.json').read_text())
    check(bank, actual, restored, closed, revision)
    assert not subprocess.check_output(['git', 'diff', '--', 'crates', 'migrations'], cwd=ROOT)
    frozen = observer_sources.load(ROOT)
    assert (ROOT / observer_sources.READER).read_bytes() == frozen['v2'][observer_sources.READER], 'exact frozen V2 reader required'
    reader = runpy.run_path(str(ROOT / observer_sources.READER))
    result = json.loads((OUT / 'result.json').read_text())
    tool = json.loads((OUT / 'driver_tool_result.json').read_text())
    assert tool['consumed'] is True
    raw, outer = ((OUT / name).read_bytes() for name in ('command-1.log', 'pg.log'))
    parsed = reader['completed'](result, tool, raw, outer, expected)
    saved = json.loads((OUT / 'verified.json').read_text())
    assert saved['returncode'] == 0 and saved['raw'] == pin(raw) and saved['outer'] == pin(outer)
    assert saved['named_results'] == parsed['named_results'] and len(saved['copied_faults']) == 15
    replay = json.loads((OUT / 'public_replay.json').read_text())
    assert len(replay) == 6 and len(restored['operations']) == 2
    assert all(row['returncode'] == 0 for row in replay + restored['operations'])
    check_frozen_inverse(actual, frozen)
    faults = []
    for label in ('source', 'module_absence', 'restored_count', 'socket', 'visibility', 'observer_inverse'):
        changed_bank, changed_restore, changed_close, changed_revision = map(deepcopy, (bank, restored, closed, revision))
        if label == 'source': changed_bank['original_inputs']['Cargo.lock']['sha256'] = '0' * 64
        elif label == 'module_absence': changed_restore['temporary_module_absent'] = False
        elif label == 'restored_count': changed_restore['original_inputs'] -= 1
        elif label == 'socket': changed_close['port_connect_ex'] = 0
        elif label == 'visibility': changed_close['known_repo_file_visible'] = False
        else: changed_revision['old_native_refused'] = False
        try: check(changed_bank, actual, changed_restore, changed_close, changed_revision)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed final-join fault ' + label)
    report = dict(returncode=0, original_inputs=519, candidate_inputs=520, historical_archives=20,
                  summary=parsed['summary'], exact_prior_names=12, window_states=7, healthy_recoveries=7,
                  raw=pin(raw), outer=pin(outer), reader_faults=saved['copied_faults'], final_faults=faults,
                  sampled_identities_absent=closed['sampled_identities_absent'], public_git_operations=14,
                  executed_archive_operations=8, published_archive_operations=6,
                  observer_v1_reconstructed_from_tracked_inverse=True,
                  producer=pin(Path(__file__).read_bytes()),
                  inputs={name: pin((OUT / name).read_bytes()) for name in (
                      'inputs.json', 'inputs_qualified.json', 'inputs_published.json', 'result.json',
                      'driver_tool_result.json', 'observer_revision_verified.json', 'verified.json',
                      'native_closed.json', 'restored.json', 'public_replay.json', 'publication/verified.json')})
    with output.open('x') as stream:
        json.dump(report, stream, indent=2)
        stream.write('\n')
    print(json.dumps(report, indent=2))


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/preflight.json')
    args = parser.parse_args(arguments)
    try:
        if args.source_only is None:
            legacy_main()
        else:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
    except (OSError, ValueError, SyntaxError, AssertionError, subprocess.SubprocessError) as error:
        print(f'final source/native join refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
