"""DOC0308: bind current source/publication, controls and complete prior custody."""
from pathlib import Path
import argparse
import json
import os
import runpy
import shutil
import stat
import subprocess
import sys
import tempfile

import adjudication_history_source as archive_history

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
ARCHIVE = 'target/peer_adjud_reference_doc0308_archive-source/admin_adjudication_retirement_baseline.patch'
OUT = ROOT / 'target/peer_adjud_reference_doc0308'
BASE = '6d1ad9248d96d727bd4f1038148cd0949208bbff'
ADJACENT = ROOT / 'target/peer_adjud_r0759_confirmation/adjacent'
REFERENCE = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
NOTE = '''Caller coordination also remains internal. For example, `AdjudicationError`
has no item page in this default reference. Its enum, writer and HTTP error
conversion can be read in generated source; the book's
[adjudication contract](authority.md#adjudications-caller-coordination) explains
the `403` retirement refusal, `409` binding refusal and receipt boundary.

'''
AUTHORITY_BEFORE = '''separately; this is no additional execution of those gates. The complete
current API/book reference refresh remains a separate child.
'''
AUTHORITY_AFTER = '''separately; this is no additional execution of those gates. The combined
reference check separately covers the full book/API file graph, local file-link
coverage and the caller route/error conversion in generated source. These
checks retain their own source bank and native result.
'''


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def custody(path, pin):
    """Hash raw evidence without imposing the publication's HTML path rule."""
    device = ROOT.stat().st_dev
    result = {}
    assert stat.S_ISDIR(path.lstat().st_mode)
    for directory, dirs, files in os.walk(path, followlinks=False):
        parent = Path(directory)
        info = parent.lstat()
        assert stat.S_ISDIR(info.st_mode) and info.st_dev == device
        assert '.git' not in dirs and '.git' not in files
        for name in dirs:
            info = (parent / name).lstat()
            assert stat.S_ISDIR(info.st_mode) and info.st_dev == device
        for name in files:
            child = parent / name
            info = child.lstat()
            assert stat.S_ISREG(info.st_mode) and info.st_dev == device
            result[child.relative_to(path).as_posix()] = pin(child.read_bytes())
    scan = subprocess.run(['rg', '--files', '--hidden', '--no-ignore', str(path)],
                          capture_output=True, text=True, check=True)
    assert set(result) == {Path(name).relative_to(path).as_posix() for name in scan.stdout.splitlines()}
    return result


def custody_controls(pin):
    with tempfile.TemporaryDirectory(prefix='custody-', dir=ROOT / 'target/peer_adjud_reference_doc0308_preflight') as name:
        root = Path(name)
        raw = str(ROOT).encode() + b'/native diagnostic\n'
        log = root / 'native.log'
        log.write_bytes(raw)
        assert custody(root, pin) == {'native.log': pin(raw)}
        refused = []
        bad = root / 'bad'
        for label in ('symlink', 'fifo', 'root_file'):
            if label == 'symlink': bad.symlink_to('native.log')
            elif label == 'fifo': os.mkfifo(bad)
            try:
                custody(log if label == 'root_file' else root, pin)
            except AssertionError:
                refused.append(label)
            else:
                raise AssertionError('missed raw custody fault ' + label)
            finally:
                if label != 'root_file': bad.unlink()
        assert custody(root, pin) == {'native.log': pin(raw)}
    return dict(returncode=0, copied_faults=refused, raw_checkout_paths_preserved=True,
                scope='owned same-volume regular-file fixture; special files rejected before reading')


def prepare_full_bank():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists(), 'preserve completed or failed custody; declare another namespace'
    check = runpy.run_path(str(ART / 'adjudication_reference_verify.py'))
    pin, manifest = check['pin'], check['manifest']
    controls = check['preflight']()
    controls['raw_custody'] = custody_controls(pin)
    adjacent = runpy.run_path(str(ART / 'adjudication_adjacent_prepare.py'))
    old = json.loads((ADJACENT / 'inputs.json').read_text())
    adjacent['verify_bank'](old)
    assert adjacent['repair_evidence']() == old['repair_reconsumed']
    final = json.loads((ADJACENT / 'final_verified.json').read_text())
    assert final['returncode'] == 0 and final['total_passed'] == 220
    for name in ('pg_tool_result.json', 'qualification_tool_result.json', 'close_tool_result.json', 'final_tool_result.json'):
        actual = json.loads((ADJACENT / name).read_text())
        assert actual['exit_code'] == 0 and actual['consumed'] is True
    assert final['bank'] == pin((ADJACENT / 'inputs.json').read_bytes())
    regeneration, archive = archive_history.prepare_archive(ROOT, Path(ARCHIVE))
    historical = archive_history.historical_inputs(ROOT, old['historical_producers'], BASE, git, archive)
    code_names = set(old['inputs'])
    code_names.update(name.decode() for name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'schemas').split(b'\0') if name)
    code = {}
    for name in sorted(code_names):
        data = (ROOT / name).read_bytes()
        assert data == git('show', BASE + ':' + name), name
        code[name] = pin(data)
    assert len(code) == 521
    publication_names = {name.decode() for name in git('ls-tree', '-r', '-z', '--name-only', BASE, '--', 'docs/book').split(b'\0') if name}
    publication_names.add('README.md')
    publication, changed = {}, []
    for name in sorted(publication_names):
        before, current = git('show', BASE + ':' + name), (ROOT / name).read_bytes()
        if current != before:
            changed.append(name)
            if name == 'docs/book/src/annex-building.md':
                assert current.count(NOTE.encode()) == 1 and current.replace(NOTE.encode(), b'', 1) == before
            elif name == 'docs/book/src/authority.md':
                assert current.count(AUTHORITY_AFTER.encode()) == 1
                assert current.replace(AUTHORITY_AFTER.encode(), AUTHORITY_BEFORE.encode(), 1) == before
            else:
                assert name == 'docs/book/src/book-index.md', name
        publication[name] = pin(current)
    assert set(changed) == {'docs/book/src/annex-building.md', 'docs/book/src/authority.md', 'docs/book/src/book-index.md'}
    subprocess.run(['python3', '-B', 'scripts/project_env.py', 'python3', '-B',
                    'scripts/build_book_pages.py', '--check'], cwd=ROOT, check=True)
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
    assert len(libraries) == 9 and {row['source'] for row in libraries} == roots
    for kind in ('run', 'close'):
        prior = ART / ('prune_window_reference_' + kind + '.py')
        assert prior.read_bytes() == git('show', BASE + ':' + prior.relative_to(ROOT).as_posix())
        expected = prior.read_text().replace('DOC0304', 'DOC0308').replace(
            'target/peer_prune_window_r0758/confirmation/reference', 'target/peer_adjud_reference_doc0308')
        if kind == 'run':
            expected = expected.replace('prune_window_reference_verify.py', 'adjudication_reference_verify.py')
        assert (ART / ('adjudication_reference_' + kind + '.py')).read_text() == expected
    cache = ROOT / 'target/api-reference-build'
    assert (cache / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    assert not (cache / '.xtask-api.lock').exists()
    previous_source, previous_book = manifest(cache / 'doc'), manifest(ROOT / 'docs/book/book')
    assert previous_book['api/reasonbraid-api-owner.txt'] == b'reasonbraid-api-publication-v1\n'
    try:
        check['adjudication'](previous_source)
    except (AssertionError, ValueError):
        stale_refused = True
    else:
        raise AssertionError('cached caller source already current; inspect before refresh')
    artifacts = {}
    for candidate in (REFERENCE, REFERENCE / 'candidate'):
        saved = json.loads((candidate / 'artifact_manifests.json').read_text())
        actual = {name: pin(raw) for name, raw in manifest(candidate / 'artifact').items()}
        assert actual == saved['book'] and len(actual) == 1971
        artifacts[(candidate / 'artifact').relative_to(ROOT).as_posix()] = actual
    protected = {}
    for path in (ROOT / 'target/peer_adjud_r0759', ROOT / 'target/peer_adjud_r0759_confirmation'):
        for name, expected in custody(path, pin).items():
            protected[(path / name).relative_to(ROOT).as_posix()] = expected
    producers = dict(old['producers'])
    producers.update(archive_history.producer_inputs(ROOT, Path(__file__).relative_to(ROOT).as_posix()))
    producers[regeneration['receipt']] = pin((ROOT / regeneration['receipt']).read_bytes())
    dependencies = [ART / ('adjudication_reference_' + kind + '.py') for kind in ('prepare', 'run', 'verify', 'close')]
    dependencies += [ART / ('prune_window_reference_' + kind + '.py') for kind in ('run', 'verify', 'close', 'candidate')]
    dependencies += [ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py']
    for path in dependencies:
        producers[path.relative_to(ROOT).as_posix()] = pin(path.read_bytes())
    OUT.mkdir()
    shutil.copytree(cache / 'doc', OUT / 'before/source')
    shutil.copytree(ROOT / 'docs/book/book', OUT / 'before/book')
    assert manifest(OUT / 'before/source') == previous_source and manifest(OUT / 'before/book') == previous_book
    sentinel = cache / 'doc0308-compiler-preservation.txt'
    with sentinel.open('xb') as output:
        output.write(b'preserve compiler cache during adjudication reference refresh\n')
    probes = [cache / 'doc/__stale_doc0308', ROOT / 'docs/book/book/api/__stale_doc0308']
    for path in probes:
        path.mkdir()
        (path / 'index.html').write_text('owned stale reference probe\n')
    bank = dict(base=BASE, code_inputs=code, publication_inputs=publication,
                historical_producers=historical, producers=producers,
                protected_custody=protected, prior_artifacts=artifacts,
                prior_qualified={str(p.relative_to(ROOT)): pin(p.read_bytes()) for p in
                                 (ADJACENT / 'inputs.json', ADJACENT / 'final_verified.json')},
                libraries=libraries, publication_changed=changed,
                environment={'CARGO_NET_OFFLINE': 'true', 'CARGO_BUILD_JOBS': '1'},
                sentinel=dict(path=sentinel.relative_to(ROOT).as_posix(), pin=pin(sentinel.read_bytes())),
                stale_probes=[path.relative_to(ROOT).as_posix() for path in probes],
                before={'source': {name: pin(raw) for name, raw in previous_source.items()},
                        'book': {name: pin(raw) for name, raw in previous_book.items()}})
    check['verify_inputs'](bank)
    for name, value in [('inputs.json', bank), ('inventory.json', libraries),
                        ('controls.json', dict(**controls, stale_cached_caller_source_refused=stale_refused))]:
        (OUT / name).write_text(json.dumps(value, indent=2) + '\n')
    (OUT / 'metadata.stderr').write_bytes(metadata.stderr)
    print(json.dumps(dict(returncode=0, source_inputs=len(code), publication_inputs=len(publication),
                         historical_archives=len(old['historical_producers']), provenance=len(producers),
                         protected_files=len(protected), prior_complete_artifacts=len(artifacts),
                         prior_source_files=len(previous_source), prior_book_files=len(previous_book),
                         libraries=len(libraries), controls=controls, stale_cached_caller_source_refused=True), indent=2))


def source_only(destination):
    return archive_history.source_only(ROOT, destination, Path(__file__).relative_to(ROOT).as_posix())


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-only', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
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
