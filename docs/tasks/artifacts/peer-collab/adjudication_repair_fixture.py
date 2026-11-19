"""R0759: preserve the four qualified cases and append Shared compatibility."""
from pathlib import Path
import argparse
import ast
import hashlib
import json
import re
import subprocess
import textwrap
import sys

import expected_registry_sources as registry


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/repair'
BASELINE = ROOT / 'target/peer_adjud_r0759/original'
BASE = 'aa553522c2413e92e2b1c84ea571fd132e52d2c9'
PRUNE = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'
LEXER = 'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement.rs'
EXPECTED = 'target/peer_adjud_r0759/repair/expected.json'
PROFILE = 'adjudication-repaired'
APPEND = b'\n#[path = "support/admin_adjudication_retirement.rs"]\nmod admin_adjudication_retirement;\n'


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def once(text, before, after):
    assert text.count(before) == 1, before
    return text.replace(before, after, 1)


def expected_only(destination):
    receipt = registry.generate(ROOT, destination, PROFILE)
    registry.verified(ROOT, receipt, PROFILE)
    return receipt


def prepare():
    destinations = [ROOT / MODULE, ROOT / EXPECTED, (ROOT / EXPECTED).with_suffix('.receipt.json')]
    destinations += [OUT / name for name in ('fixture_producer.py', 'fixture_unformatted.rs', 'fixture_generation.json')]
    if any(path.exists() or path.is_symlink() for path in destinations):
        raise ValueError('fresh fixture, registry pair and generation evidence required')
    assert json.loads((OUT / 'prepared_original.json').read_text())['returncode'] == 0
    source = (ROOT / PRUNE).read_bytes()
    assert source == subprocess.check_output(['git', 'show', BASE + ':' + PRUNE], cwd=ROOT)
    lexer = (ROOT / LEXER).read_bytes()
    assert lexer == subprocess.check_output(['git', 'show', BASE + ':' + LEXER], cwd=ROOT)
    names = {'mask', 'span', 'block', 'body', 'indent', 'once'}
    nodes = [node for node in ast.parse(lexer).body
             if isinstance(node, ast.FunctionDef) and node.name in names]
    assert {node.name for node in nodes} == names
    namespace = {'re': re, 'textwrap': textwrap}
    exec(compile(ast.Module(body=nodes, type_ignores=[]), LEXER, 'exec'), namespace)

    shared = source.decode()[source.decode().index('async fn hold_shared('):]
    for before, after in (
        ('compatible with prune in every retained scope', 'compatible with adjudication in every retained scope'),
        ('prune-shared-target', 'adjudication-shared-target'),
        ('prune-shared-caller', 'adjudication-shared-caller'),
        ('allowed prune has a receipt', 'allowed adjudication has a receipt'),
        ('ADMIN_PRUNE_SHARED_JSON', 'ADMIN_ADJUDICATION_SHARED_JSON'),
        ('json!({"kind":KIND,"node_id":target.node})',
         'json!({"kind":KIND,"node_id":target.node,"attempt_id":target.attempt})'),
        ('assert!(effect["submitted_reason"].is_null());',
         'assert_eq!(effect["submitted_reason"], "controlled stored-attempt verdict");'),
    ):
        shared = once(shared, before, after)
    routing = '''    let caller_role_tenant: Option<String> = sqlx::query_scalar(
        "SELECT tenant_id FROM agent_roles WHERE role_id=$1",
    )
    .bind(principal)
    .fetch_optional(&pool)
    .await
    .unwrap();
    match case {
        SharedCase::HumanTarget => assert!(caller_role_tenant.is_none()),
        SharedCase::SameRoleTarget => assert_eq!(caller_role_tenant.as_deref(), Some(a.tenant.as_str())),
        SharedCase::ForeignCaller => assert_eq!(caller_role_tenant.as_deref(), Some(b.tenant.as_str())),
    }
'''
    shared = once(shared, '    let issued = match case {', routing + '    let issued = match case {')
    observed = '            "case":format!("{case:?}"), "principal":principal, "tenant":a.tenant,\n'
    shared = once(shared, observed, observed + '            "caller_role_tenant":caller_role_tenant,\n')
    function = namespace['block'](shared, 'async fn compatible_shared(')
    old_tail = function[function.index('    let mut expected = before;'):function.rfind('}')]
    new_tail = '''    assert_eq!(reply.2.as_object().unwrap().len(), 5);
    assert_eq!(reply.2["node_id"], target.node);
    assert_eq!(reply.2["attempt_id"], target.attempt);
    assert_eq!(reply.2["verdict"], "failed_known");
    assert_eq!(reply.2["applied_by_node"], false);
    let at = DateTime::parse_from_rfc3339(record["decided_at"].as_str().unwrap()).unwrap();
    for value in [&reply.2["adjudicated_at"], &after["attempts"][0]["adjudicated_at"]] {
        assert_eq!(DateTime::parse_from_rfc3339(value.as_str().unwrap()).unwrap(), at);
    }
    let mut expected = before;
    let attempts = expected["attempts"].as_array_mut().unwrap();
    assert_eq!(attempts.len(), 1);
    for field in ["operator_verdict", "operator_reason", "operator_record", "adjudicated_at",
                  "closed_at", "closure", "closure_evidence"] {
        assert!(attempts[0][field].is_null());
    }
    attempts[0]["operator_verdict"] = json!("failed_known");
    attempts[0]["operator_reason"] = json!("controlled stored-attempt verdict");
    attempts[0]["operator_record"] = json!(receipt);
    attempts[0]["adjudicated_at"] = after["attempts"][0]["adjudicated_at"].clone();
    assert_eq!(after, expected);
'''
    shared = once(shared, old_tail, new_tail)
    assert 'target.retained_command' not in shared and 'deleted_delivered' not in shared
    original = (OUT / 'original_four_cases.rs').read_bytes()
    expected_prefix = json.loads((OUT / 'prepared_original.json').read_text())['original_four_cases']
    assert pin(original) == expected_prefix
    candidate = original + b'\n' + shared.encode()
    assert candidate.startswith(original)
    tests = re.findall(rb'#\[tokio::test\]\s*async fn (\w+)\(', candidate)
    assert len(tests) == len(set(tests)) == 7
    old_main = subprocess.check_output(['git', 'show', BASE + ':' + MAIN], cwd=ROOT)
    assert (ROOT / MAIN).read_bytes() == old_main
    baseline = json.loads((BASELINE / 'verified.json').read_text())['named_results']
    prior = {name: result for name, result in baseline.items()
             if not name.startswith('admin_adjudication_retirement_baseline::')}
    assert len(baseline) - len(prior) == 4 and len(prior) == 87
    assert set(prior.values()) == {'ok'}
    expected = dict(prior)
    for name in tests:
        expected['admin_adjudication_retirement::' + name.decode()] = 'ok'
    assert len(expected) == 94
    expected_source = expected_only(EXPECTED)
    assert registry.verified(ROOT, expected_source, PROFILE) == expected

    (OUT / 'fixture_producer.py').write_bytes(Path(__file__).read_bytes())
    (OUT / 'fixture_unformatted.rs').write_bytes(candidate)
    (ROOT / MODULE).write_bytes(candidate)
    (ROOT / MAIN).write_bytes(old_main + APPEND)
    report = {'returncode': 0, 'source_template': {'path': PRUNE, **pin(source)},
              'lexer': {'path': LEXER, **pin(lexer)},
              'original_four_cases': pin(original), 'unformatted_candidate': pin(candidate),
              'prior_named_tests': len(prior), 'promoted_lifetime_tests': 4,
              'shared_tests': 3, 'expected_named_tests': len(expected),
              'expected_source': expected_source,
              'scope': 'source-preserving fixture projection and expected registry; native qualification pending'}
    (OUT / 'fixture_generation.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--expected-only', metavar='target/FRESH/expected.json')
    args = parser.parse_args(arguments)
    try:
        if args.expected_only is not None:
            print(json.dumps(expected_only(args.expected_only), sort_keys=True))
        else:
            prepare()
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'adjudication fixture preparation refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
