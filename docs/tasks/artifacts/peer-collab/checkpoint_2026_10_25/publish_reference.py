"""Compose this updated book with the unchanged DOC0309 API; no fresh rustdoc.

Owner: PEER-COLLAB.4.3.2.2.2.3.38.1. This is a checkpoint-specific composition,
not a new public build command. Old checkpoint mains and banks are immutable.
"""
from pathlib import Path
import hashlib
import json
import os
import runpy
import shutil
import stat
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/checkpoint_currency_2026-10-25/publication'
OLD = ROOT / 'target/peer_adjud_reference_doc0308_replay'
sys.path.insert(0, str(ROOT / 'scripts'))
import rustdoc_reference as helper


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def main():
    assert not OUT.exists(), 'preserve previous publication custody'
    # Load only parameterized readers, never their frozen-checkpoint main.
    reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'),
                            run_name='disk_publication_reader')
    manifest, navigation = reader['manifest'], reader['navigation']
    bank_bytes = (OLD / 'inputs.json').read_bytes()
    bank = json.loads(bank_bytes)
    protected = json.loads((ROOT / 'target/disk_review_2026-10-25/protected_after.json').read_text())['protected']['entries']
    assert pin(bank_bytes)['sha256'] == protected['target/peer_adjud_reference_doc0308_replay/inputs.json']['sha256']

    def sources(inputs):
        assert len(inputs) == 521
        for name, expected in inputs.items():
            assert pin((ROOT / name).read_bytes()) == expected, name

    sources(bank['code_inputs'])
    archive = OLD / 'artifact/api'
    helper.checked_tree(ROOT, archive.relative_to(ROOT))
    api = manifest(archive)
    assert len(api) == 1891
    for name, data in api.items():
        row = protected[(archive / name).relative_to(ROOT).as_posix()]
        assert pin(data) == {key: row[key] for key in ('bytes', 'sha256')}
    roots = [row['target'] + '/index.html' for row in bank['libraries']]
    assert len(roots) == 9 and all(name in api for name in roots)
    book, _ = helper.checked_tree(ROOT, Path('docs/book/book'))
    before = manifest(book)
    standalone = {name.removeprefix('api/'): data for name, data in before.items() if name.startswith('api/')}
    assert standalone == {'index.html': (ROOT / 'docs/book/src/api/index.html').read_bytes(),
                          'reasonbraid-api-owner.txt': b'reasonbraid-api-publication-v1\n'}
    proposed = {name: data for name, data in before.items() if not name.startswith('api/')}
    proposed.update({'api/' + name: data for name, data in api.items()})

    def check(files):
        assert {name.removeprefix('api/'): data for name, data in files.items() if name.startswith('api/')} == api
        count, bad, schemes = navigation(files)
        assert not bad, bad[:10]
        return count, schemes

    count, schemes = check(proposed)
    faults = []
    for label in ('missing_api', 'changed_api', 'escaping_book_link'):
        changed = dict(proposed)
        if label == 'missing_api':
            del changed['api/' + roots[0]]
        elif label == 'changed_api':
            changed['api/' + roots[0]] += b'changed'
        else:
            changed['annex-building.html'] += b'<a href="../../absent.html">fault</a>'
        try:
            check(changed)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed publication fault: ' + label)
    wrong_sources = dict(bank['code_inputs'])
    first = next(iter(wrong_sources))
    wrong_sources[first] = dict(bytes=0, sha256='wrong')
    try:
        sources(wrong_sources)
    except AssertionError:
        faults.append('source_bank')
    else:
        raise AssertionError('source pin fault missed')

    cache = ROOT / 'target/api-reference-build'
    helper.inspect(cache, ROOT.stat().st_dev, True)
    assert (cache / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    lock = cache / '.xtask-api.lock'
    descriptor = os.open(lock, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    held = os.fstat(descriptor)
    os.write(descriptor, f'{os.getpid()}\n'.encode())
    os.fsync(descriptor)
    steps = []
    try:
        assert manifest(book) == before and manifest(archive) == api
        OUT.mkdir()
        shutil.copytree(book, OUT / 'before')
        (OUT / 'inputs.json').write_text(json.dumps(dict(
            source_bank=pin(bank_bytes), code_inputs=bank['code_inputs'],
            api={name: pin(data) for name, data in api.items()},
            book_before={name: pin(data) for name, data in before.items()},
            producers={str(path.relative_to(ROOT)): pin(path.read_bytes()) for path in (
                Path(__file__), ROOT / 'scripts/rustdoc_reference.py',
                ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py')}), indent=2) + '\n')
        destination_api = book / 'api'
        for name, data in api.items():
            if name in ('index.html', 'reasonbraid-api-owner.txt'):
                continue
            destination = destination_api / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            with destination.open('xb') as output:
                os.fchmod(output.fileno(), 0o600)
                output.write(data)
        helper.checked_tree(ROOT, Path('docs/book/book'))

        def targets(label):
            command = [sys.executable, '-B', 'scripts/project_env.py', sys.executable, '-B',
                       'scripts/rustdoc_reference.py', '--check-book']
            with (OUT / (label + '.log')).open('xb') as log:
                result = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
            steps.append(dict(label=label, command=command, returncode=result.returncode))
            (OUT / 'steps.json').write_text(json.dumps(steps, indent=2) + '\n')
            assert result.returncode == 0

        targets('before_index')
        temporary = destination_api / '.reasonbraid-linked-index.tmp'
        with temporary.open('xb') as output:
            os.fchmod(output.fileno(), 0o600)
            output.write(api['index.html'])
            output.flush()
            os.fsync(output.fileno())
        os.replace(temporary, destination_api / 'index.html')
        targets('after_index')
        final = manifest(book)
        assert final == proposed and manifest(archive) == api
        sources(bank['code_inputs'])
        final_count, final_schemes = check(final)
        assert final_count == count and final_schemes == schemes
        shutil.copytree(book, OUT / 'artifact')
        assert manifest(OUT / 'artifact') == final
        (OUT / 'artifact_manifest.json').write_text(json.dumps({name: pin(data) for name, data in final.items()}, indent=2) + '\n')
        report = dict(returncode=0, book_files=len(final), api_files=len(api), library_roots=len(roots),
                      local_reference_occurrences=count, missing_local_targets=0,
                      copied_faults=faults, runtime_inputs_exact=521,
                      all_api_bytes_unchanged=True, archived_api_unchanged=True,
                      steps=steps, scope='new current-book composition with unchanged DOC0309 API; no fresh rustdoc/browser/remote execution')
        (OUT / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
        print(json.dumps(report, indent=2))
    finally:
        current = lock.lstat()
        assert stat.S_ISREG(current.st_mode) and (current.st_dev, current.st_ino) == (held.st_dev, held.st_ino)
        os.close(descriptor)
        lock.unlink()


if __name__ == '__main__':
    main()
