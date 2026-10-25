"""R0759: prove bounded source changes and refuse copied source faults."""
from pathlib import Path
import hashlib
import json
import re
import subprocess


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
PROOF = OUT / 'source_checks'
NODE = 'crates/reasonbraid-server/src/authority/node_admin.rs'
API = 'crates/reasonbraid-server/src/api.rs'
AUTHORITY = 'crates/reasonbraid-server/src/authority.rs'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement.rs'
FUNCTION = b'pub(crate) async fn adjudicate_ambiguous_attempt_in_one_transaction('
PRUNE = b'pub(crate) async fn prune_node_inbox_in_one_transaction('
NOW = b'            let at = tx.database_now().await?;'
DOC = b'/// Adjudicate one OPEN ambiguous attempt in ONE shared-guard transaction'
APPEND = b'\n#[path = "support/admin_adjudication_retirement.rs"]\nmod admin_adjudication_retirement;\n'


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def import_parts(raw):
    matches = list(re.finditer(rb'use super::transaction::\{([^}]+)\};', raw))
    assert len(matches) == 1
    match = matches[0]
    names = [name.strip() for name in match[1].split(b',') if name.strip()]
    return raw[:match.start()] + b'TRANSACTION_IMPORT' + raw[match.end():], names


def check(original, current, original_cases, formatted_fixture):
    old, new = original[NODE], current[NODE]
    old_start, new_start = old.index(FUNCTION), new.index(FUNCTION)
    old_now, new_now = old.index(NOW, old_start), new.index(NOW, new_start)
    old_doc, new_doc = old.index(DOC), new.index(DOC)
    error = new.index(b'pub(crate) enum AdjudicationError')
    error_start = new.rfind(b'/// Calling-role refusals', 0, error)
    assert error_start >= 0
    old_prefix, old_imports = import_parts(old[:old_doc])
    new_prefix, new_imports = import_parts(new[:error_start])
    assert old_prefix == new_prefix, 'preceding writers changed'
    assert old_imports.count(b'transact') == 1
    assert new_imports == [name for name in old_imports if name != b'transact'], 'imports changed'
    assert old[old_now:] == new[new_now:], 'admitted body or following writers changed'

    prune_error = old.index(b'/// Prune calling-role refusals')
    prune_error_end = old.index(b'// PostgreSQL', prune_error)
    expected_error = old[prune_error:prune_error_end]
    expected_error = expected_error.replace(b'/// Prune calling-role', b'/// Calling-role', 1)
    expected_error = expected_error.replace(b'PruneError', b'AdjudicationError')
    assert new[error_start:new_doc] == expected_error, 'private error contract changed'
    added_doc = (b'/// Target and distinct caller scopes remain Shared through commit. Binding and\n'
                 b'/// retirement are rechecked after waits before admission, within one total budget.\n')
    assert new[new_doc:new_start] == old[old_doc:old_start] + added_doc, 'documentation changed'

    prune_start = old.index(PRUNE)
    prune_open = old.index(b'{', prune_start) + 1
    template = old[prune_open:old.index(NOW, prune_start)]
    template = template.replace(b'PruneError', b'AdjudicationError')
    clones = (b'    let node_id = node_id.to_owned();\n'
              b'    let attempt_id = attempt_id.to_owned();\n'
              b'    let verdict = verdict.to_owned();\n'
              b'    let submitted_reason = submitted_reason.to_owned();\n')
    assert template.count(b'    let node_id = node_id.to_owned();\n') == 1
    template = template.replace(b'    let node_id = node_id.to_owned();\n', clones, 1)
    header = old[old_start:old.index(b'{', old_start) + 1]
    header = header.replace(b'AuthorityTransactionError', b'AdjudicationError', 1)
    assert new[new_start:new_now] == header + template, 'caller wrapper differs from qualified pattern'

    api = current[API]
    start = api.index(b'impl From<authority::AdjudicationError> for ControlApiError {')
    end = api.index(b'impl From<ApplyError> for ControlApiError {', start)
    assert api[:start] + api[end:] == original[API], 'HTTP handler or sibling conversion changed'
    expected_conversion = original[API][original[API].index(b'impl From<authority::PruneError>'):]
    expected_conversion = expected_conversion[:expected_conversion.index(b'impl From<ApplyError>')]
    assert api[start:end] == expected_conversion.replace(b'PruneError', b'AdjudicationError')

    marker = b'pub(crate) use node_admin::{'
    old_exports, new_exports = original[AUTHORITY], current[AUTHORITY]
    a, b = old_exports.index(marker), new_exports.index(marker)
    x, y = old_exports.index(b'};', a), new_exports.index(b'};', b)
    assert old_exports[:a] == new_exports[:b] and old_exports[x:] == new_exports[y:]
    names = lambda data: [name.strip() for name in data.split(b',') if name.strip()]
    old_names = names(old_exports[a + len(marker):x])
    new_names = names(new_exports[b + len(marker):y])
    assert new_names.count(b'AdjudicationError') == 1
    new_names.remove(b'AdjudicationError')
    assert old_names == new_names, 'sibling re-export changed'
    assert current[MAIN] == original[MAIN] + APPEND, 'ordinary registration changed'
    assert current[MODULE].startswith(original_cases), 'original four cases changed'
    assert current[MODULE] == formatted_fixture, 'Shared fixture projection changed'
    return {'admitted_body_and_following_writers': pin(old[old_now:]),
            'original_four_cases': pin(original_cases), 'formatted_fixture': pin(formatted_fixture)}


def main():
    assert not PROOF.exists()
    PROOF.mkdir(mode=0o700)
    source = Path(__file__).read_bytes()
    (PROOF / 'producer.py').write_bytes(source)
    original = {name: (OUT / 'original_tree' / name).read_bytes() for name in (NODE, API, AUTHORITY, MAIN)}
    current = {name: (ROOT / name).read_bytes() for name in (*original, MODULE)}
    original_cases = (OUT / 'original_four_cases.rs').read_bytes()
    formatted = PROOF / 'expected_fixture.rs'
    formatted.write_bytes((OUT / 'fixture_unformatted.rs').read_bytes())
    result = subprocess.run(['rustfmt', '--edition', '2021', formatted.relative_to(ROOT).as_posix()],
                            cwd=ROOT, capture_output=True)
    (PROOF / 'rustfmt.log').write_bytes(result.stdout + result.stderr)
    assert result.returncode == 0
    expected = formatted.read_bytes()
    facts = check(original, current, original_cases, expected)
    mutations = []
    for label in ('preceding', 'body', 'following', 'caller_mode', 'http_handler',
                  'reexport', 'ordinary_test', 'original_case', 'shared_suffix'):
        changed = dict(current)
        if label == 'preceding':
            changed[NODE] = changed[NODE].replace(b'//! Node administration', b'//! Altered administration', 1)
        elif label == 'body':
            changed[NODE] = changed[NODE].replace(b'SET operator_verdict = $3', b'SET operator_verdict = $4', 1)
        elif label == 'following':
            changed[NODE] = changed[NODE].replace(b'fn checked_prune_cutoff(', b'fn changed_prune_cutoff(', 1)
        elif label == 'caller_mode':
            start = changed[NODE].index(FUNCTION)
            tail = changed[NODE][start:]
            tail = tail.replace(b'.map(|scope| (*scope, GuardMode::Shared))',
                                b'.map(|scope| (*scope, GuardMode::Exclusive))', 1)
            changed[NODE] = changed[NODE][:start] + tail
        elif label == 'http_handler':
            start = changed[API].index(b'async fn adjudicate_ambiguous_attempt(')
            tail = changed[API][start:].replace(b'applied_by_node: false,', b'applied_by_node: true,', 1)
            changed[API] = changed[API][:start] + tail
        elif label == 'reexport':
            changed[AUTHORITY] = changed[AUTHORITY].replace(b'AdjudicationResult,', b'', 1)
        elif label == 'ordinary_test':
            match = re.search(rb'#\[tokio::test\]\s*async fn (\w+)\(', changed[MAIN])
            assert match
            changed[MAIN] = changed[MAIN][:match.start(1)] + b'changed_ordinary_test' + changed[MAIN][match.end(1):]
        elif label == 'original_case':
            changed[MODULE] = changed[MODULE].replace(b'run(Order::Live).await;', b'run(Order::FreshRetired).await;', 1)
        else:
            changed[MODULE] = changed[MODULE].replace(b'ADMIN_ADJUDICATION_SHARED_JSON', b'CHANGED_SHARED_JSON', 1)
        assert changed != current
        try:
            check(original, changed, original_cases, expected)
        except AssertionError:
            mutations.append(label)
        else:
            raise AssertionError('copied source fault accepted: ' + label)
    inputs = json.loads((OUT / 'original_inputs.json').read_text())
    altered = []
    for name, before in inputs['inputs'].items():
        actual = pin((ROOT / name).read_bytes())
        if actual != before:
            altered.append(name)
    assert set(altered) == set(original)
    assert Path(__file__).read_bytes() == source
    report = {'returncode': 0, **facts, 'changed_original_inputs': sorted(altered),
              'source_faults': mutations, 'producer': pin(source),
              'scope': 'bounded source preservation and copied faults; native repair outcomes pending'}
    (PROOF / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
