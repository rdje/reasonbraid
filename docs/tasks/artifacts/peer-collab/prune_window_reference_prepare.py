"""DOC0304: bind code/publication inputs and retain prior generated artifacts."""
from pathlib import Path
import hashlib
import json
import os
import runpy
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
BASE = '72eb5d988799833224bc2cee680a53617327d7aa'
NOTE = '''The Rust reference follows exported library visibility. Internal prune DTOs
`PruneInboxRequest` and `PruneInboxResponse`, and the internal `PruneResult`,
have no item pages in this default build. Their implementation comments remain
readable in the generated source pages. For HTTP retention fields, use the
book's [retention-window contract](authority.md#prunes-retention-window-limits):
`min_age_seconds` covers the supported window, `deleted_delivered` is the
legacy name for acknowledged rows removed, and `cutoff_at` can contain a signed
BC year. For example, a supported `min_age_seconds: 100000000000` uses a BC
cutoff rather than an arbitrary retention cap. The Rust library reference
does not replace the HTTP wire contract or make these internal types a public SDK.

'''


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def main():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists(), 'preserve existing reference custody'
    checker = runpy.run_path(str(ROOT / ART / 'prune_window_reference_verify.py'))
    controls = checker['preflight']()
    adjacent = ROOT / 'target/peer_prune_window_r0758/confirmation/adjacent'
    result = subprocess.run(['python3', '-B', 'scripts/project_env.py', 'python3', '-B',
                             ART + 'prune_window_confirmation_pg_verify.py', '--final'],
                            cwd=ROOT, capture_output=True, check=False)
    assert result.returncode == 0, result.stdout + result.stderr
    prior = json.loads((adjacent / 'inputs_qualified.json').read_text())
    code_names = set(prior['inputs'])
    code_names.update(name.decode() for name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'schemas').split(b'\0') if name)
    code = {}
    for name in sorted(code_names):
        data = (ROOT / name).read_bytes()
        assert data == git('show', BASE + ':' + name), name
        code[name] = pin(data)
    publication_names = {name.decode() for name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'docs/book').split(b'\0') if name}
    publication_names.add('README.md')
    publication = {}
    original_publication = {}
    changed = []
    for name in sorted(publication_names):
        before = git('show', BASE + ':' + name)
        after = (ROOT / name).read_bytes()
        original_publication[name] = pin(before)
        if after != before:
            assert name == 'docs/book/src/annex-building.md'
            assert after.count(NOTE.encode()) == 1
            assert after.replace(NOTE.encode(), b'', 1) == before
            changed.append(name)
        publication[name] = pin(after)
    assert changed == ['docs/book/src/annex-building.md']
    environment = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_BUILD_JOBS='1')
    environment.pop('CARGO_BUILD_TARGET', None)
    metadata = subprocess.run(['cargo', 'metadata', '--locked', '--offline', '--no-deps', '--format-version', '1'],
                              cwd=ROOT, env=environment, capture_output=True, check=True)
    data = json.loads(metadata.stdout)
    members = set(data['workspace_members'])
    kinds = {'lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro'}
    libraries = sorted([dict(package=p['name'], target=t['name'], source=Path(t['src_path']).relative_to(ROOT).as_posix())
                        for p in data['packages'] if p['id'] in members
                        for t in p['targets'] if kinds.intersection(t['kind'])], key=lambda row: row['package'])
    roots = {name.decode() for name in git('ls-files', '-z', 'crates/*/src/lib.rs').split(b'\0') if name}
    assert {row['source'] for row in libraries} == roots and len(libraries) == 9
    cache = ROOT / 'target/api-reference-build'
    assert (cache / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    assert not (cache / '.xtask-api.lock').exists()
    old_source = checker['manifest'](cache / 'doc')
    old_book = checker['manifest'](ROOT / 'docs/book/book')
    assert old_book['api/reasonbraid-api-owner.txt'] == b'reasonbraid-api-publication-v1\n'
    try:
        checker['semantics'](old_source)
    except AssertionError:
        old_refused = True
    else:
        raise AssertionError('prior cached comments unexpectedly already current; inspect before refresh')
    OUT.mkdir(parents=True)
    shutil.copytree(cache / 'doc', OUT / 'before/source')
    shutil.copytree(ROOT / 'docs/book/book', OUT / 'before/book')
    assert checker['manifest'](OUT / 'before/source') == old_source
    assert checker['manifest'](OUT / 'before/book') == old_book
    sentinel = cache / 'doc0304-compiler-preservation.txt'
    with sentinel.open('xb') as stream:
        stream.write(b'preserve compiler cache outside the owned doc subtree\n')
    probes = [cache / 'doc/__stale_doc0304', ROOT / 'docs/book/book/api/__stale_doc0304']
    for probe in probes:
        probe.mkdir()
        (probe / 'index.html').write_text('owned stale documentation probe\n')
    producers = dict(prior['producers'])
    producers['docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'] = pin(
        (ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py').read_bytes())
    for suffix in ('prepare', 'run', 'verify', 'close'):
        name = ART + 'prune_window_reference_' + suffix + '.py'
        producers[name] = pin((ROOT / name).read_bytes())
    bank = dict(base=BASE, code_inputs=code, publication_inputs=publication,
                original_publication_inputs=original_publication, bounded_note=NOTE,
                producers=producers, libraries=libraries,
                environment={'CARGO_NET_OFFLINE': 'true', 'CARGO_BUILD_JOBS': '1'},
                prior_qualified={str(p.relative_to(ROOT)): pin(p.read_bytes()) for p in
                                 (adjacent / 'inputs_qualified.json', adjacent / 'final_verified.json')},
                before={'source': {name: pin(raw) for name, raw in old_source.items()},
                        'book': {name: pin(raw) for name, raw in old_book.items()}},
                sentinel=dict(path=sentinel.relative_to(ROOT).as_posix(), pin=pin(sentinel.read_bytes())),
                stale_probes=[p.relative_to(ROOT).as_posix() for p in probes])
    (OUT / 'inventory.json').write_text(json.dumps(libraries, indent=2) + '\n')
    (OUT / 'inventory.stderr').write_bytes(metadata.stderr)
    (OUT / 'prior_reconsumed.log').write_bytes(result.stdout + result.stderr)
    (OUT / 'controls.json').write_text(json.dumps(dict(**controls, old_cached_comments_refused=old_refused), indent=2) + '\n')
    (OUT / 'inputs.json').write_text(json.dumps(bank, indent=2) + '\n')
    print(json.dumps(dict(returncode=0, code_inputs=len(code), publication_inputs=len(publication),
                         libraries=len(libraries), prior_source_files=len(old_source),
                         prior_book_files=len(old_book), controls=controls,
                         old_cached_comments_refused=old_refused), indent=2))


if __name__ == '__main__':
    main()
