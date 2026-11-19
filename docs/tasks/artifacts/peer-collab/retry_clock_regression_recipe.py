"""Recover the original R1238 regressions from authored R1240, without tests."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from admission_predicate_comparison import GitSources, resolve
import historical_patch_support as support
from pg_preparation_profiles_inputs import output_path

ROOT = Path(__file__).resolve().parents[4]
ART = 'docs/tasks/artifacts/peer-collab/'
WORKER = 'crates/reasonbraid-node/tests/worker_dead_letter.rs'
BASE = 'REASONBRAID-REPAIR-1238'
AUTHORED = 'REASONBRAID-REPAIR-1240'
START = 'async fn record_independent_at('
STOP = '/// Both public ingress paths bootstrap cached legacy commands'
ANCHOR = '/// `SIGNOFF-REPAIR.3.4.3.1.2`'
LATER = '/// A later poll can change the estimate after the admission was consumed.'
PROGRAM = {'bytes': 6478, 'sha256': '71c25e77e5e4545a105ad2b5d64e29a103f0d7fdb6ca18be73ae339b478944c2'}
PUBLISHED = {'bytes': 7136, 'sha256': 'ef530e1835709ea97e30cbab183a68d83eed521d31d3af089c341ec2909e7ba4'}
SOURCE_FILES = tuple(ART + name for name in (
    'retry_clock_regression_recipe.py', 'historical_patch_support.py',
    'admission_predicate_comparison.py', 'pg_preparation_profiles_inputs.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')


def pin(body):
    return {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()}


def one(text, before, after):
    if text.count(before) != 1:
        raise ValueError('one exact retry source boundary required: ' + before)
    return text.replace(before, after, 1)


def compact(text, start, end=';'):
    """Restore one reviewed statement's layout, keeping its authored text."""
    if text.count(start) != 1:
        raise ValueError('one exact formatted retry statement required: ' + start)
    begin = text.index(start)
    finish = text.index(end, begin) + len(end)
    source = text[begin:finish]
    indent = len(source) - len(source.lstrip(' '))
    flat = ' '.join(line.strip() for line in source.splitlines())
    flat = re.sub(r'\s*\.\s*', '.', flat)
    flat = flat.replace('( ', '(').replace(' )', ')').replace(',)', ')')
    return text[:begin] + ' ' * indent + flat + text[finish:]


def experiment(authored):
    text = authored.decode()
    if text.count(START) != 1 or text.count(STOP) != 1:
        raise ValueError('exact promoted retry program boundaries required')
    begin, finish = text.index(START), text.index(STOP)
    if finish <= begin:
        raise ValueError('ordered promoted retry program required')
    promoted = text[begin:finish]
    if promoted.count(LATER) != 1:
        raise ValueError('exact second independent retry control required')
    first, second = promoted.split(LATER)
    second = LATER + second
    expiry = '    payload["reservation"]["expires_at"] =\n'
    first, second = compact(first, expiry), compact(second, expiry)
    first = one(first, '\n\n    record_independent_at(', '\n\n\n    record_independent_at(')
    for start in (
        '    let before = node\n',
        '    record_independent_at(\n        node.journal(),\n        &payload,\n        "cmd_estimate",\n        fresh,\n',
        '    Worker::new(\n', '    let after = node\n', '    assert_eq!(\n        after.len(),\n',
        '        let retained = after\n', '        assert_eq!(\n            retained.updated_at, old.updated_at,\n',
        '        assert_eq!(\n            retained.status, old.status,\n',
    ):
        first = compact(first, start)
    first = one(first, '.process(&item).await.unwrap();', '\n        .process(&item)\n        .await\n        .unwrap();')
    for start in (
        '    node.journal()\n        .record_server_time(base, base, base)',
        '    record_independent_at(\n', '    let operation = node\n',
        '        node.journal()\n            .prepare_attempt',
        '        node.journal()\n            .record_failed_before_dispatch',
        '    let item = node\n', '    Worker::new(\n',
    ):
        second = compact(second, start)
    second = one(second, '.process(&item).await.unwrap();', '\n        .process(&item).await.unwrap();')
    second = compact(second, '        .record_server_time(\n', '\n        )')
    second = compact(second, '        node.journal()\n            .attempts_for_operation(&operation)', '\n            .len(),')
    original = (first + second).encode()
    if pin(original) != PROGRAM or len(original.splitlines()) != 146:
        raise ValueError('complete original independent retry program required')
    return promoted.encode(), original


def producer_inputs(root):
    return {name: pin((root / name).read_bytes()) for name in SOURCE_FILES}


def format_program(root, work, label, body):
    command = ['rustfmt', '--edition', '2021', '--emit', 'stdout']
    result = subprocess.run(command, cwd=root, input=body, capture_output=True, timeout=30)
    for suffix, raw in (('.rs', result.stdout), ('.stderr.log', result.stderr)):
        (work / (label + suffix)).write_bytes(raw)
    return result.stdout, {'command': command, 'returncode': result.returncode,
        'stdout': (work / (label + '.rs')).relative_to(root).as_posix(),
        'stderr': (work / (label + '.stderr.log')).relative_to(root).as_posix()}


def generate(root, destination):
    output = output_path(root, Path(destination))
    receipt_path = output.with_suffix('.json')
    if output == receipt_path:
        raise ValueError('distinct retry patch and receipt paths required')
    if any(path.exists() or path.is_symlink() for path in (output, receipt_path)):
        raise ValueError('fresh retry patch and receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='retry-clock-source-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(),
        'scope': 'Authored regression source/format/archive mechanics only; no Rust compilation, '
                 'test execution, native retry outcome or complete historical checkpoint.'}
    try:
        producers = producer_inputs(root)
        receipt['producer_inputs'] = producers
        base, authored = resolve(root, BASE), resolve(root, AUTHORED)
        receipt['source_pair'] = {'before': {'unit': BASE, 'revision': base},
                                  'authored': {'unit': AUTHORED, 'revision': authored}}
        before = GitSources(root, base).read(WORKER)
        source = GitSources(root, authored).read(WORKER)
        receipt['authored_source'] = pin(source)
        promoted, original = experiment(source)
        if START in before.decode():
            raise ValueError('restored original worker source required')
        after = one(before.decode(), ANCHOR, original.decode() + ANCHOR).encode()
        receipt.update(program=pin(original), before={WORKER: pin(before)}, after={WORKER: pin(after)}, formatting=[])
        formatted = []
        for label, body in (('promoted', promoted), ('original', original)):
            rendered, native = format_program(root, work, label, body)
            receipt['formatting'].append(native)
            if native['returncode'] != 0:
                raise ValueError('retry program formatting refused: ' + label)
            formatted.append(rendered)
        if not formatted[0] or formatted[0] != formatted[1]:
            raise ValueError('original/promoted retry programs differ beyond formatting')
        receipt['formatted_programs_exact'] = True
        raw, published = support.tree_patch_from_sources(work, {WORKER: before}, {WORKER: after})
        if raw != published or pin(published) != PUBLISHED:
            raise ValueError('complete original retry patch required')
        with output.open('xb') as stream:
            stream.write(published)
        receipt['published_patch'] = pin(published)
        receipt['mechanics'] = support.tree_apply_roundtrip(work, {WORKER: before}, {WORKER: after}, output)
        if producer_inputs(root) != producers:
            raise ValueError('retry source producers changed during reconstruction')
        receipt['qualified'] = True
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', metavar='target/FRESH/retry.patch')
    args = parser.parse_args(arguments)
    try:
        print(json.dumps(generate(ROOT, args.output), sort_keys=True))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f'retry source reconstruction refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
