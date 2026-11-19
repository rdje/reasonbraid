"""DOC0305: specialize only R0747's adjudication branch and four caller orders."""
from pathlib import Path
import ast
import hashlib
import json
import re
import textwrap

from admission_predicate_comparison import GitSources, resolve

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/original'
LEXER_SUBJECT = 'REASONBRAID-DOC-0304 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.3.2):'
LEXER = 'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py'
LEXER_IDENTITY = {'bytes': 9728,
                  'sha256': '4d48e90439526cbfa82ad1533660ca20743dad6802e6f832ef9c5f8b845640cd'}


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def lexer_source():
    revision = resolve(ROOT, LEXER_SUBJECT)
    raw = GitSources(ROOT, revision).read(LEXER)
    if pin(raw) != LEXER_IDENTITY:
        raise ValueError('complete frozen lexer identity changed')
    return raw


def project(source):
    # The frozen lexer is independent of the current prune entry point.
    raw = lexer_source()
    # Reuse only the six pure lexer/block functions. Importing the old module
    # would execute its historical output writes, which is deliberately avoided.
    names = {'mask', 'span', 'block', 'body', 'indent', 'once'}
    nodes = [node for node in ast.parse(raw).body if isinstance(node, ast.FunctionDef) and node.name in names]
    assert {node.name for node in nodes} == names
    namespace = dict(re=re, textwrap=textwrap)
    exec(compile(ast.Module(body=nodes, type_ignores=[]), LEXER, 'exec'), namespace)
    block, body, span, once, indent = (namespace[name] for name in ('block', 'body', 'span', 'once', 'indent'))
    prefix = source[:source.index('#[derive(Clone, Copy, Debug)]\nenum Verb')]
    prefix = prefix.replace('R0747 temporary seven-kind public node-administration retirement baseline.',
                            'DOC0305 current-original adjudication baseline, from R0747.')
    prefix = once(prefix, ' BudgetDimensions,', '')
    prefix = once(prefix, 'use std::sync::Arc;\n\n', '')
    prefix = prefix[:prefix.index('// Explicit stored-fixture ceiling')] + prefix[prefix.index('type Reply ='):]
    pieces = [prefix.rstrip(), 'const KIND: &str = "node_attempt_adjudicate";']
    common_markers = [
        '#[derive(Clone, Copy, Debug)]\nenum Order', 'struct World', 'async fn world(',
        'async fn issue(', 'fn spawn_request(', 'async fn consume(',
        'struct Wait', 'struct HeldTarget', 'async fn hold_target(', 'impl HeldTarget',
        'async fn observe<', 'async fn release_effect(', 'async fn rows(',
        'struct Snapshot', 'async fn snapshot(', 'fn epoch_of(', "fn only_row<'a>(",
    ]
    common = {marker: block(source, marker) for marker in common_markers}
    for marker, value in common.items():
        if marker == 'struct Wait':
            value = '#[derive(Debug, serde::Serialize)]\n' + value
        elif marker == 'struct Snapshot':
            value = '#[derive(Debug, PartialEq, serde::Serialize)]\n' + value
        pieces.append(value)
    held = once(block(source, 'async fn hold_effect('), '    verb: Verb,\n', '')
    pieces.append(once(held, 'verb.kind()', 'KIND'))
    target = block(source, 'struct Target')
    for value in ('    retained_command: String,\n', '    original_reservation: Option<String>,\n'):
        target = once(target, value, '')
    pieces.append(target)
    request = block(source, '    fn request(')
    selected_request = request.split('            Self::Adjudicate => ', 1)[1].rsplit('\n        }', 1)[0].strip().removesuffix(',')
    assert selected_request.startswith('(') and '"verdict":"failed_known"' in selected_request
    pieces.append("fn request(a: &World, target: &Target) -> (&'static str, Value) {\n" + indent(selected_request) + '\n}')
    prepare = block(source, 'async fn prepare_target(')
    start, _, end = span(prepare, '    if matches!(verb, Verb::TokenIssue)')
    initial = once(prepare[prepare.index('{') + 1:start], 'let mut target = Target', 'let target = Target')
    for value in ('        retained_command: format!("work_{}", uuid::Uuid::now_v7()),\n',
                  '        original_reservation: None,\n'):
        initial = once(initial, value, '')
    host = prepare[end:prepare.index('    if matches!(verb, Verb::NodeRevoke)')]
    selected_setup = body(prepare, 'else if matches!(verb, Verb::Adjudicate)')
    pieces.append('async fn prepare_target(pool: &PgPool, a: &World) -> Target {\n' +
                  indent(initial) + '\n' + indent(host) + '\n' + indent(selected_setup) + '\n    target\n}')
    check = block(source, 'fn check_applied(')
    head = check[check.index('{') + 1:check.index('    match verb {')]
    selected_check = body(block(check, '    match verb {'), '        Verb::Adjudicate =>')
    fields = block(check, '    for field in [')
    start, _, end = span(fields, 'let changed = match verb')
    assert fields[end] == ';'
    fields = fields[:start] + 'let changed = field == "attempts";' + fields[end + 1:]
    pieces.append('fn check_applied(t: &Target, before: &Snapshot, after: &Snapshot, reply: &Reply) {\n' +
                  indent(head) + '\n' + indent(selected_check) + '\n' + indent(fields) + '\n}')
    run = block(source, 'async fn run(')
    for old, new in [
        ('run(verb: Verb, order: Order)', 'run(order: Order)'),
        ('prepare_target(&pool, &a, verb)', 'prepare_target(&pool, &a)'),
        ('verb.request(&a, &target)', 'request(&a, &target)'),
        ('hold_effect(&pool, &a, verb)', 'hold_effect(&pool, &a)'),
        ('ADMIN_NODE {verb:?}/{order:?}', 'ADMIN_ADJUDICATION {order:?}'),
        ('verb.kind()', 'KIND'), ('check_applied(verb, &target,', 'check_applied(&target,'),
    ]:
        run = once(run, old, new)
    run, changed_mode = re.subn(r'if matches!\(verb.mode\(\), GuardMode::Exclusive\) \{\s*"FOR NO KEY UPDATE"\s*\} else \{\s*"FOR SHARE"\s*\}', '"FOR SHARE"', run)
    run, changed_epoch = re.subn(r'epoch_of\(&before, &a\.tenant\)\s*\+ if matches!\(verb, Verb::NodeRevoke\) \{\s*1\s*\} else \{\s*0\s*\}', 'epoch_of(&before, &a.tenant)', run)
    assert changed_mode == changed_epoch == 1 and not re.search(r'\bverb\b', namespace['mask'](run))
    line = next(line for line in run.splitlines() if 'eprintln!("ADMIN_ADJUDICATION ' in line)
    observation = '''
    eprintln!(
        "ADMIN_ADJUDICATION_JSON {}",
        json!({
            "order":format!("{order:?}"), "reply":&result, "retirement_reply":&retired,
            "observed":&observed, "writer_finished":writer_finished,
            "writer_wait":writer_wait.as_ref().map(|result| match result {
                Ok(wait) => json!({"ok":wait}),
                Err(error) => json!({"error":error.to_string()}),
            }),
            "before":&before, "during":&during, "after":&after,
        })
    );'''
    run = once(run, line, line + observation)
    for old, count in [('breaker(&client, &base, &path, &b.role, body)', 1),
                       ('spawn_request(&client, &base, &path, &b.role, body)', 2)]:
        assert run.count(old) == count
        run = run.replace(old, old.replace('&path', 'path'))
    pieces.append(run)
    for number, suffix in enumerate(('live', 'fresh_retired', 'queued_retired', 'earlier_action'), 1):
        wrapper = block(source, f'async fn case_7_{number}_adjudicate_{suffix}(')
        pieces.append('#[tokio::test]\n' + once(wrapper, 'run(Verb::Adjudicate, Order::', 'run(Order::'))
    candidate = '\n\n'.join(pieces) + '\n'
    assert all(word not in candidate for word in ('Verb::', 'enum Verb', 'Arc::', 'original_reservation', 'retained_command'))
    report = dict(original=pin(source.encode()), unformatted=pin(candidate.encode()),
                  lexer=pin(raw), common_helpers={m: pin(v.encode()) for m, v in common.items()},
                  selected_request=pin(selected_request.encode()), selected_setup=pin(selected_setup.encode()),
                  selected_assertions=pin(selected_check.encode()), wrappers=4, redundant_path_borrows_removed=3,
                  scope='explicit adjudication-only selection; common helpers and selected fragments exact before formatting; structured observation only')
    return candidate, report


def main():
    source = (OUT / 'r0747_original_controls.rs').read_text()
    candidate, report = project(source)
    (OUT / 'candidate_unformatted.rs').write_text(candidate)
    (OUT / 'projection.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(dict(unformatted_bytes=len(candidate.encode()), common_helpers=len(report['common_helpers']), wrappers=4)))


if __name__ == '__main__':
    main()
