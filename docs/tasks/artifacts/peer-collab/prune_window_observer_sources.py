"""Recover frozen DOC0302 observer versions without executing historical code."""
import ast
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from admission_predicate_comparison import GitSources, resolve
from pg_preparation_profiles_inputs import output_path

ART = 'docs/tasks/artifacts/peer-collab/'
UNIT = 'REASONBRAID-DOC-0302'
READER = ART + 'prune_window_readbacks.py'
CHECKPOINT = ART + 'prune_window_checkpoint.py'
QUALIFIER = ART + 'prune_window_qualify_observer.py'
AUTHORED = (READER, CHECKPOINT, QUALIFIER)
LITERALS = {'old_frame', 'new_frame', 'old_control', 'new_control', 'old_bank', 'new_bank'}
SOURCE_FILES = tuple(ART + name for name in (
    'prune_window_observer_sources.py', 'admission_predicate_comparison.py', 'pg_preparation_profiles_inputs.py',
)) + ('.githooks/check_source_reviews.py', 'scripts/project_env.py')


def pin(body):
    return {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()}


def literals(raw):
    result = {}
    for node in ast.walk(ast.parse(raw)):
        if (isinstance(node, ast.Assign) and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name) and node.targets[0].id in LITERALS):
            name = node.targets[0].id
            if name in result:
                raise ValueError('one frozen observer binding required: ' + name)
            value = ast.literal_eval(node.value)
            if type(value) is not str:
                raise ValueError('literal observer text required: ' + name)
            result[name] = value
    if set(result) != LITERALS:
        raise ValueError('exact six frozen observer literals required')
    return result


def inverse_observers(v2, transforms):
    if set(v2) != {READER, CHECKPOINT} or set(transforms) != LITERALS:
        raise ValueError('exact observer sources and transformation names required')
    v1 = {}
    for name, source in v2.items():
        pairs = [('old_bank', 'new_bank')]
        if name == READER:
            pairs = [('old_frame', 'new_frame'), ('old_control', 'new_control'), *pairs]
        text = source.decode()
        for old, new in pairs:
            if transforms[old] == transforms[new] or text.count(transforms[new]) != 1:
                raise ValueError('one exact frozen observer inverse required: ' + new)
            text = text.replace(transforms[new], transforms[old], 1)
        restored = text
        for old, new in pairs:
            if restored.count(transforms[old]) != 1:
                raise ValueError('one exact frozen observer forward transformation required: ' + old)
            restored = restored.replace(transforms[old], transforms[new], 1)
        if restored.encode() != source:
            raise ValueError('frozen observer roundtrip changed source bytes')
        v1[name] = text.encode()
    before = v1[READER].split(b'def native(', 1)
    after = v2[READER].split(b'def native(', 1)
    if len(before) != 2 or len(after) != 2 or before[0] != after[0]:
        raise ValueError('reader state/admission prefix must remain byte-exact')
    return v1


def recover(sources, expected):
    if set(sources) != set(AUTHORED) or {name: pin(body) for name, body in sources.items()} != expected:
        raise ValueError('complete frozen authored-source identities required')
    transforms = literals(sources[QUALIFIER])
    v2 = {name: sources[name] for name in (READER, CHECKPOINT)}
    return {'v1': inverse_observers(v2, transforms), 'v2': v2, 'transforms': transforms}


def load(root):
    revision = resolve(root, UNIT)
    view = GitSources(root, revision)
    sources = {name: view.read(name) for name in AUTHORED}
    expected = {name: pin(body) for name, body in sources.items()}
    return {'unit': UNIT, 'revision': revision, 'authored_sources': expected,
            'authored': sources, **recover(sources, expected)}


def falsify(frozen):
    sources, transforms = frozen['authored'], frozen['transforms']
    faults = []
    def refuse(label, action):
        try:
            action()
        except ValueError:
            faults.append(label)
        else:
            raise AssertionError('missed frozen observer source fault: ' + label)
    changed = dict(frozen['v2'])
    changed[READER] = changed[READER].replace(transforms['new_frame'].encode(), b'changed frame', 1)
    refuse('reader_frame', lambda: inverse_observers(changed, transforms))
    changed = dict(frozen['v2'])
    changed[CHECKPOINT] = changed[CHECKPOINT].replace(transforms['new_bank'].encode(), transforms['old_bank'].encode(), 1)
    refuse('checkpoint_bank', lambda: inverse_observers(changed, transforms))
    refuse('duplicate_literal', lambda: literals(sources[QUALIFIER] + b'\nold_bank = "duplicate"\n'))
    lines = sources[QUALIFIER].decode().splitlines(keepends=True)
    assignment = next(node for node in ast.walk(ast.parse(sources[QUALIFIER]))
                      if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name)
                      and node.targets[0].id == 'old_bank')
    lines[assignment.lineno - 1] = '    old_bank = 1\n'
    refuse('nontext_literal', lambda: literals(''.join(lines)))
    changed_sources = dict(sources)
    changed_sources[READER] += b'\n# changed source\n'
    refuse('authored_source_pin', lambda: recover(changed_sources, frozen['authored_sources']))
    return faults


def producer_inputs(root, consumer):
    return {name: pin((root / name).read_bytes()) for name in (*SOURCE_FILES, consumer)}


def generate(root, destination, consumer):
    output = output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh frozen-observer source receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='prune-window-observers-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(),
               'scope': 'Frozen authored observer source/inverse only; no old archive, native bank/raw log, '
                        'native outcome or current-source mutation.'}
    try:
        inputs = producer_inputs(root, consumer)
        receipt['producer_inputs'] = inputs
        frozen = load(root)
        receipt.update(unit=frozen['unit'], revision=frozen['revision'], authored_sources=frozen['authored_sources'],
            transformation_literals={name: pin(value.encode()) for name, value in frozen['transforms'].items()},
            copied_faults=falsify(frozen), reader_state_prefix_exact=True)
        images = {}
        for version in ('v1', 'v2'):
            directory = work / version
            directory.mkdir()
            images[version] = {}
            for name, body in frozen[version].items():
                path = directory / Path(name).name
                with path.open('xb') as stream:
                    stream.write(body)
                images[version][name] = {'path': path.relative_to(root).as_posix(), **pin(body)}
        receipt['observers'] = images
        if producer_inputs(root, consumer) != inputs:
            raise ValueError('observer source producers changed during recovery')
        receipt['qualified'] = True
    except (OSError, ValueError, SyntaxError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt
