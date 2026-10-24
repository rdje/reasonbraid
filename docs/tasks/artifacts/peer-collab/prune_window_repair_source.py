"""R0758 source inverse, matched-fixture identity and public archive replay."""
from copy import deepcopy
from pathlib import Path
import hashlib
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_window_r0758/repair'
BASE = '8948249acc59898d52f86aa0d8b7e65640a2c6ca'
ART = 'docs/tasks/artifacts/peer-collab/'
API = 'crates/reasonbraid-server/src/api.rs'
ADMIN = 'crates/reasonbraid-server/src/authority/node_admin.rs'
TEST = 'crates/reasonbraid-server/tests/node_inbox.rs'
MODULE = 'crates/reasonbraid-server/tests/support/prune_window.rs'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def without_docs(data):
    return b'\n'.join(line for line in data.split(b'\n') if not line.lstrip().startswith(b'///'))


def check(sources, originals, matched):
    assert without_docs(sources[API]) == without_docs(originals[API]), 'HTTP/type tokens changed'
    current, old = sources[ADMIN], originals[ADMIN]
    start = current.index(b"// PostgreSQL's finite timestamp floor")
    end = current.index(b'/// Prune eligible inbox rows', start)
    helper = current[start:end]
    assert b'const MIN_PRUNE_CUTOFF_UNIX_SECONDS: i64 = -210_866_803_200;' in helper
    assert b'Duration::try_seconds(min_age_seconds)' in helper
    assert b'.checked_sub_signed(age)' in helper
    assert b'.filter(|cutoff| cutoff.timestamp() >= MIN_PRUNE_CUTOFF_UNIX_SECONDS)' in helper
    assert b'return Err("min_age_seconds must be >= 0")' in helper
    assert b'.ok_or(UNSUPPORTED_PRUNE_WINDOW)' in helper
    assert b'Duration::seconds(' not in helper
    current = current[:start] + current[end:]
    tests = current.index(b'\n#[cfg(test)]\nmod prune_window_tests {')
    assert b'floor.to_rfc3339()' in current[tests:] and b'Duration::microseconds(1)' in current[tests:]
    current = current[:tests]
    operation = b'            let operation = AdministrativeOperation::NodeInboxPrune'
    old_start = old.index(b'            if min_age_seconds < 0', old.index(b'pub(crate) async fn prune_node_inbox_in_one_transaction'))
    old_end = old.index(operation, old_start)
    new_start = current.index(b'            let cutoff = match checked_prune_cutoff(at, min_age_seconds)')
    new_end = current.index(operation, new_start)
    expected = b'''            let cutoff = match checked_prune_cutoff(at, min_age_seconds) {
                Ok(cutoff) => cutoff,
                Err(detail) => {
                    return Ok(InboxAdministration {
                        record_id,
                        effected_at: at,
                        result: PruneResult::InvalidWindow(detail.to_owned()),
                    });
                }
            };
'''
    assert current[new_start:new_end] == expected
    inverse = current[:new_start] + old[old_start:old_end] + current[new_end:]
    assert without_docs(inverse) == without_docs(old), 'caller/admission/retention/effect source drift'
    for text, begin, end_marker in [
        (sources[API], b'/// The `POST /v1/nodes/inbox/prune` body', b'// \xe2\x94\x80\xe2\x94\x80 Node revocation'),
        (sources[ADMIN], b'pub enum PruneResult', b'/// One admitted inbox administration'),
    ]:
        body = text[text.index(begin):text.index(end_marker, text.index(begin))]
        assert b'two classes' not in body and b'TWO classes' not in body and b'both classes' not in body
    assert sources[TEST] == originals[TEST].replace(
        b'#[path = "support/cleanup.rs"]\nmod pg_cleanup;\n',
        b'#[path = "support/cleanup.rs"]\nmod pg_cleanup;\n\n#[path = "support/prune_window.rs"]\nmod prune_window;\n')
    module = sources[MODULE]
    # The fixture, probes, requests and all seven original test assertions survive.
    module = module.replace(b'//! Matched prune-window controls, promoted from DOC0302 for R0758.',
                            b'//! Temporary matched HTTP window controls for DOC0302; archive before running.', 1)
    appended = module.index(b'\n#[tokio::test]\nasync fn h_supported_bc_window()')
    assert b'async fn i_store_boundary_codec()' in module[appended:]
    module = module[:appended].rstrip() + b'\n'
    helper_start = module.index(b'fn assert_receipts_and_state(')
    helper_end = module.index(b'#[tokio::test]\nasync fn a_negative()', helper_start)
    module = module[:helper_start] + module[helper_end:]
    module = module.replace(b'    assert_receipts_and_state(&observation, desired_status);\n', b'', 1)
    before = matched[matched.index(b'    println!(\n        "PRUNE_WINDOW_JSON'):matched.index(b'    assert_eq!(recovery')]
    after = module[module.index(b'    let observation = json!'):module.index(b'    assert_eq!(recovery')]
    def payload(data):
        first = data.index(b'json!({"case":')
        last = data.index(b'"recovered": recovered})', first) + len(b'"recovered": recovered})')
        return [line.lstrip() for line in data[first:last].splitlines()]
    assert payload(before) == payload(after), 'snapshot/request/recovery record changed'
    module = module.replace(after, before, 1)
    assert module == matched, 'matched original module inverse is not exact'
    return dict(api_non_doc_tokens_exact=True, caller_admission_retention_effect_inverse_exact=True,
                matched_original_module=pin(matched), supported_floor=-210866803200)


def replay(originals):
    proof = OUT / 'source_replay'
    log = OUT / 'source_replay.json'
    if proof.exists():
        rows = json.loads(log.read_text())
        assert len(rows) == 4 and all(row['returncode'] == 0 for row in rows)
        assert (proof / TEST).read_bytes() == originals[TEST] and not (proof / MODULE).exists()
        return rows
    (proof / Path(MODULE).parent).mkdir(parents=True)
    (proof / TEST).write_bytes(originals[TEST])
    patch = ART + 'prune_window_original.patch'
    assert (ROOT / patch).read_bytes() == git('show', BASE + ':' + patch)
    rows = []
    for args in [('apply', '--check'), ('apply',), ('apply', '--reverse', '--check'), ('apply', '--reverse')]:
        command = ['git', *args, '--directory=' + proof.relative_to(ROOT).as_posix(), patch]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        rows.append(dict(command=command, returncode=result.returncode, stdout=result.stdout, stderr=result.stderr))
        assert result.returncode == 0, result.stderr
        if args == ('apply',):
            assert (proof / MODULE).read_bytes() == (OUT / 'matched_original_module.rs').read_bytes()
        elif args == ('apply', '--reverse'):
            assert (proof / TEST).read_bytes() == originals[TEST] and not (proof / MODULE).exists()
    log.write_text(json.dumps(rows, indent=2) + '\n')
    return rows


def main():
    originals = {name: git('show', BASE + ':' + name) for name in (API, ADMIN, TEST)}
    sources = {name: (ROOT / name).read_bytes() for name in (API, ADMIN, TEST, MODULE)}
    matched = (OUT / 'matched_original_module.rs').read_bytes()
    replay_rows = replay(originals)
    verified = check(sources, originals, matched)
    faults = []
    for label, name, before, after in [
        ('unchecked_duration', ADMIN, b'Duration::try_seconds(min_age_seconds)', b'Duration::seconds(min_age_seconds)'),
        ('wrong_floor', ADMIN, b'-210_866_803_200;', b'-210_866_803_201;'),
        ('caller_mode', ADMIN, b'GuardMode::Shared', b'GuardMode::Exclusive'),
        ('retention_tenant', ADMIN, b'WHERE node_id = $1 AND tenant_id = $2 \\', b'WHERE node_id = $1 OR tenant_id = $2 \\'),
        ('quarantine', ADMIN, b'AND quarantined_at IS NULL', b'AND quarantined_at IS NOT NULL'),
        ('dto_field', API, b'pub deleted_revoked: i64,', b'pub deleted_revoked: u64,'),
        ('snapshot_field', MODULE, b'"probe_at": probe_at', b'"wrong_probe": probe_at'),
        ('matched_request', MODULE, b'window_case("normal", 60, 200)', b'window_case("normal", 61, 200)'),
    ]:
        changed = deepcopy(sources)
        assert before in changed[name], label
        if label == 'caller_mode':
            offset = changed[name].index(b'pub(crate) async fn prune_node_inbox_in_one_transaction')
            changed[name] = changed[name][:offset] + changed[name][offset:].replace(before, after, 1)
        else:
            changed[name] = changed[name].replace(before, after, 1)
        try: check(changed, originals, matched)
        except (AssertionError, ValueError): faults.append(label)
        else: raise AssertionError('missed source fault ' + label)
    verified.update(returncode=0, copied_faults=faults, public_git_operations=replay_rows,
                    sources={name: pin(data) for name, data in sources.items()},
                    producer=pin(Path(__file__).read_bytes()))
    (OUT / 'source_identity.json').write_text(json.dumps(verified, indent=2) + '\n')
    print('Exact HTTP tokens/caller+SQL inverse/matched seven-case fixture; eight source faults/four public Git ops0')


if __name__ == '__main__':
    main()
