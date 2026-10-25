"""DOC0308: full reference graph, caller-source freshness and link coverage."""
from pathlib import Path
import argparse
import html
import json
import re
import runpy

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
OUT = ROOT / 'target/peer_adjud_reference_doc0308'
OLD = runpy.run_path(str(ART / 'prune_window_reference_verify.py'))
LINK = runpy.run_path(str(ART / 'prune_window_reference_candidate.py'))
GRAPH, pin, manifest = OLD['GRAPH'], OLD['pin'], OLD['manifest']
SOURCE = ROOT / 'target/api-reference-build/doc'
BOOK = ROOT / 'docs/book/book'
PRIOR = ROOT / 'target/peer_prune_window_r0758/confirmation/reference/candidate/artifact/api'
PAGES = OLD['SOURCE_PAGES']


def selected(files):
    texts = {key: OLD['SourceText'](files[path]).text() for key, path in PAGES.items()}
    admin, api = texts['admin'], texts['api']
    enum_at = admin.index('pub(crate) enum AdjudicationError')
    writer_at = admin.index('pub(crate) async fn adjudicate_ambiguous_attempt_in_one_transaction')
    clock_at = admin.index('let at = tx.database_now().await?;', writer_at)
    conversion_at = api.index('impl From<authority::AdjudicationError> for ControlApiError')
    return texts, {
        'enum': admin[enum_at:admin.index('impl From<GuardError> for AdjudicationError', enum_at)],
        'route': admin[writer_at:clock_at],
        'conversion': api[conversion_at:api.index('impl From<ApplyError>', conversion_at)],
    }


def adjudication(files):
    _, parts = selected(files)
    enum, route, conversion = (parts[key] for key in ('enum', 'route', 'conversion'))
    assert all(word in enum for word in ('Transaction(AuthorityTransactionError)', 'Retired(AgentRoleId)', 'BindingChanged'))
    assert route.count('Instant::now() + StdDuration::from_secs(15)') == 1
    assert route.count('node_admin_limits(deadline)?') == 2
    assert 'initial_principal.scopes(tenant_id)' in route
    assert '.map(|scope| (*scope, GuardMode::Shared))' in route
    assert 'current_principal.enrollment != initial_principal.enrollment' in route
    assert '!current_principal.scopes(tenant_id).is_subset(&scopes)' in route
    assert 'return Err(AdjudicationError::BindingChanged);' in route
    assert 'role_retired(conn, &role.to_string()).await?' in route
    assert 'return Err(AdjudicationError::Retired(*role));' in route
    assert route.index('let current_principal =') < route.index('role_retired(')
    assert 'AdjudicationError::Transaction(error) => error.into()' in conversion
    assert 'AdjudicationError::Retired(role) => retired_principal_error(&role.to_string())' in conversion
    assert 'AdjudicationError::BindingChanged => Self::invalid_transition(' in conversion
    assert "the calling principal's tenant bindings changed; inspect the target before retrying" in conversion
    assert 'record_id' not in conversion
    private = {'enum.AdjudicationError.html', 'fn.adjudicate_ambiguous_attempt_in_one_transaction.html'}
    assert not any(name.startswith('reasonbraid_server/') and Path(name).name in private for name in files)
    return dict(returncode=0, private_item_pages_absent=sorted(private),
                scope='current rendered caller route/error conversion before admission; no public SDK or new HTTP execution')


def caller_controls(files):
    adjudication(files)
    texts, parts = selected(files)
    # Convert the actual rendered source to simple HTML before semantic edits.
    # This removes syntax-highlighting boundaries; it is synthetic framing.
    fixture = dict(files)
    for key, text in texts.items():
        fixture[PAGES[key]] = ('<pre>' + html.escape(text) + '</pre>').encode()
    adjudication(fixture)
    changes = {
        'budget': ('route', 'StdDuration::from_secs(15)', 'StdDuration::from_secs(16)'),
        'caller_mode': ('route', '.map(|scope| (*scope, GuardMode::Shared))', '.map(|scope| (*scope, GuardMode::Exclusive))'),
        'binding': ('route', 'current_principal.enrollment != initial_principal.enrollment', 'current_principal.enrollment == initial_principal.enrollment'),
        'retired': ('route', 'AdjudicationError::Retired(*role)', 'AdjudicationError::BindingChanged'),
        'clock_before_checks': ('route', 'let current_principal =', 'let at = tx.database_now().await?; let current_principal ='),
        'enum_visibility': ('enum', 'pub(crate) enum AdjudicationError', 'pub enum AdjudicationError'),
        'retired_conversion': ('conversion', 'retired_principal_error(&role.to_string())', 'Self::invalid_transition("retired")'),
        'binding_guidance': ('conversion', 'inspect the target before retrying', 'retry without inspection'),
    }
    refused = []
    for label, (part, before, after) in changes.items():
        page = 'api' if part == 'conversion' else 'admin'
        assert before in parts[part]
        damaged_part = parts[part].replace(before, after, 1)
        damaged_text = texts[page].replace(parts[part], damaged_part, 1)
        assert damaged_text != texts[page]
        candidate = dict(fixture)
        candidate[PAGES[page]] = ('<pre>' + html.escape(damaged_text) + '</pre>').encode()
        try:
            adjudication(candidate)
        except (AssertionError, ValueError):
            refused.append(label)
        else:
            raise AssertionError('missed caller-source fault ' + label)
    candidate = dict(fixture)
    candidate['reasonbraid_server/enum.AdjudicationError.html'] = b'unexpected public item'
    try:
        adjudication(candidate)
    except AssertionError:
        refused.append('private_item_page')
    else:
        raise AssertionError('missed caller private-item scope change')
    return refused


def preflight():
    prior = OLD['preflight']()
    fixture = {PAGES[key]: ('<pre>' + html.escape((ROOT / path).read_text()) + '</pre>').encode()
               for key, path in [('api', 'crates/reasonbraid-server/src/api.rs'),
                                 ('admin', 'crates/reasonbraid-server/src/authority/node_admin.rs')]}
    return dict(returncode=0, inherited=prior, caller_faults=caller_controls(fixture),
                scope='synthetic graph/source HTML and copied corruptions; no native documentation outcome')


def verify_inputs(bank):
    OLD['verify_inputs'](bank)
    for name, expected in {**bank['historical_producers'], **bank['protected_custody']}.items():
        path = ROOT / name
        assert not path.is_symlink() and path.is_file()
        assert pin(path.read_bytes()) == expected, name
    for name, expected in bank['prior_artifacts'].items():
        root = ROOT / name
        assert {n: pin(data) for n, data in manifest(root).items()} == expected, name


def link_controls(previous, current):
    assert not LINK['missing'](previous, current), 'per-page local file-link coverage regressed'
    name = 'reasonbraid_mcp/fn.principal.html'
    href = b'../reasonbraid_core/authority/enum.GrantSubject.html'
    refused = []
    for label, replacement in [('unlinked_type', b'#unlinked'),
                               ('wrong_existing_type', b'../reasonbraid_core/authority/enum.GrantAction.html')]:
        candidate = dict(current)
        assert candidate[name].count(b'href="' + href + b'"') == 1
        candidate[name] = candidate[name].replace(b'href="' + href + b'"', b'href="' + replacement + b'"')
        assert not GRAPH['navigation'](candidate)[1]
        assert LINK['missing'](previous, candidate)
        refused.append(label)
    return refused


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--final', action='store_true')
    args = parser.parse_args()
    required = ['inputs.json', 'docs_result.json', 'docs_tool_result.json', 'docs.log']
    if args.final:
        required += ['native_closed.json', 'qualification_tool_result.json', 'close_tool_result.json']
    missing = [name for name in required if not (OUT / name).is_file()]
    if missing:
        print('Reference qualification pending actual consumed result: ' + ', '.join(missing))
        return 2
    bank = json.loads((OUT / 'inputs.json').read_text())
    verify_inputs(bank)
    receipt = json.loads((OUT / 'docs_result.json').read_text())
    tool = json.loads((OUT / 'docs_tool_result.json').read_text())
    started = json.loads((OUT / 'started.json').read_text())
    assert started['bank'] == pin((OUT / 'inputs.json').read_bytes())
    assert started['command'] == ['make', 'docs'] and started['environment'] == bank['environment']
    assert receipt['returncode'] == tool['exit_code'] == 0 and tool['consumed'] is True
    assert receipt['command'] == ['make', 'docs'] and receipt['diagnostic_error'] is None
    raw = (OUT / 'docs.log').read_bytes()
    assert pin(raw) == receipt['raw']
    assert not re.search(rb'^(?:warning|error)(?:\[|:)', raw, re.M)
    assert raw.count(b'reference targets: OK;') == 2
    source, publication, book = (manifest(p) for p in (SOURCE, BOOK / 'api', BOOK))
    inventory = json.loads((OUT / 'inventory.json').read_text())
    assert inventory == bank['libraries'] and len(inventory) == 9
    graph_faults = OLD['graph_controls'](source, publication, book, receipt, inventory)
    prune_faults = OLD['semantic_controls'](source)
    caller_faults = caller_controls(source)
    coverage_faults = link_controls(manifest(PRIOR), source)
    checked, bad, schemes = GRAPH['navigation'](book)
    assert not bad
    assert all(book['api/' + name] == data for name, data in publication.items())
    assert 'api/index.html' in GRAPH['Flat'](book['annex-building.html'].decode()).anchors
    assert (SOURCE.parent / '.reasonbraid-rustdoc').read_bytes() == b'reasonbraid-rustdoc-v1\n'
    assert not (SOURCE.parent / '.xtask-api.lock').exists()
    assert pin((ROOT / bank['sentinel']['path']).read_bytes()) == bank['sentinel']['pin']
    assert all(not (ROOT / name).exists() for name in bank['stale_probes'])
    manifests = {label: {name: pin(data) for name, data in files.items()}
                 for label, files in [('source', source), ('publication', publication), ('book', book)]}
    assert manifests == json.loads((OUT / 'artifact_manifests.json').read_text())
    assert manifest(OUT / 'artifact') == book
    report = dict(returncode=0, files={key: len(value) for key, value in manifests.items()},
                  libraries=len(inventory), local_references=checked, bad_references=bad,
                  external_schemes=schemes, graph_faults=graph_faults, prune_faults=prune_faults,
                  caller_faults=caller_faults, coverage_faults=coverage_faults,
                  adjudication=adjudication(source), prior_page_target_coverage_preserved=True,
                  raw=pin(raw), bank=pin((OUT / 'inputs.json').read_bytes()),
                  manifest=pin((OUT / 'artifact_manifests.json').read_bytes()),
                  producer=pin(Path(__file__).read_bytes()),
                  scope='complete default library file graph/local targets/rendered source and file-link coverage; no all-fragment/browser/remote/SDK or cross-run byte claim')
    if args.final:
        for name in ('qualification_tool_result.json', 'close_tool_result.json'):
            actual = json.loads((OUT / name).read_text())
            assert actual['exit_code'] == 0 and actual['consumed'] is True
        closed = json.loads((OUT / 'native_closed.json').read_text())
        assert closed['returncode'] == 0 and not closed['remaining'] and closed['writer_lock_absent'] is True
        report['native_closed'] = pin((OUT / 'native_closed.json').read_bytes())
    with (OUT / ('final_verified.json' if args.final else 'verified.json')).open('x') as output:
        output.write(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
