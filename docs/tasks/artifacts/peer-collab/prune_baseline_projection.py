"""Specialize the immutable seven-verb R0747 fixture to Prune only.

Every branch selection is explicit. Common helpers remain byte-exact before
rustfmt; native readbacks separately qualify the selected stored-target premise.
"""
from pathlib import Path
import hashlib
import json
import re
import textwrap

OUT = Path(__file__).resolve().parents[4] / 'target/peer_prune_r0757'

def mask(text):
    chars = list(text)
    i = 0
    while i < len(text):
        start = i
        if text.startswith('//', i):
            i = text.find('\n', i)
            if i < 0:
                i = len(text)
        elif text.startswith('/*', i):
            i += 2
            depth = 1
            while depth:
                assert i < len(text), 'unclosed comment'
                if text.startswith('/*', i):
                    depth += 1
                    i += 2
                elif text.startswith('*/', i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        else:
            raw = re.match(r'(?:br|cr|r)(#*)"', text[i:])
            char = re.match(r"'(?:\\.|[^'\\\n])'", text[i:])
            if raw:
                end = '"'+raw[1]
                i = text.index(end, i+len(raw[0]))+len(end)
            elif text[i] == '"':
                i += 1
                while i < len(text):
                    if text[i] == '\\':
                        i += 2
                    elif text[i] == '"':
                        i += 1
                        break
                    else:
                        i += 1
                else:
                    raise AssertionError('unclosed string')
            elif char:
                i += len(char[0])
            else:
                i += 1
                continue
        for j in range(start, i):
            if chars[j] != '\n':
                chars[j] = ' '
    return ''.join(chars)

def span(text, marker):
    assert text.count(marker) == 1, marker
    start = text.index(marker)
    code = mask(text)
    opening = code.index('{', start)
    depth = 1
    i = opening+1
    while depth:
        assert i < len(text), marker
        depth += (code[i] == '{') - (code[i] == '}')
        i += 1
    return start, opening, i

def block(text, marker):
    start, _, end = span(text, marker)
    return text[start:end]

def body(text, marker):
    _, opening, end = span(text, marker)
    return text[opening+1:end-1]

def indent(text):
    return textwrap.indent(textwrap.dedent(text).strip('\n'), '    ')

def once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)

def project(source):
    prefix = source[:source.index('#[derive(Clone, Copy, Debug)]\nenum Verb')]
    prefix = prefix.replace('R0747 temporary seven-kind public node-administration retirement baseline.',
                            'DOC0299 four-case prune original baseline, from R0747.')
    prefix = prefix.replace(' BudgetDimensions,', '')
    prefix = prefix[:prefix.index('// Explicit stored-fixture ceiling')] + prefix[prefix.index('type Reply ='):]
    pieces = [prefix.rstrip(), 'const KIND: &str = "node_inbox_prune";']
    common_markers = [
        '#[derive(Clone, Copy, Debug)]\nenum Order', 'struct World', 'async fn world(',
        'async fn issue(', 'fn spawn_request(', 'async fn consume(',
        'struct Wait', 'struct HeldTarget', 'async fn hold_target(',
        'impl HeldTarget', 'async fn observe<', 'async fn release_effect(',
        'async fn rows(', 'struct Snapshot',
        'async fn snapshot(', 'fn epoch_of(', "fn only_row<'a>(",
    ]
    common = {marker:block(source, marker) for marker in common_markers}
    for marker, text in common.items():
        if marker == 'struct Wait':
            pieces.append('#[derive(Debug, serde::Serialize)]\n'+text)
        elif marker == 'struct Snapshot':
            pieces.append('#[derive(Debug, PartialEq, serde::Serialize)]\n'+text)
        else:
            pieces.append(text)

    held = block(source, 'async fn hold_effect(')
    held = once(held, '    verb: Verb,\n', '')
    held = once(held, 'verb.kind()', 'KIND')
    pieces.append(held)
    target = block(source, 'struct Target')
    target = once(target, '    attempt: String,\n', '')
    target = once(target, '    original_reservation: Option<String>,\n', '')
    pieces.append(target)

    request = block(source, '    fn request(')
    request = request.split('            Self::Prune => ',1)[1].split('            Self::Adjudicate =>',1)[0].strip().removesuffix(',')
    assert request.startswith('(') and 'min_age_seconds' in request
    pieces.append("fn request(a: &World, target: &Target) -> (&'static str, Value) {\n"+
                  '    let body = json!({"tenant_id":a.tenant,"node_id":target.node});\n'+
                  indent(request)+'\n}')

    prepare = block(source, 'async fn prepare_target(')
    start, _, end = span(prepare, '    if matches!(verb, Verb::TokenIssue)')
    initial = prepare[prepare.index('{')+1:start]
    initial = once(initial, 'let mut target = Target', 'let target = Target')
    initial = once(initial, '        attempt: format!("patt_{}", uuid::Uuid::now_v7()),\n', '')
    initial = once(initial, '        original_reservation: None,\n', '')
    host = prepare[end:prepare.index('    if matches!(verb, Verb::NodeRevoke)')]
    selected = body(prepare, 'else {\n        let ca = Arc::new(')
    ds, _, de = span(selected, '        if matches!(verb, Verb::DuplicateReplay)')
    setup = once(selected[:ds], 'let mut payload = json!', 'let payload = json!')
    enqueue = selected[de:selected.index('        match verb {')]
    prune = body(selected, '            Verb::Prune =>')
    pieces.append('async fn prepare_target(pool: &PgPool, a: &World) -> Target {\n'+
                  indent(initial)+'\n'+indent(host)+'\n'+indent(setup)+'\n'+
                  indent(enqueue)+'\n'+indent(prune)+'\n    target\n}')

    check = block(source, 'fn check_applied(')
    head = check[check.index('{')+1:check.index('    match verb {')]
    head = once(head, '    let record = &after.admissions[0];\n', '')
    selected = body(check, '        Verb::Prune =>')
    fields = block(check, '    for field in [')
    cs, _, ce = span(fields, 'let changed = match verb')
    assert fields[ce] == ';'
    fields = fields[:cs]+'let changed = field == "inbox";'+fields[ce+1:]
    pieces.append('fn check_applied(t: &Target, before: &Snapshot, after: &Snapshot, reply: &Reply) {\n'+
                  indent(head)+'\n'+indent(selected)+'\n'+indent(fields)+'\n}')

    run = block(source, 'async fn run(')
    for old,new in [
        ('run(verb: Verb, order: Order)', 'run(order: Order)'),
        ('prepare_target(&pool, &a, verb)', 'prepare_target(&pool, &a)'),
        ('verb.request(&a, &target)', 'request(&a, &target)'),
        ('hold_effect(&pool, &a, verb)', 'hold_effect(&pool, &a)'),
        ('ADMIN_NODE {verb:?}/{order:?}', 'ADMIN_PRUNE {order:?}'),
        ('verb.kind()', 'KIND'),
        ('check_applied(verb, &target,', 'check_applied(&target,'),
    ]:
        run = once(run,old,new)
    run,n = re.subn(r'if matches!\(verb.mode\(\), GuardMode::Exclusive\) \{\s*"FOR NO KEY UPDATE"\s*\} else \{\s*"FOR SHARE"\s*\}', '"FOR SHARE"', run)
    assert n == 1
    run,n = re.subn(r'epoch_of\(&before, &a\.tenant\)\s*\+ if matches!\(verb, Verb::NodeRevoke\) \{\s*1\s*\} else \{\s*0\s*\}', 'epoch_of(&before, &a.tenant)', run)
    assert n == 1 and not re.search(r'\bverb\b', mask(run))
    line = next(line for line in run.splitlines() if 'eprintln!("ADMIN_PRUNE ' in line)
    observation = '''
    eprintln!(
        "ADMIN_PRUNE_JSON {}",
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
    run = once(run,line,line+observation)
    # The original returns an already borrowed path. Normalize the three known
    # redundant path borrows before qualification, without changing requests/assertions.
    for old, count in [('breaker(&client, &base, &path, &b.role, body)',1),
                       ('spawn_request(&client, &base, &path, &b.role, body)',2)]:
        assert run.count(old) == count
        run = run.replace(old, old.replace('&path','path'))
    pieces.append(run)
    for number, suffix in enumerate(('live','fresh_retired','queued_retired','earlier_action'),1):
        wrapper = block(source, f'async fn case_6_{number}_prune_{suffix}(')
        wrapper = once(wrapper, 'run(Verb::Prune, Order::', 'run(Order::')
        pieces.append('#[tokio::test]\n'+wrapper)

    candidate = '\n\n'.join(pieces)+'\n'
    assert 'Verb::' not in candidate and 'enum Verb' not in candidate
    report = dict(original_sha256=hashlib.sha256(source.encode()).hexdigest(),
                  candidate_unformatted_sha256=hashlib.sha256(candidate.encode()).hexdigest(),
                  common_helpers={marker:hashlib.sha256(text.encode()).hexdigest() for marker,text in common.items()},
                  selected_branch='Prune', wrappers=4,
                  observation_only_additions='serde::Serialize derives on Wait/Snapshot and one structured post-state log before desired assertions',
                  selected_fixture='one old acknowledged row and one old acknowledged quarantined row; min_age_seconds60',
                  redundant_path_borrows_removed=3,
                  scope='explicit source specialization before rustfmt; original common helpers exact, all actual runtime/state qualification still pending')
    return candidate, report


def main():
    source = (OUT / 'r0747_original_controls.rs').read_text()
    candidate, report = project(source)
    (OUT / 'candidate.rs').write_text(candidate)
    (OUT / 'projection.json').write_text(json.dumps(report, indent=2) + '\n')
    print('projected four prune cases;', len(report['common_helpers']),
          'exact common helpers;', len(candidate), 'unformatted bytes')


if __name__ == '__main__':
    main()
