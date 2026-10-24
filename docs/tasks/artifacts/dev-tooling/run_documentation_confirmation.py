"""Qualify the supported Cargo alias on the actual project and owned stale output."""
from pathlib import Path
from html.parser import HTMLParser
import hashlib
import json
import os
import stat
import subprocess
import time

ROOT = Path.cwd()
BASE = ROOT / 'target/dev_tooling/docs_confirmation'
bank = json.loads((BASE / 'candidate_inputs.json').read_text())
assert json.loads((ROOT / 'target/dev_tooling/rustdoc_links/attempt-3/focused_result.json').read_text())['returncode'] == 0
assert json.loads((ROOT / 'target/dev_tooling/rustdoc_links/tiny-4/verified.json').read_text())['returncode'] == 0
producer = Path(__file__)
producer_data = producer.read_bytes()
publication_inputs = json.loads((BASE / 'publication_inputs.json').read_text())


def identity(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def check():
    for name, saved in bank['files'].items():
        assert identity((ROOT / name).read_bytes()) == saved, name
    for name, saved in publication_inputs.items():
        assert identity((ROOT/name).read_bytes()) == saved, name
    assert producer.read_bytes() == producer_data


check()
OUT = BASE / 'project_run'
OUT.mkdir()
(OUT / 'producer.py').write_bytes(producer_data)
environment = dict(os.environ)
environment.pop('CARGO_BUILD_TARGET', None)
environment['CARGO_NET_OFFLINE'] = 'true'
metadata = subprocess.run(['cargo', 'metadata', '--locked', '--offline', '--no-deps', '--format-version', '1'],
                          capture_output=True, env=environment)
(OUT / 'inventory.stderr').write_bytes(metadata.stderr)
assert metadata.returncode == 0, metadata.stderr.decode(errors='replace')
data = json.loads(metadata.stdout)
members = set(data['workspace_members'])
kinds = {'lib', 'rlib', 'dylib', 'cdylib', 'staticlib', 'proc-macro'}
libraries = sorted([dict(package=p['name'], target=t['name'], source=str(Path(t['src_path']).relative_to(ROOT)))
                    for p in data['packages'] if p['id'] in members
                    for t in p['targets'] if kinds.intersection(t['kind'])], key=lambda row: row['package'])
tracked = subprocess.run(['git', 'ls-files', '-z', 'crates/*/src/lib.rs'], capture_output=True, check=True)
independent = {name.decode() for name in tracked.stdout.split(b'\0') if name}
assert {row['source'] for row in libraries} == independent
assert len(libraries) == 9
(OUT / 'inventory.json').write_text(json.dumps(libraries, indent=2)+'\n')
device = ROOT.stat().st_dev
cache = ROOT / 'target/api-reference-build'
doc = cache / 'doc'
for path in (ROOT / 'target', cache, doc):
    info = path.lstat()
    assert stat.S_ISDIR(info.st_mode) and info.st_dev == device
    assert not (path / '.git').exists()
marker = cache / '.reasonbraid-rustdoc'
assert stat.S_ISREG(marker.lstat().st_mode) and marker.lstat().st_dev == device
assert marker.read_bytes() == b'reasonbraid-rustdoc-v1\n'
assert not (cache / '.xtask-api.lock').exists()
probe = doc / '__xtask_stale_control_tooling0013'
probe.mkdir()
(probe / 'index.html').write_text('owned removed-library proof\n')
sentinel = cache / 'compiler-preservation-tooling0013'
with sentinel.open('xb') as output:
    output.write(b'compiler area stays outside refreshed documentation\n')
publication = ROOT / 'docs/book/book/api'
assert (publication / 'reasonbraid-api-owner.txt').read_bytes() == b'reasonbraid-api-publication-v1\n'
published_probe = publication / '__xtask_stale_control_tooling0013'
published_probe.mkdir()
(published_probe / 'index.html').write_text('owned stale publication proof\n')
started = time.monotonic()
command = ['make', 'docs']
with (OUT / 'docs.log').open('w') as log:
    child = subprocess.Popen(command, env=environment, stdout=log, stderr=subprocess.STDOUT)
    (BASE / 'project_running.json').write_text(json.dumps(dict(pid=child.pid, command=command, directory=str(OUT.relative_to(ROOT))), indent=2)+'\n')
    print(json.dumps(dict(step='project_docs', pid=child.pid)), flush=True)
    code = child.wait()
raw = (OUT / 'docs.log').read_bytes()
receipt = dict(returncode=code, command=command, elapsed_seconds=time.monotonic()-started, raw=identity(raw))
(OUT / 'docs_result.json').write_text(json.dumps(receipt, indent=2)+'\n')
print(json.dumps(receipt), flush=True)
check()
assert code == 0
assert not probe.exists()
assert not published_probe.exists()
assert sentinel.read_bytes() == b'compiler area stays outside refreshed documentation\n'
assert marker.read_bytes() == b'reasonbraid-rustdoc-v1\n'
assert not (cache / '.xtask-api.lock').exists()
index = (doc / 'index.html').read_bytes()
assert str(ROOT).encode() not in index
assert b'<title>ReasonBraid Rust API reference</title>' in index


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []

    def handle_starttag(self, tag, attributes):
        if tag == 'a':
            self.links.append(dict(attributes)['href'])


parser = Links()
parser.feed(index.decode())
assert sorted(parser.links) == sorted(row['target']+'/index.html' for row in libraries)
pages = {}
for row in libraries:
    page = (doc / row['target'] / 'index.html').read_bytes()
    assert ('<title>'+row['target']+' - Rust</title>').encode() in page
    pages[row['target']] = identity(page)
assert b'href="fixture/index.html"' not in (doc / 'reasonbraid_core/index.html').read_bytes()
assert not any(line.startswith((b'warning:', b'warning[', b'error:', b'error[')) for line in raw.splitlines())
(OUT / 'index.html').write_bytes(index)

def manifest(directory):
    found = {}
    for current, directories, files in os.walk(directory, followlinks=False):
        parent = Path(current)
        assert parent.stat().st_dev == device and not parent.is_symlink()
        assert '.git' not in directories and '.git' not in files
        for name in files:
            path = parent / name
            info = path.lstat()
            assert stat.S_ISREG(info.st_mode) and info.st_dev == device
            data = path.read_bytes()
            assert str(ROOT).encode() not in data, str(path.relative_to(directory))
            found[str(path.relative_to(directory))] = identity(data)
    return found

source_assets = manifest(doc)
book = ROOT / 'docs/book/book'
published_assets = manifest(publication)
book_assets = manifest(book)
assert set(published_assets) == set(source_assets) | {'reasonbraid-api-owner.txt'}
for name, saved in source_assets.items():
    if name != 'index.html':
        assert published_assets[name] == saved, name
linked = publication.joinpath('index.html').read_bytes()
assert linked == index.removesuffix(b'</html>\n') + b'<p><a href="../index.html">ReasonBraid book</a></p>\n</html>\n'
assert b'href="api/index.html"' in (book/'annex-building.html').read_bytes()
assert (book/'index.html').is_file()
assert publication.joinpath('reasonbraid-api-owner.txt').read_bytes() == b'reasonbraid-api-publication-v1\n'
for name, values in [('api_assets',source_assets),('published_api_assets',published_assets),('book_assets',book_assets)]:
    (OUT/(name+'.json')).write_text(json.dumps(values,indent=2)+'\n')
record = dict(publication_inputs_exact=len(publication_inputs), source_asset_count=len(source_assets), published_asset_count=len(published_assets), book_asset_count=len(book_assets), linked_index=identity(linked), full_asset_identity_graph=True, returncode=0, receipt=receipt, libraries=libraries, entry_pages=pages,
              index=identity(index), links=parser.links, stale_probe_absent=True,
              compiler_area_sentinel_exact=True, owner_marker_exact=True, lock_removed=True,
              core_optional_fixture_absent=True, recorded_inputs_exact=len(bank['files']),
              producer_identity=identity(producer_data),
              scope='actual make docs through supported Cargo alias; nine libraries and complete linked book/API asset graph')
(OUT / 'verified.json').write_text(json.dumps(record, indent=2)+'\n')
# Retain the owned sentinel as cited confirmation custody.
print(json.dumps({key: value for key, value in record.items() if key not in ('entry_pages', 'libraries', 'links')}), flush=True)
