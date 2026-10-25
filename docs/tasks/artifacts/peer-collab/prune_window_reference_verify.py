"""DOC0304: independently qualify the full current book/API file graph."""
from copy import deepcopy
from html.parser import HTMLParser
from pathlib import Path
import argparse
import hashlib
import html
import json
import os
import re
import runpy
import stat

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts'
OUT = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
GRAPH = runpy.run_path(str(ART / 'dev-tooling/verify_documentation_artifact.py'))
SOURCE = ROOT / 'target/api-reference-build/doc'
BOOK = ROOT / 'docs/book/book'
SOURCE_PAGES = {
    'api': 'src/reasonbraid_server/api.rs.html',
    'admin': 'src/reasonbraid_server/authority/node_admin.rs.html',
}


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def manifest(path):
    for directory, dirs, files in os.walk(path, followlinks=False):
        parent = Path(directory)
        assert stat.S_ISDIR(parent.lstat().st_mode)
        for name in dirs + files:
            child = parent / name
            info = child.lstat()
            assert info.st_dev == ROOT.stat().st_dev and name != '.git'
            expected_kind = stat.S_ISDIR(info.st_mode) if name in dirs else stat.S_ISREG(info.st_mode)
            assert expected_kind
    return GRAPH['manifest'](path)


class SourceText(HTMLParser):
    """Read rendered source, excluding rustdoc's separately emitted line numbers."""
    def __init__(self, data):
        super().__init__()
        self.parts = []
        self.skip = 0
        self.feed(data.decode())

    def handle_starttag(self, tag, attrs):
        if tag == 'a' and 'data-nosnippet' in dict(attrs):
            self.skip += 1

    def handle_endtag(self, tag):
        if tag == 'a' and self.skip:
            self.skip -= 1

    def handle_data(self, value):
        if not self.skip:
            self.parts.append(value)

    def text(self):
        value = ''.join(self.parts)
        value = re.sub(r'(?m)^[ \t]*///[ ]?', '', value)
        return ' '.join(value.replace('`', '').split())


def semantics(files):
    api = SourceText(files[SOURCE_PAGES['api']]).text()
    admin = SourceText(files[SOURCE_PAGES['admin']]).text()
    request_at = api.index('pub struct PruneInboxRequest')
    response_at = api.index('pub struct PruneInboxResponse')
    result_at = admin.index('pub enum PruneResult')
    request = api[max(0, request_at - 3000):response_at]
    response = api[max(0, response_at - 800):response_at + 1400]
    result = admin[result_at:result_at + 3000]
    assert 'Three classes of row' in request
    assert 'An unsupported duration or cutoff timestamp returns 400 invalid_command' in request
    assert 'admission receipt is retained; no administrative effect is recorded' in request
    assert 'sum of three classes' in response
    assert 'Acknowledged rows removed; the legacy field name is preserved' in response
    assert 'including a signed year for BC dates' in response
    assert 'the three classes below, summed' in result
    private = {'struct.PruneInboxRequest.html', 'struct.PruneInboxResponse.html', 'enum.PruneResult.html'}
    assert not any(name.startswith('reasonbraid_server/') and Path(name).name in private for name in files)
    return dict(corrected_source_contracts=7, internal_item_pages_absent=3,
                scope='rendered implementation comments; no private-item or SDK promotion')


def graph_controls(source, published, book, receipt, inventory):
    GRAPH['graph'](source, published, receipt, inventory)
    checked, bad, _ = GRAPH['navigation'](book)
    assert checked and not bad
    css = next(name for name in published if name.endswith('.css'))
    faults = []
    for label in ('backlink', 'missing_asset', 'changed_asset', 'owner', 'exit'):
        candidate, result = dict(published), dict(receipt)
        if label == 'backlink':
            candidate['index.html'] = candidate['index.html'].replace(b'../index.html', b'missing.html')
        elif label == 'missing_asset':
            del candidate[css]
        elif label == 'changed_asset':
            candidate[css] += b'changed'
        elif label == 'owner':
            candidate['reasonbraid-api-owner.txt'] = b'unknown'
        else:
            result['returncode'] = 1
        try:
            GRAPH['graph'](source, candidate, result, inventory)
        except (AssertionError, KeyError):
            faults.append(label)
        else:
            raise AssertionError('missed graph fault ' + label)
    for label, body in {
        'missing_target': '<a href="missing-local-file.html">bad</a>',
        'invalid_scheme': '<a href="rust:unknown">bad</a>',
        'root_escape': '<a href="../outside.html">bad</a>',
        'absolute_target': '<a href="/index.html">bad</a>',
        'base_override': '<base href="../"><a href="index.html">bad</a>',
    }.items():
        candidate = dict(book)
        candidate['__bad_reference.html'] = body.encode()
        _, bad, _ = GRAPH['navigation'](candidate)
        assert any(row[0] == '__bad_reference.html' for row in bad), label
        faults.append(label)
    return faults


def semantic_controls(files):
    semantics(files)
    faults = []
    changes = {
        'request_classes': ('api', b'Three classes', b'Two classes'),
        'window_refusal': ('api', b'400 invalid_command', b'500 invalid_command'),
        'admission_receipt': ('api', b'admission receipt is retained', b'admission receipt is omitted'),
        'response_classes': ('api', b'sum of three classes', b'sum of both classes'),
        'acknowledgement_meaning': ('api', b'Acknowledged rows removed', b'Delivered rows removed'),
        'signed_bc_year': ('api', b'including a signed year for BC dates', b'with unsigned years only'),
        'result_classes': ('admin', b'the three classes below', b'the two classes below'),
    }
    for label, (page, before, after) in changes.items():
        name = SOURCE_PAGES[page]
        candidate = dict(files)
        assert before in candidate[name], label
        candidate[name] = candidate[name].replace(before, after, 1)
        try:
            semantics(candidate)
        except AssertionError:
            faults.append(label)
        else:
            raise AssertionError('missed rendered-contract fault ' + label)
    candidate = dict(files)
    candidate['reasonbraid_server/struct.PruneInboxRequest.html'] = b'private item unexpectedly exported'
    try:
        semantics(candidate)
    except AssertionError:
        faults.append('private_item_page')
    else:
        raise AssertionError('missed private-item scope change')
    return faults


def preflight():
    inventory = [dict(package='sample', target='sample', source='crates/sample/src/lib.rs')]
    source = {'index.html': b'<html><a href="sample/index.html">sample</a></html>\n',
              'sample/index.html': b'<title>sample - Rust</title><link href="../style.css">',
              'style.css': b'body {}'}
    published = dict(source)
    published['index.html'] = source['index.html'].removesuffix(b'</html>\n') + b'<p><a href="../index.html">ReasonBraid book</a></p>\n</html>\n'
    published['reasonbraid-api-owner.txt'] = b'reasonbraid-api-publication-v1\n'
    book = {'index.html': b'<a href="api/index.html">API</a>',
            'annex-building.html': b'<a href="api/index.html">API</a>',
            **{'api/' + name: data for name, data in published.items()}}
    graph_faults = graph_controls(source, published, book, dict(returncode=0, command=['make', 'docs']), inventory)
    fixture = {
        SOURCE_PAGES['api']: ('<pre>' + html.escape((ROOT / 'crates/reasonbraid-server/src/api.rs').read_text()) + '</pre>').encode(),
        SOURCE_PAGES['admin']: ('<pre>' + html.escape((ROOT / 'crates/reasonbraid-server/src/authority/node_admin.rs').read_text()) + '</pre>').encode(),
    }
    semantic_faults = semantic_controls(fixture)
    return dict(returncode=0, graph_faults=graph_faults, semantic_faults=semantic_faults,
                scope='synthetic graph/current-source HTML fixtures; no native documentation outcome')


def verify_inputs(bank):
    for field in ('code_inputs', 'publication_inputs', 'producers'):
        for name, expected in bank[field].items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    for name, expected in bank['prior_qualified'].items():
        assert pin((ROOT / name).read_bytes()) == expected, name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--final', action='store_true')
    args = parser.parse_args()
    required = ['inputs.json', 'docs_result.json', 'docs_tool_result.json', 'docs.log']
    if args.final:
        required += ['native_closed.json']
    missing = [name for name in required if not (OUT / name).is_file()]
    if missing:
        print('Reference qualification pending actual consumed result: ' + ', '.join(missing))
        return 2
    bank = json.loads((OUT / 'inputs.json').read_text())
    verify_inputs(bank)
    started = json.loads((OUT / 'started.json').read_text())
    assert started['bank'] == pin((OUT / 'inputs.json').read_bytes())
    assert started['command'] == ['make', 'docs'] and started['environment'] == bank['environment']
    tool = json.loads((OUT / 'docs_tool_result.json').read_text())
    receipt = json.loads((OUT / 'docs_result.json').read_text())
    assert tool['exit_code'] == receipt['returncode'] == 0 and tool['consumed'] is True
    assert receipt['diagnostic_error'] is None
    raw = (OUT / 'docs.log').read_bytes()
    assert pin(raw) == receipt['raw']
    assert not re.search(rb'^(?:warning|error)(?:\[|:)', raw, re.M)
    assert raw.count(b'reference targets: OK;') == 2
    source, publication, book = (manifest(p) for p in (SOURCE, BOOK / 'api', BOOK))
    inventory = json.loads((OUT / 'inventory.json').read_text())
    assert inventory == bank['libraries']
    faults = graph_controls(source, publication, book, receipt, inventory)
    text_faults = semantic_controls(source)
    checked, bad, schemes = GRAPH['navigation'](book)
    assert not bad
    assert all(book['api/' + name] == data for name, data in publication.items())
    assert 'api/index.html' in GRAPH['Flat'](book['annex-building.html'].decode()).anchors
    assert b'href="fixture/index.html"' not in source['reasonbraid_core/index.html']
    cache = SOURCE.parent
    assert (cache / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    assert not (cache / '.xtask-api.lock').exists()
    assert pin((ROOT / bank['sentinel']['path']).read_bytes()) == bank['sentinel']['pin']
    for name in bank['stale_probes']:
        assert not (ROOT / name).exists(), name
    manifests = {'source': {name: pin(data) for name, data in source.items()},
                 'publication': {name: pin(data) for name, data in publication.items()},
                 'book': {name: pin(data) for name, data in book.items()}}
    saved = json.loads((OUT / 'artifact_manifests.json').read_text())
    assert manifests == saved
    archive = manifest(OUT / 'artifact')
    assert archive == book
    report = dict(returncode=0, files={key: len(value) for key, value in manifests.items()},
                  libraries=len(inventory), local_references=checked, bad_references=bad,
                  external_schemes=schemes, graph_faults=faults, semantic_faults=text_faults,
                  source_semantics=semantics(source), raw=pin(raw),
                  manifest=pin((OUT / 'artifact_manifests.json').read_bytes()),
                  producer=pin(Path(__file__).read_bytes()),
                  scope='default exported library docs/full file graph/local targets/rendered source comments; no all-fragment/browser/remote or cross-run byte claim')
    if args.final:
        closed = json.loads((OUT / 'native_closed.json').read_text())
        assert closed['returncode'] == 0 and not closed['remaining']
        report['native_closed'] = pin((OUT / 'native_closed.json').read_bytes())
    (OUT / ('final_verified.json' if args.final else 'verified.json')).write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
