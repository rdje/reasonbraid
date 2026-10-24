"""Owned qualification-note refresh, not an additional public docs build command.

Requires the actual frozen-source artifact already qualified and archived.
"""
from pathlib import Path
import hashlib, json, os, runpy, shutil, stat, subprocess, sys
ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/dev_tooling/docs_confirmation'
OUT = BASE / 'narrative_refresh'
sys.path.insert(0, str(ROOT / 'scripts'))
import rustdoc_reference as helper
reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'), run_name='refresh_reader')
manifest = reader['manifest']
navigation = reader['navigation']
identity = reader['identity']
assert json.loads((BASE / 'project_run/independent_verified.json').read_text())['returncode'] == 0
OUT.mkdir()
archive = BASE / 'project_run/artifact'
expected_api = manifest(archive / 'api')
assert manifest(ROOT / 'docs/book/book') == manifest(archive)
source_bank = json.loads((BASE / 'candidate_inputs.json').read_text())['files']
publication_bank = json.loads((BASE / 'publication_inputs.json').read_text())
for name, saved in (source_bank | publication_bank).items():
    assert identity((ROOT / name).read_bytes()) == saved, name
cache = ROOT / 'target/api-reference-build'
device = ROOT.stat().st_dev
for name in ('target', 'target/api-reference-build'):
    path = ROOT / name
    helper.inspect(path, device, True)
    assert not os.path.lexists(path / '.git')
helper.inspect(cache / '.reasonbraid-rustdoc', device)
assert (cache / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
lock = cache / '.xtask-api.lock'
descriptor = os.open(lock, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 384)
held = os.fstat(descriptor)
os.write(descriptor, f'{os.getpid()}\n'.encode())
os.fsync(descriptor)
steps = []

def run(name, command):
    with (OUT / (name + '.log')).open('wb') as log:
        r = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
    steps.append(dict(name=name, command=command, returncode=r.returncode))
    (OUT / 'steps.json').write_text(json.dumps(steps, indent=2) + '\n')
    assert r.returncode == 0, (name, r.returncode)
try:
    helper.checked_tree(ROOT, Path('docs/book/src'))
    path = ROOT / 'docs/book/src/annex-building.md'
    helper.inspect(path, device)
    before = path.read_bytes()
    (OUT / 'annex_before.md').write_bytes(before)
    old = 'Compilation and complete API asset copying have passed for the current\nnine-library workspace. Repository citations use inline paths, and the source\nlink gate rejects targets outside the book. The rendered-reference gate also\nchecks local `href` and `src` file targets before publishing either API index.\nA fresh complete-project confirmation and CI artifact integration remain owned\nby `docs/tasks/DEV-TOOLING.md`. The retained failing baseline and repair evidence\nare described in `docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md`.'
    new = "The complete default-feature reference for the workspace libraries has passed\nthe combined builder and an independent check of every published file and local\n`href`/`src` file target. Repository citations use inline paths,\nand the source link gate rejects targets outside the book. The rendered-reference\ngate checks local file targets before publishing either API index.\nCI artifact integration is tracked in `docs/tasks/DEV-TOOLING.md`. The retained\nfailing baseline, repairs and successful confirmation are described in\n`docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md`.\n\nKeep files from a single build together. Rustdoc's shared search files and\nhelper-page metadata can vary between equivalent builds; their resource\nreferences belong to that build."
    text = before.decode()
    assert text.count(old) == 1
    updated = text.replace(old, new)
    assert updated.replace(new, old).encode() == before
    path.write_bytes(updated.encode())
    (OUT / 'annex_after.md').write_bytes(updated.encode())
    run('derive', ['python3', '-B', 'scripts/project_env.py', 'python3', '-B', 'scripts/build_book_pages.py'])
    helper.checked_tree(ROOT, Path('docs/book/book'))
    run('book', ['make', 'book'])
    book, files = helper.checked_tree(ROOT, Path('docs/book/book'))
    api = book / 'api'
    assert manifest(api) == {'index.html': (ROOT / 'docs/book/src/api/index.html').read_bytes(), 'reasonbraid-api-owner.txt': b'reasonbraid-api-publication-v1\n'}
    helper.checked_tree(ROOT, archive.relative_to(ROOT) / 'api')
    for name, data in expected_api.items():
        if name in ('index.html', 'reasonbraid-api-owner.txt'):
            continue
        destination = api / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        with destination.open('xb') as output:
            os.fchmod(output.fileno(), 384)
            output.write(data)
    helper.checked_tree(ROOT, Path('docs/book/book'))
    run('targets_before_index', ['python3', '-B', 'scripts/project_env.py', 'python3', '-B', 'scripts/rustdoc_reference.py', '--check-book'])
    temporary = api / '.reasonbraid-linked-index.tmp'
    with temporary.open('xb') as output:
        os.fchmod(output.fileno(), 384)
        output.write(expected_api['index.html'])
        output.flush()
        os.fsync(output.fileno())
    os.replace(temporary, api / 'index.html')
    run('targets_after_index', ['python3', '-B', 'scripts/project_env.py', 'python3', '-B', 'scripts/rustdoc_reference.py', '--check-book'])
    final = manifest(book)
    assert manifest(api) == expected_api
    count, bad, schemes = navigation(final)
    assert not bad, bad[:10]
    original = manifest(archive)
    delta = OUT / 'artifact_delta'
    delta.mkdir()
    for name, data in final.items():
        if original.get(name) != data:
            destination = delta / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
    reconstructed = {name: (delta / name).read_bytes() if (delta / name).is_file() else original[name] for name in final}
    assert reconstructed == final
    current_publication = {name: identity((ROOT / name).read_bytes()) for name in publication_bank}
    for name, saved in source_bank.items():
        assert identity((ROOT / name).read_bytes()) == saved, name
    changed_inputs = [name for name in publication_bank if current_publication[name] != publication_bank[name]]
    assert set(changed_inputs) <= {'docs/book/src/annex-building.md', 'docs/book/src/contents.md', 'docs/book/src/book-index.md'}
    (OUT / 'publication_inputs_final.json').write_text(json.dumps(current_publication, indent=2) + '\n')
    (OUT / 'artifact_manifest.json').write_text(json.dumps({name: identity(data) for name, data in final.items()}, indent=2) + '\n')
    result = dict(returncode=0, scope='one-off qualification narrative refresh; original actual builder evidence stays frozen', book_files=len(final), api_files=len(expected_api), local_reference_occurrences=count, missing_or_invalid_local_targets=0, all_api_bytes_unchanged=True, annex_inverse_exact=True, changed_publication_inputs=changed_inputs, artifact_delta_files=sum((1 for p in delta.rglob('*') if p.is_file())), final_reconstructs_exactly=True, steps=steps)
    (OUT / 'verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))
finally:
    current = lock.lstat()
    assert stat.S_ISREG(current.st_mode) and (current.st_dev, current.st_ino) == (held.st_dev, held.st_ino), 'lock replaced; preserve successor'
    os.close(descriptor)
    lock.unlink()
