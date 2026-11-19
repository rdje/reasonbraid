"""Normalize optional blank patch-context markers without changing its payload.

The executed V1 archive/native bank stay preserved. The published V2 follows
the existing archives' blank-context convention and must reproduce identical
candidate bytes through public Git apply/reverse/reapply.
"""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile

import prune_window_archive_source as archive_source

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/original'
ART = 'docs/tasks/artifacts/peer-collab/'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def inverse(original, published, positions, expected):
    assert pin(original) == expected and len(positions) == 2
    before, after = original.splitlines(keepends=True), published.splitlines(keepends=True)
    assert len(before) == len(after)
    restored = list(after)
    for position in positions:
        assert before[position] == b' \n' and after[position] == b'\n'
        restored[position] = b' \n'
    assert b''.join(restored) == original


def producer_inputs():
    return dict(archive_source.producer_inputs(ROOT),
        **{Path(__file__).relative_to(ROOT).as_posix(): pin(Path(__file__).read_bytes())})


def source_images(regeneration):
    reconstruction = archive_source.verified_reconstruction(ROOT, regeneration)
    expected_names = {'before': {archive_source.recipe.MAIN},
                      'after': {archive_source.recipe.MAIN, archive_source.recipe.FIXTURE}}
    images = {}
    for group, names in expected_names.items():
        assert set(reconstruction[group]) == names
        images[group] = {}
        for name, expected in reconstruction[group].items():
            entry = {'path': (Path(reconstruction['work']) / group / name).as_posix(), **expected}
            images[group][name] = archive_source.archive_path(ROOT, entry).read_bytes()
    return images['before'], images['after']


def falsify(original, published, positions, expected):
    faults = []
    for label, old, new, positions_changed in [
        ('executed_bytes', b'?' + original[1:], published, positions),
        ('published_bytes', original, b'?' + published[1:], positions),
        ('missing_context', original, published, positions[:1]),
        ('extra_context', original, published, positions + [0]),
    ]:
        try: inverse(old, new, positions_changed, expected)
        except AssertionError: faults.append(label)
        else: raise AssertionError('missed archive-publication fault ' + label)
    return faults


def publish(work, executed, before, after):
    original_path = archive_source.archive_path(ROOT, executed)
    original = original_path.read_bytes()
    expected = {key: executed[key] for key in ('bytes', 'sha256')}
    lines = original.splitlines(keepends=True)
    positions = [index for index, line in enumerate(lines) if line == b' \n']
    assert positions == [7, 13], 'exact original two context markers required'
    published = b''.join(b'\n' if index in positions else line for index, line in enumerate(lines))
    inverse(original, published, positions, expected)
    faults = falsify(original, published, positions, expected)
    output = archive_source.output_path(ROOT, (work / 'published.patch').relative_to(ROOT))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh published archive required; preserve executed bytes')
    proof = work / 'public_replay'
    if proof.exists() or proof.is_symlink():
        raise ValueError('fresh publication replay directory required')
    with output.open('xb') as stream:
        stream.write(published)
    published_entry = {'path': output.relative_to(ROOT).as_posix(), **pin(published)}
    archive_source.retain(ROOT, (work / 'archive_v1.patch').relative_to(ROOT), original)
    (proof / Path(archive_source.recipe.FIXTURE).parent).mkdir(parents=True)
    for name, body in before.items():
        (proof / name).write_bytes(body)
    operations = []
    for index, flags in enumerate((['--check'], [], ['--reverse', '--check'], ['--reverse'], ['--check'], [])):
        command = ['git', 'apply', *flags, '--directory=' + proof.relative_to(ROOT).as_posix(),
                   published_entry['path']]
        result = subprocess.run(command, cwd=ROOT, env=archive_source.recipe.driver.support.environment(ROOT),
                                capture_output=True, timeout=30)
        prefix = work / ('publication-git-' + str(index))
        for label, body in (('stdout', result.stdout), ('stderr', result.stderr)):
            prefix.with_suffix('.' + label + '.log').write_bytes(body)
        operations.append(dict(command=command, returncode=result.returncode,
                               stdout=result.stdout.decode(), stderr=result.stderr.decode()))
        (work / 'public_git_operations.json').write_text(json.dumps(operations, indent=2) + '\n')
        assert result.returncode == 0, result.stderr
        paths = list(proof.rglob('*'))
        assert not any(path.is_symlink() for path in paths)
        actual = {path.relative_to(proof).as_posix(): path.read_bytes() for path in paths if path.is_file()}
        assert actual == (before if index in (0, 3, 4) else after), 'complete publication replay source changed'
    assert original_path.read_bytes() == original, 'executed archive changed during publication'
    return dict(returncode=0, executed_archive=executed, published_archive=published_entry,
                zero_based_context_positions=positions, removed_bytes=2, candidate_payload_exact=True,
                public_git_operations=operations, copied_faults=faults,
                scope='Exact archive representation and copied source mechanics only; no native runtime result.')


def full_publication():
    bank = json.loads((OUT / 'inputs_qualified.json').read_text())
    actual = json.loads((OUT / 'inputs.json').read_text())
    assert bank['archive'] == actual['archive']
    archive_source.archive_path(ROOT, bank['archive'])
    publication = OUT / 'publication'
    qualified_path = OUT / 'inputs_published.json'
    assert not publication.exists() and not publication.is_symlink(), 'preserve existing publication evidence'
    assert not qualified_path.exists() and not qualified_path.is_symlink(), 'preserve existing publication bank'
    for field in ('original_inputs', 'historical_producers', 'producers'):
        for name, expected in bank[field].items():
            path = ROOT / name
            assert path.is_file() and not path.is_symlink() and pin(path.read_bytes()) == expected, name
    regeneration = json.loads((OUT / 'archive_source_regeneration.json').read_text())
    assert archive_source.materialize(ROOT, Path(bank['archive']['path']), regeneration, 'executed') == bank['archive']
    before, after = source_images(regeneration)
    for name, body in before.items(): assert pin(body) == bank['original_inputs'][name]
    for name, body in after.items(): assert pin(body) == bank['inputs'][name]
    sources = producer_inputs()
    publication.mkdir(mode=0o700)
    report = publish(publication, bank['archive'], before, after)
    assert producer_inputs() == sources
    report.update(producer=pin(Path(__file__).read_bytes()), source_inputs=sources,
                  archive_source=regeneration)
    record = publication / 'verified.json'
    with record.open('x') as stream:
        json.dump(report, stream, indent=2)
        stream.write('\n')
    qualified = json.loads(json.dumps(bank))
    qualified['archive'] = report['published_archive']
    qualified['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
    qualified['publication_record'] = dict(path=record.relative_to(ROOT).as_posix(), **pin(record.read_bytes()))
    with qualified_path.open('x') as stream:
        json.dump(qualified, stream, indent=2)
        stream.write('\n')
    print('Two markers normalized in fresh target output; executed archive/native banks preserved; four faults/six copied Git ops0')


def source_only(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh publication source receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-publication-'))
    receipt = {'qualified': False, 'work': work.relative_to(ROOT).as_posix(),
               'scope': 'Archive publication/source controls only; no old native bank, Rust compilation or PostgreSQL execution.'}
    try:
        sources = producer_inputs()
        receipt['source_inputs'] = sources
        regeneration = archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        receipt['archive_source'] = regeneration
        before, after = source_images(regeneration)
        receipt['publication'] = publish(work, regeneration['archives']['executed'], before, after)
        if producer_inputs() != sources:
            raise ValueError('publication sources changed during verification')
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/publication.json')
    args = parser.parse_args(arguments)
    try:
        if args.source_only is None:
            full_publication()
        else:
            print(json.dumps(source_only(args.source_only), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'archive publication refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
