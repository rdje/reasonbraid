"""DOC0304: qualify the bounded output-root repair without rewriting attempt one."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
from urllib.parse import urlsplit, unquote
import json
import os
import posixpath
import re
import runpy
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[4]
ART = ROOT / 'docs/tasks/artifacts/peer-collab'
BASE = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
OUT = BASE / 'candidate'
VERIFY = runpy.run_path(str(ART / 'prune_window_reference_verify.py'))
GRAPH = VERIFY['GRAPH']
PIN = VERIFY['pin']
MANIFEST = VERIFY['manifest']
CODE = 'crates/reasonbraid-xtask/src/api_reference.rs'
TEST = 'crates/reasonbraid-xtask/tests/api_reference_commands.rs'
ANNEX = 'docs/book/src/annex-building.md'
INDEX = 'docs/book/src/book-index.md'
PATCH = b'''    // Rustdoc discovers local cross-crate links from existing output roots.
    // Prepare every selected library before Cargo chooses a rendering order.
    create_directory(&doc)
        .map_err(|error| format!("create API documentation directory: {error}"))?;
    for library in &libraries {
        create_directory(&doc.join(&library.target))
            .map_err(|error| format!("create API library directory: {error}"))?;
    }
'''
NOTE = b'''The complete artifact keeps links between workspace libraries. For example,
the MCP `principal` function links its `GrantSubject` result to the core
authority reference. The generator prepares all selected library output roots
before rendering so these local links are available when a dependent library
is documented first.

'''
OLD_ASSERT = b"    assert not doc.exists(), 'old output must be removed before Cargo'\n"
NEW_ASSERT = b"    assert doc.is_dir(), 'selected library roots must exist before Cargo'\n    assert sorted(path.name for path in doc.iterdir()) == ['alpha_api', 'beta_api']\n    assert all(path.is_dir() and not any(path.iterdir()) for path in doc.iterdir())\n"
OLD_MKDIR = b'        (doc/target).mkdir(parents=True)\n'
NEW_MKDIR = b'        (doc/target).mkdir(parents=True, exist_ok=True)\n'


def save(name, value):
    (OUT / name).write_text(json.dumps(value, indent=2) + '\n')


def inverse(code, test, old_code, old_test):
    assert code.count(PATCH) == 1 and code.replace(PATCH, b'', 1) == old_code
    assert test.count(NEW_ASSERT) == test.count(NEW_MKDIR) == 1
    assert test.replace(NEW_ASSERT, OLD_ASSERT, 1).replace(NEW_MKDIR, OLD_MKDIR, 1) == old_test


def counts(files):
    result = Counter()
    for name, data in files.items():
        if not name.endswith('.html') or name == 'index.html':
            continue
        for attribute, raw in GRAPH['Flat'](data.decode()).refs:
            url = urlsplit(raw)
            if url.scheme or url.netloc or not url.path:
                continue
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), unquote(url.path)))
            if url.path.endswith('/'):
                target = posixpath.join(target, 'index.html')
            result[(name, attribute, target)] += 1
    return result


def missing(old, new):
    return counts(old) - counts(new)


def verify_bank():
    bank = json.loads((OUT / 'inputs.json').read_text())
    VERIFY['verify_inputs'](bank)
    return bank


def prepare():
    assert not OUT.exists(), 'retain any earlier candidate'
    original = json.loads((BASE / 'inputs.json').read_text())
    final = json.loads((BASE / 'final_verified.json').read_text())
    probe = json.loads((BASE / 'link_probe/probe_result.json').read_text())
    tool = json.loads((BASE / 'link_probe/tool_result.json').read_text())
    assert final['returncode'] == probe['returncode'] == tool['exit_code'] == 0 and tool['consumed'] is True
    assert probe['cases']['unseeded']['token_links'] == 0 and probe['cases']['seeded']['token_links'] == 2
    assert PIN((ART / 'prune_window_reference_link_probe.py').read_bytes()) == probe['producer']
    before = {name: subprocess.check_output(['git', 'show', original['base'] + ':' + name], cwd=ROOT)
              for name in (CODE, TEST)}
    code, test = ((ROOT / name).read_bytes() for name in (CODE, TEST))
    inverse(code, test, before[CODE], before[TEST])
    source_faults = []
    for label, changed in [('outside_patch', code + b'\n'), ('missing_patch', code.replace(PATCH, b'', 1))]:
        try:
            inverse(changed, test, before[CODE], before[TEST])
        except AssertionError:
            source_faults.append(label)
        else:
            raise AssertionError('missed source fault ' + label)
    bank = deepcopy(original)
    for name, expected in original['code_inputs'].items():
        current = PIN((ROOT / name).read_bytes())
        if name not in (CODE, TEST):
            assert current == expected, name
        bank['code_inputs'][name] = current
    assert CODE in bank['code_inputs'] and TEST in bank['code_inputs']
    publication_changed = []
    for name, expected in original['publication_inputs'].items():
        raw = (ROOT / name).read_bytes()
        if PIN(raw) != expected:
            publication_changed.append(name)
            assert name in (ANNEX, INDEX), name
        bank['publication_inputs'][name] = PIN(raw)
    annex = (ROOT / ANNEX).read_bytes()
    assert annex.count(NOTE) == 1 and PIN(annex.replace(NOTE, b'', 1)) == original['publication_inputs'][ANNEX]
    assert set(publication_changed) == {ANNEX, INDEX}
    subprocess.run(['python3', '-B', 'scripts/project_env.py', 'python3', '-B',
                    'scripts/build_book_pages.py', '--check'], cwd=ROOT, check=True)
    saved = json.loads((BASE / 'artifact_manifests.json').read_text())
    for label, path in [('source', ROOT / 'target/api-reference-build/doc'), ('book', ROOT / 'docs/book/book'),
                        ('book', BASE / 'artifact')]:
        assert {n: PIN(d) for n, d in MANIFEST(path).items()} == saved[label]
    previous = MANIFEST(BASE / 'before/source')
    assert {n: PIN(d) for n, d in previous.items()} == original['before']['source']
    current = MANIFEST(ROOT / 'target/api-reference-build/doc')
    lost = missing(previous, current)
    assert sum(lost.values()) == 143
    assert all(target in current for _, _, target in lost)
    OUT.mkdir()
    original_names = ['inputs.json', 'docs_result.json', 'docs_tool_result.json', 'final_verified.json',
                      'native_closed.json', 'artifact_manifests.json', 'link_probe/probe_result.json',
                      'link_probe/tool_result.json', 'link_probe/commands.json', 'link_probe/population.json']
    for name in original_names:
        path = BASE / name
        bank['prior_qualified'][path.relative_to(ROOT).as_posix()] = PIN(path.read_bytes())
    for name in ('prune_window_reference_candidate.py', 'prune_window_reference_link_probe.py'):
        path = ART / name
        bank['producers'][path.relative_to(ROOT).as_posix()] = PIN(path.read_bytes())
    sentinel = ROOT / 'target/api-reference-build/doc0304-candidate-compiler-preservation.txt'
    with sentinel.open('xb') as stream:
        stream.write(b'preserve compiler cache during selected-root repair\n')
    probes = [ROOT / 'target/api-reference-build/doc/__stale_doc0304_candidate',
              ROOT / 'docs/book/book/api/__stale_doc0304_candidate']
    for path in probes:
        path.mkdir()
        (path / 'index.html').write_text('owned candidate stale probe\n')
    bank['prior_sentinel'] = original['sentinel']
    bank['sentinel'] = dict(path=sentinel.relative_to(ROOT).as_posix(), pin=PIN(sentinel.read_bytes()))
    bank['stale_probes'] = [p.relative_to(ROOT).as_posix() for p in probes]
    bank['candidate_scope'] = dict(code=[CODE, TEST], publication=publication_changed,
                                   code_inverse=source_faults, original_attempt_retained=True)
    save('inventory.json', bank['libraries'])
    save('inputs.json', bank)
    save('baseline_link_loss.json', dict(returncode=0, missing_occurrences=sum(lost.values()),
                                       pages=len({key[0] for key in lost}),
                                       missing=[dict(page=p, attribute=a, target=t, count=c)
                                                for (p, a, t), c in sorted(lost.items())],
                                       fragment_line_shifts_collapsed=True,
                                       source_faults=source_faults))
    print(json.dumps(dict(returncode=0, code_inputs=len(bank['code_inputs']),
                          publication_inputs=len(bank['publication_inputs']),
                          changed_code=[CODE, TEST], changed_publication=publication_changed,
                          original_missing_links=sum(lost.values()), source_faults=source_faults)))


def adapt(name, final=False):
    module = runpy.run_path(str(ART / ('prune_window_reference_' + name + '.py')))
    function = module['main']
    function.__globals__['OUT'] = OUT
    argv = sys.argv
    sys.argv = [str(ART / ('prune_window_reference_' + name + '.py'))] + (['--final'] if final else [])
    try:
        result = function()
        assert result in (None, 0), result
    finally:
        sys.argv = argv


def rust():
    bank = verify_bank()
    environment = dict(os.environ, **bank['environment'])
    environment.pop('CARGO_BUILD_TARGET', None)
    results, cohort = [], {}
    save('rust_started.json', dict(driver_pid=os.getpid(), bank=PIN((OUT / 'inputs.json').read_bytes())))
    commands = [('strict', ['cargo', 'clippy', '--locked', '-p', 'reasonbraid-xtask', '--all-targets', '--', '-D', 'warnings']),
                ('tests', ['cargo', 'test', '--locked', '-p', 'reasonbraid-xtask']),
                ('fmt', ['cargo', 'fmt', '--all', '--', '--check'])]
    for label, command in commands:
        assert not (OUT / (label + '.log')).exists()
        start = time.monotonic()
        with (OUT / (label + '.log')).open('wb') as log:
            child = subprocess.Popen(command, cwd=ROOT, env=environment, stdout=log, stderr=subprocess.STDOUT)
            while True:
                rows = [line.split(None, 10) for line in subprocess.check_output(
                    ['ps', '-axo', 'pid=,ppid=,pgid=,lstart=,stat=,time=,comm='], text=True).splitlines()]
                assert any(int(row[0]) == os.getpid() for row in rows)
                ids = {os.getpid(), child.pid}
                while True:
                    expanded = ids | {int(row[0]) for row in rows if int(row[1]) in ids}
                    if expanded == ids:
                        break
                    ids = expanded
                for row in rows:
                    if int(row[0]) in ids:
                        cohort[f'{row[0]}:{" ".join(row[3:8])}'] = row
                save('rust_native_cohort.json', cohort)
                if child.poll() is not None:
                    break
                time.sleep(5)
        result = dict(label=label, command=command, returncode=child.wait(),
                      elapsed_seconds=time.monotonic() - start,
                      raw=PIN((OUT / (label + '.log')).read_bytes()))
        results.append(result)
        save('rust_results.json', results)
        print(json.dumps(result), flush=True)
        assert result['returncode'] == 0
    verify_bank()


def verify(final=False):
    bank = verify_bank()
    adapt('verify', final)
    tool = json.loads((OUT / 'rust_tool_result.json').read_text())
    assert tool['exit_code'] == 0 and tool['consumed'] is True
    assert json.loads((OUT / 'rust_started.json').read_text())['bank'] == PIN((OUT / 'inputs.json').read_bytes())
    gates = json.loads((OUT / 'rust_results.json').read_text())
    assert [g['label'] for g in gates] == ['strict', 'tests', 'fmt']
    for gate in gates:
        raw = (OUT / (gate['label'] + '.log')).read_bytes()
        assert gate['returncode'] == 0 and gate['raw'] == PIN(raw)
        assert not re.search(rb'^(?:warning|error)(?:\[|:)', raw, re.M)
    expected = set()
    for directory in ('src', 'tests'):
        for path in (ROOT / 'crates/reasonbraid-xtask' / directory).glob('*.rs'):
            prefix = path.stem + '::tests::' if directory == 'src' else ''
            expected.update(prefix + name for name in re.findall(r'#\[test\]\s*fn\s+(\w+)', path.read_text()))
    actual = re.findall(r'^test (\S+) \.\.\. (\w+).*$', (OUT / 'tests.log').read_text(), re.M)
    assert len(expected) == 11 and len(actual) == len(expected)
    assert {name for name, _ in actual} == expected and all(verdict == 'ok' for _, verdict in actual)
    previous = MANIFEST(BASE / 'before/source')
    original = json.loads((BASE / 'inputs.json').read_text())
    assert {n: PIN(d) for n, d in previous.items()} == original['before']['source']
    original_manifests = json.loads((BASE / 'artifact_manifests.json').read_text())
    assert {n: PIN(d) for n, d in MANIFEST(BASE / 'artifact').items()} == original_manifests['book']
    current = MANIFEST(ROOT / 'target/api-reference-build/doc')
    assert not missing(previous, current), 'cross-crate page/target coverage regressed'
    faults = []
    name = 'reasonbraid_mcp/fn.principal.html'
    href = b'../reasonbraid_core/authority/enum.GrantSubject.html'
    for label, replacement in [('unlinked_type', b'#unlinked'),
                               ('wrong_existing_type', b'../reasonbraid_core/authority/enum.GrantAction.html')]:
        candidate = dict(current)
        assert candidate[name].count(b'href="' + href + b'"') == 1
        candidate[name] = candidate[name].replace(b'href="' + href + b'"', b'href="' + replacement + b'"')
        assert not GRAPH['navigation'](candidate)[1]
        assert missing(previous, candidate)
        faults.append(label)
    prior = bank['prior_sentinel']
    assert PIN((ROOT / prior['path']).read_bytes()) == prior['pin']
    report = dict(returncode=0, source_inputs=len(bank['code_inputs']), publication_inputs=len(bank['publication_inputs']),
                  exact_xtask_tests=sorted(expected), gates=gates,
                  restored_prior_link_coverage=True, original_missing_occurrences=143,
                  link_faults=faults, original_artifact_and_inputs_retained=True,
                  scope='original full graph/source controls plus per-page local file-link coverage; fragments collapsed, no all-fragment/browser/remote claim',
                  producer=PIN(Path(__file__).read_bytes()), bank=PIN((OUT / 'inputs.json').read_bytes()))
    if final:
        closed = json.loads((OUT / 'combined_closed.json').read_text())
        assert closed['returncode'] == 0 and not closed['rust_remaining']
        report['combined_closed'] = PIN((OUT / 'combined_closed.json').read_bytes())
    save('candidate_final_verified.json' if final else 'candidate_verified.json', report)
    print(json.dumps(report, indent=2))


def close():
    adapt('close')
    rows = [line.split(None, 10) for line in (OUT / 'closure_ps.txt').read_text().splitlines()]
    live = {f'{r[0]}:{" ".join(r[3:8])}' for r in rows}
    cohort = json.loads((OUT / 'rust_native_cohort.json').read_text())
    remaining = sorted(set(cohort) & live)
    assert not remaining
    report = dict(returncode=0, rust_sampled_identities_absent=len(cohort), rust_remaining=remaining,
                  docs_closure=PIN((OUT / 'native_closed.json').read_bytes()))
    save('combined_closed.json', report)
    print(json.dumps(report))


if __name__ == '__main__':
    mode = sys.argv[1]
    {'prepare': prepare, 'rust': rust, 'run': lambda: adapt('run'),
     'verify': verify, 'close': close, 'final': lambda: verify(True)}[mode]()
