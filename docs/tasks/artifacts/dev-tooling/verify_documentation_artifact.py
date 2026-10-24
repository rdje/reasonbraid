"""Independent complete graph + local navigation reader for the fresh artifact.

Does not import the production reference helper or its HTML/repair predicates.
"""
from pathlib import Path
from html.parser import HTMLParser
from urllib.parse import urlsplit, unquote
from collections import Counter
import hashlib, json, os, posixpath, shutil, stat, subprocess
ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/dev_tooling/docs_confirmation'
OUT = BASE / 'project_run'
BOOK = ROOT / 'docs/book/book'
API = BOOK / 'api'
SOURCE = ROOT / 'target/api-reference-build/doc'

def identity(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())

def manifest(root):
    result = {}
    for directory, dirs, files in os.walk(root, followlinks=False):
        parent = Path(directory)
        info = parent.lstat()
        assert stat.S_ISDIR(info.st_mode) and info.st_dev == ROOT.stat().st_dev
        assert '.git' not in dirs and '.git' not in files
        for name in files:
            p = parent / name
            info = p.lstat()
            assert stat.S_ISREG(info.st_mode) and info.st_dev == ROOT.stat().st_dev
            result[p.relative_to(root).as_posix()] = p.read_bytes()
    scan = subprocess.run(['rg', '--files', '--hidden', '--no-ignore', str(root)], capture_output=True, text=True, check=True)
    assert set(result) == {Path(p).relative_to(root).as_posix() for p in scan.stdout.splitlines()}
    for name, data in result.items():
        assert str(ROOT).encode() not in data, name
    return result

class Flat(HTMLParser):

    def __init__(self, text):
        super().__init__()
        self.refs = []
        self.anchors = []
        self.bases = []
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        for key in ('href', 'src'):
            if key in attrs:
                self.refs.append((key, attrs[key]))
        if tag == 'a' and 'href' in attrs:
            self.anchors.append(attrs['href'])
        if tag == 'base':
            self.bases.append(attrs)

def navigation(files):
    checked = 0
    bad = []
    schemes = Counter()
    for name, data in files.items():
        if not name.endswith('.html'):
            continue
        page = Flat(data.decode())
        if page.bases and (not (name == '404.html' and page.bases == [{'href': '/'}])):
            bad.append((name, 'base', page.bases))
        for key, url in page.refs:
            assert url is not None
            value = urlsplit(url)
            if value.scheme or value.netloc:
                schemes[value.scheme or '//'] += 1
                if value.scheme and value.scheme.lower() not in {'http', 'https', 'mailto', 'tel', 'data', 'javascript'}:
                    bad.append((name, key, url))
                continue
            if not value.path:
                continue
            if name == '404.html' and url == '/':
                continue
            path = unquote(value.path)
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), path))
            if path.endswith('/'):
                target = posixpath.join(target, 'index.html')
            if path.startswith('/') or '\\' in path or '\x00' in path or target.startswith('../') or (target not in files):
                bad.append((name, key, url))
            else:
                checked += 1
    return (checked, bad, dict(schemes))

def graph(source, published, receipt, inventory):
    assert receipt['returncode'] == 0 and receipt['command'] == ['make', 'docs']
    assert set(published) == set(source) | {'reasonbraid-api-owner.txt'}
    assert published['reasonbraid-api-owner.txt'] == b'reasonbraid-api-publication-v1\n'
    assert published['index.html'] == source['index.html'].removesuffix(b'</html>\n') + b'<p><a href="../index.html">ReasonBraid book</a></p>\n</html>\n'
    assert sorted(Flat(source['index.html'].decode()).anchors) == sorted((row['target'] + '/index.html' for row in inventory))
    assert sorted(Flat(published['index.html'].decode()).anchors) == sorted([row['target'] + '/index.html' for row in inventory] + ['../index.html'])
    for name, data in source.items():
        if name != 'index.html':
            assert published[name] == data, name
    for row in inventory:
        assert ('<title>' + row['target'] + ' - Rust</title>').encode() in source[row['target'] + '/index.html']

def main():
    receipt = json.loads((OUT / 'docs_result.json').read_text())
    driver = json.loads((OUT / 'driver_tool_result.json').read_text())
    assert driver['exit_code'] == 0
    producer = json.loads((OUT / 'verified.json').read_text())
    inventory = json.loads((OUT / 'inventory.json').read_text())
    raw = (OUT / 'docs.log').read_bytes()
    assert identity(raw) == receipt['raw']
    assert identity((OUT / 'producer.py').read_bytes()) == producer['producer_identity']
    assert (OUT / 'producer.py').read_bytes() == (BASE / 'run_project_docs.py').read_bytes()
    revision = json.loads((BASE / 'input_revision.json').read_text())
    assert revision['commit'].startswith('2fd68ad0')
    for bankname in ('candidate_inputs.json', 'publication_inputs.json'):
        bank = json.loads((BASE / bankname).read_text())
        files = bank['files'] if 'files' in bank else bank
        for name, value in files.items():
            assert identity((ROOT / name).read_bytes()) == value, name
            assert identity(subprocess.check_output(['git', 'show', revision['commit'] + ':' + name])) == value, name
    tracked = subprocess.check_output(['git', 'ls-files', '-z', 'crates/*/src/lib.rs']).split(b'\x00')
    assert {row['source'] for row in inventory} == {p.decode() for p in tracked if p}
    source = manifest(SOURCE)
    publication = manifest(API)
    book = manifest(BOOK)
    graph(source, publication, receipt, inventory)
    shared = json.loads((OUT / 'shared_resources_verified.json').read_text())
    assert shared['returncode'] == 0
    assert {name: identity(data) for name, data in source.items()} == shared['fresh_files']
    expected_book = manifest(ROOT / 'target/dev_tooling/rustdoc_links/mixed_book_control/workspace/docs/book/book')
    narrative = {name: data for name, data in book.items() if not name.startswith('api/')}
    expected_narrative = {name: data for name, data in expected_book.items() if not name.startswith('api/')}
    assert narrative == expected_narrative, 'fresh narrative differs from qualified current-source rendering'
    for label, files in (('api_assets', source), ('published_api_assets', publication), ('book_assets', book)):
        assert {name: identity(data) for name, data in files.items()} == json.loads((OUT / (label + '.json')).read_text()), label
    assert all((book['api/' + name] == data for name, data in publication.items()))
    assert 'api/index.html' in Flat(book['annex-building.html'].decode()).anchors
    checked, missing, schemes = navigation(book)
    assert not missing, missing[:10]
    assert not any((line.startswith((b'warning:', b'warning[', b'error:', b'error[')) for line in raw.splitlines()))
    assert raw.count(b'reference targets: OK;') == 2
    assert not (SOURCE.parent / '.xtask-api.lock').exists()
    assert not (SOURCE / '__xtask_stale_control_tooling0013').exists() and (not (API / '__xtask_stale_control_tooling0013').exists())
    assert (SOURCE.parent / 'compiler-preservation-tooling0013').read_bytes() == b'compiler area stays outside refreshed documentation\n'
    assert (SOURCE.parent / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    assert b'href="fixture/index.html"' not in source['reasonbraid_core/index.html']
    faults = []
    css = next((name for name in publication if name.endswith('.css')))
    for label in ('backlink', 'missing_asset', 'changed_asset', 'owner', 'exit'):
        candidate = dict(publication)
        result = dict(receipt)
        if label == 'backlink':
            candidate['index.html'] = candidate['index.html'].replace(b'../index.html', b'absent.html')
        elif label == 'missing_asset':
            del candidate[css]
        elif label == 'changed_asset':
            candidate[css] += b'corrupt'
        elif label == 'owner':
            candidate['reasonbraid-api-owner.txt'] = b'unknown'
        else:
            result['returncode'] = 1
        try:
            graph(source, candidate, result, inventory)
        except (AssertionError, KeyError):
            faults.append(label)
        else:
            raise AssertionError('missed graph fault ' + label)
    for label, html in [('rust_uri', '<a href="crate::Span">Span</a>'), ('missing_script', '<script src="missing.js"></script>'), ('escape', '<a href="../outside.html">outside</a>'), ('base', '<base href="https://example.invalid">'), ('missing_page', '<a href="missing.html">missing</a>')]:
        assert navigation({'fault.html': html.encode()})[1], label
        faults.append(label)
    archive = OUT / 'artifact'
    shutil.copytree(BOOK, archive)
    assert {name: identity(data) for name, data in manifest(archive).items()} == {name: identity(data) for name, data in book.items()}
    result = dict(returncode=0, actual_make_exit=receipt['returncode'], actual_driver_exit=driver['exit_code'], libraries=len(inventory), source_files=len(source), published_files=len(publication), book_files=len(book), local_reference_occurrences=checked, missing_or_invalid_local_targets=0, external_scheme_occurrences=schemes, independent_rg_walk_agree=True, copied_faults_refused=faults, input_revision=revision, raw=identity(raw), complete_artifact_retained=True, native_shared_variations_qualified=True, all_narrative_bytes_match_qualified_composition=True, scope='fresh actual default-feature library reference; file href/src targets, no remote availability or full fragment/browser claim', qualifier=identity(Path(__file__).read_bytes()))
    (OUT / 'independent_verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))
if __name__ == '__main__':
    main()
