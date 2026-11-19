"""R0758 source inverse, matched-fixture identity and public archive replay."""
from copy import deepcopy
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile

import prune_window_repair_prepare as capture
import prune_window_archive_source as archive_source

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


def producer_inputs():
    return dict(capture.capture_sources(),
        **{Path(__file__).relative_to(ROOT).as_posix(): pin(Path(__file__).read_bytes())})


def replay(originals, expanded_main, matched, archive, proof):
    archive_path = archive_source.archive_path(ROOT, archive)
    if proof.exists() or proof.is_symlink():
        raise ValueError('fresh copied source replay directory required')
    archive_source.output_path(ROOT, proof.relative_to(ROOT))
    (proof / Path(MODULE).parent).mkdir(parents=True)
    (proof / TEST).write_bytes(originals[TEST])
    rows = []
    for index, flags in enumerate((['--check'], [], ['--reverse', '--check'], ['--reverse'])):
        command = ['git', 'apply', *flags, '--directory=' + proof.relative_to(ROOT).as_posix(),
                   archive_path.relative_to(ROOT).as_posix()]
        result = subprocess.run(command, cwd=ROOT, env=archive_source.recipe.driver.support.environment(ROOT),
                                capture_output=True, timeout=30)
        prefix = proof.parent / ('source-replay-' + str(index))
        for label, body in (('stdout', result.stdout), ('stderr', result.stderr)):
            prefix.with_suffix('.' + label + '.log').write_bytes(body)
        rows.append(dict(command=command, returncode=result.returncode,
                         stdout=result.stdout.decode(), stderr=result.stderr.decode()))
        (proof.parent / 'source_replay.json').write_text(json.dumps(rows, indent=2) + '\n')
        assert result.returncode == 0, result.stderr
        paths = list(proof.rglob('*'))
        assert not any(path.is_symlink() for path in paths)
        actual = {path.relative_to(proof).as_posix(): path.read_bytes() for path in paths if path.is_file()}
        expected = {TEST: originals[TEST]} if index in (0, 3) else {TEST: expanded_main, MODULE: matched}
        assert actual == expected, 'complete copied replay source extent/bytes changed'
    return rows


def falsify(sources, originals, matched):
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
    return faults


def fresh_output(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh source identity receipt required; preserve existing custody')
    return output


def current_capture():
    original = json.loads((OUT / 'original_inputs.json').read_text())
    if not {'archive', 'matched_original_module', 'archive_source_inputs'} <= original.keys():
        raise ValueError('current source-derived repair capture required; preserve old native banks')
    regeneration = json.loads((OUT / 'archive_source_regeneration.json').read_text())
    capture.verify_capture(original, regeneration)
    return {'qualified': True, 'archive': original['archive'],
            'matched_original_module': original['matched_original_module'], 'archive_source': regeneration}


def identity(destination, *, from_git):
    prepared = None
    if not from_git:
        previous = ROOT / Path(destination)
        if previous.exists() or previous.is_symlink():
            raise ValueError('fresh source identity receipt required; preserve existing custody')
        prepared = current_capture()
    output = fresh_output(destination)
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-identity-'))
    receipt = {'qualified': False, 'work': work.relative_to(ROOT).as_posix(),
               'scope': 'Source inverse/eight copied faults and copied Git replay only; no Rust compilation, '
                        'PostgreSQL, full native seal or runtime qualification.'}
    try:
        producers = producer_inputs()
        receipt['producer_inputs'] = producers
        if from_git:
            prepared = capture.source_only((work / 'capture.json').relative_to(ROOT))
            receipt['capture'] = prepared
            driver = archive_source.recipe.driver
            before = driver.resolve(ROOT, 'REASONBRAID-DOC-0302')
            after = driver.resolve(ROOT, 'REASONBRAID-REPAIR-0758')
            originals = {name: driver.GitSources(ROOT, before).read(name) for name in (API, ADMIN, TEST)}
            sources = {name: driver.GitSources(ROOT, after).read(name) for name in (API, ADMIN, TEST, MODULE)}
            receipt['source_pair'] = {'before': {'unit': 'REASONBRAID-DOC-0302', 'revision': before},
                                      'after': {'unit': 'REASONBRAID-REPAIR-0758', 'revision': after}}
        else:
            receipt['capture'] = prepared
            originals = {name: git('show', BASE + ':' + name) for name in (API, ADMIN, TEST)}
            sources = {name: (ROOT / name).read_bytes() for name in (API, ADMIN, TEST, MODULE)}
            receipt['source_pair'] = {'before': {'revision': BASE}, 'after': 'current checkout'}
        reconstruction = prepared['archive_source']['source_reconstruction']
        assert pin(originals[TEST]) == reconstruction['before'][TEST]
        assert pin(sources[TEST]) == reconstruction['after'][TEST]
        matched = archive_source.archive_path(ROOT, prepared['matched_original_module']).read_bytes()
        verified = check(sources, originals, matched)
        faults = falsify(sources, originals, matched)
        operations = replay(originals, sources[TEST], matched, prepared['archive'], work / 'source_replay')
        if producer_inputs() != producers:
            raise ValueError('source identity producers changed during verification')
        receipt.update(verified, returncode=0, copied_faults=faults, public_git_operations=operations,
                       sources={name: pin(data) for name, data in sources.items()},
                       original_sources={name: pin(data) for name, data in originals.items()},
                       producer=pin(Path(__file__).read_bytes()), qualified=True)
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--from-git', metavar='target/FRESH/source.json')
    args = parser.parse_args(arguments)
    try:
        if args.from_git is not None:
            print(json.dumps(identity(args.from_git, from_git=True), sort_keys=True))
        else:
            identity((OUT / 'source_identity.json').relative_to(ROOT), from_git=False)
            print('Exact HTTP tokens/caller+SQL inverse/matched seven-case fixture; eight source faults/four public Git ops0')
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'prune-window source identity refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
