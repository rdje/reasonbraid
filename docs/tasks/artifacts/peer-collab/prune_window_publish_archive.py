"""Normalize optional blank patch-context markers without changing its payload.

The executed V1 archive/native bank stay preserved. The published V2 follows
the existing archives' blank-context convention and must reproduce identical
candidate bytes through public Git apply/reverse/reapply.
"""
from pathlib import Path
import hashlib
import json
import subprocess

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


def main():
    bank = json.loads((OUT / 'inputs_qualified.json').read_text())
    actual = json.loads((OUT / 'inputs.json').read_text())
    archive = ROOT / bank['archive']['path']
    original = archive.read_bytes()
    expected = {key: actual['archive'][key] for key in ('bytes', 'sha256')}
    assert pin(original) == expected
    publication = OUT / 'publication'
    assert not publication.exists(), 'preserve existing publication evidence'
    publication.mkdir()
    (publication / 'archive_v1.patch').write_bytes(original)
    preflight = subprocess.run(['git', 'diff', '--cached', '--check'], cwd=ROOT, capture_output=True)
    assert preflight.returncode == 2
    (publication / 'preflight_whitespace.log').write_bytes(preflight.stdout + preflight.stderr)
    lines = original.splitlines(keepends=True)
    positions = [index for index, line in enumerate(lines) if line == b' \n']
    assert positions == [7, 13]
    published = b''.join(b'\n' if index in positions else line for index, line in enumerate(lines))
    inverse(original, published, positions, expected)
    archive.write_bytes(published)
    proof = publication / 'public_replay'
    test = 'crates/reasonbraid-server/tests/node_inbox.rs'
    module = 'crates/reasonbraid-server/tests/support/prune_window.rs'
    (proof / Path(module).parent).mkdir(parents=True)
    (proof / test).write_bytes(subprocess.check_output(['git', 'show', bank['base'] + ':' + test], cwd=ROOT))
    operations = []
    for args in [('apply', '--check'), ('apply',), ('apply', '--reverse', '--check'),
                 ('apply', '--reverse'), ('apply', '--check'), ('apply',)]:
        command = ['git', *args, '--directory=' + proof.relative_to(ROOT).as_posix(), bank['archive']['path']]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        operations.append(dict(command=command, returncode=result.returncode, stdout=result.stdout, stderr=result.stderr))
        assert result.returncode == 0, result.stderr
        if args == ('apply',):
            for name in (test, module): assert pin((proof / name).read_bytes()) == bank['inputs'][name]
        elif args == ('apply', '--reverse'):
            assert pin((proof / test).read_bytes()) == bank['original_inputs'][test]
            assert not (proof / module).exists()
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
    report = dict(returncode=0, executed_archive=actual['archive'], published_archive=dict(path=bank['archive']['path'], **pin(published)),
                  zero_based_context_positions=positions, removed_bytes=2, candidate_payload_exact=True,
                  public_git_operations=operations, copied_faults=faults, producer=pin(Path(__file__).read_bytes()))
    record = publication / 'verified.json'
    record.write_text(json.dumps(report, indent=2) + '\n')
    qualified = json.loads(json.dumps(bank))
    qualified['archive'] = report['published_archive']
    qualified['producers'][ART + Path(__file__).name] = pin(Path(__file__).read_bytes())
    qualified['publication_record'] = dict(path=record.relative_to(ROOT).as_posix(), **pin(record.read_bytes()))
    (OUT / 'inputs_published.json').write_text(json.dumps(qualified, indent=2) + '\n')
    print('Two optional blank markers normalized; executed archive inverse/four faults/six public replay ops0; candidate payload exact')


if __name__ == '__main__':
    main()
