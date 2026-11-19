"""DOC0305: qualify copied replay faults after native closure and restoration."""
from pathlib import Path
import argparse
import hashlib
import json
import stat
import subprocess
import sys
import tempfile

import adjudication_archive_source as archive_source


ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_adjud_r0759/original'
PROOF = OUT / 'replay_controls'
BASE = 'c77b0cd28e028791a6f1bf3bc00a092f09ca43c8'
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
MODULE = 'crates/reasonbraid-server/tests/support/admin_adjudication_retirement_baseline.rs'


def pin(raw):
    return {'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}


def load(name):
    return json.loads((OUT / name).read_text())


def producer_inputs():
    names = (*archive_source.SOURCE_FILES, Path(__file__).relative_to(ROOT).as_posix())
    return {name: pin((ROOT / name).read_bytes()) for name in names}


def verify_restored(original, candidate):
    assert original['base'] == candidate['base'] == BASE
    groups = (original['inputs'], candidate['historical_producers'], candidate['producers'])
    for group in groups:
        for name, expected in group.items():
            assert pin((ROOT / name).read_bytes()) == expected, name
    assert not (ROOT / MODULE).exists()
    archive_source.archive_path(ROOT, candidate['archive'])


def authentication_error(tree, candidate):
    for name, label in ((MAIN, 'main'), (MODULE, 'module')):
        path = tree / name
        if not path.exists():
            return 'missing_' + label
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode) or info.st_dev != ROOT.stat().st_dev:
            return 'unowned_' + label
        if pin(path.read_bytes()) != candidate['inputs'][name]:
            return 'changed_' + label
    return None


def run_git(proof, tree, archive, check, operations):
    command = ['git', 'apply', '--directory=' + tree.relative_to(ROOT).as_posix()]
    if check:
        command.append('--check')
    command.append(archive.relative_to(ROOT).as_posix())
    result = subprocess.run(command, cwd=ROOT, env=archive_source.recipe.driver.support.environment(ROOT),
                            capture_output=True, timeout=30)
    prefix = proof / ('git-' + str(len(operations) + 1))
    for label, raw in (('stdout', result.stdout), ('stderr', result.stderr)):
        prefix.with_suffix('.' + label + '.log').write_bytes(raw)
    operations.append({
        'command': command,
        'returncode': result.returncode,
        'stdout': pin(result.stdout),
        'stderr': pin(result.stderr),
    })
    (proof / 'git_operations.json').write_text(json.dumps(operations, indent=2) + '\n')
    return result.returncode


def copied_replays(proof, archive, payload, old_main, candidate):
    assert pin(payload) == candidate['inputs'][MODULE], 'exact candidate module required'
    live, fresh = b'run(Order::Live).await;', b'run(Order::FreshRetired).await;'
    assert archive.count(live) == payload.count(live) == 1
    parts = archive.split(b'diff --git ')
    assert parts[0] == b'' and len(parts) == 3
    sections = [b'diff --git ' + part for part in parts[1:]]
    header = b'diff --git a/' + MAIN.encode() + b' b/' + MAIN.encode() + b'\n'
    main_only = next(section for section in sections if section.startswith(header))
    hunk = archive.index(b'\n@@ -0,0 +1,')
    line = archive.index(b'\n', hunk + 1) + 1
    assert archive[line:line + 1] == b'+'
    cases = (
        ('positive', archive, None),
        ('wrong_selected_order', archive.replace(live, fresh, 1), 'changed_module'),
        ('omitted_module', main_only, 'missing_module'),
        ('malformed_hunk', archive[:line] + b'?' + archive[line + 1:], 'git_refusal'),
    )
    operations, outcomes = [], []
    for label, patch, expected in cases:
        tree = proof / 'trees' / label
        path = tree / MAIN
        path.parent.mkdir(parents=True, mode=0o700)
        path.write_bytes(old_main)
        patch_path = proof / (label + '.patch')
        patch_path.write_bytes(patch)
        checked = run_git(proof, tree, patch_path, True, operations)
        if expected == 'git_refusal':
            assert checked != 0
            assert path.read_bytes() == old_main and not (tree / MODULE).exists()
            refused = 'git_refusal'
            applied = None
        else:
            assert checked == 0
            applied = run_git(proof, tree, patch_path, False, operations)
            assert applied == 0
            refused = authentication_error(tree, candidate)
            assert refused == expected
            if label == 'wrong_selected_order':
                assert (tree / MODULE).read_bytes() == payload.replace(live, fresh, 1)
            elif label == 'omitted_module':
                assert pin(path.read_bytes()) == candidate['inputs'][MAIN]
        outcomes.append({'case': label, 'check': checked, 'apply': applied, 'refused': refused})

    return {'public_git_operations': len(operations), 'cases': outcomes}


def historical_controls():
    original, candidate = load('original_inputs.json'), load('baseline_inputs.json')
    assert load('verified.json')['returncode'] == load('native_closed.json')['returncode'] == 0
    assert load('final_verified.json')['returncode'] == 0
    assert load('restored.json')['candidate_bank'] == pin((OUT / 'baseline_inputs.json').read_bytes())
    assert load('started.json')['bank'] == pin((OUT / 'baseline_inputs.json').read_bytes())
    assert load('tool_result.json')['exit_code'] == 101
    assert load('tool_result.json')['consumed'] is True
    verify_restored(original, candidate)
    assert not PROOF.exists() and OUT.stat().st_dev == ROOT.stat().st_dev
    source = Path(__file__).read_bytes()
    sources = producer_inputs()
    PROOF.mkdir(mode=0o700)
    (PROOF / 'producer.py').write_bytes(source)
    archive = archive_source.archive_path(ROOT, candidate['archive']).read_bytes()
    payload = (OUT / 'candidate.rs').read_bytes()
    assert pin(payload) == candidate['inputs'][MODULE]
    old_main = subprocess.check_output(['git', 'show', BASE + ':' + MAIN], cwd=ROOT)
    assert pin(old_main) == original['inputs'][MAIN]

    replay = copied_replays(PROOF, archive, payload, old_main, candidate)

    verify_restored(original, candidate)
    assert Path(__file__).read_bytes() == source
    assert producer_inputs() == sources
    report = {
        'returncode': 0,
        'original_inputs_restored': len(original['inputs']),
        'historical_producers': len(candidate['historical_producers']),
        'frozen_native_producers': len(candidate['producers']),
        'producer': pin(source),
        'source_inputs': sources,
        'native_final_report': pin((OUT / 'final_verified.json').read_bytes()),
        'candidate_bank': pin((OUT / 'baseline_inputs.json').read_bytes()),
        'archive': candidate['archive'],
        **replay,
        'scope': 'post-native copied Git replay/authentication controls; no new PostgreSQL execution',
    }
    (PROOF / 'verified.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


def source_only(destination):
    output = archive_source.output_path(ROOT, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh copied replay receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjudication-replay-'))
    receipt = {'qualified': False, 'work': work.relative_to(ROOT).as_posix(),
               'scope': 'Current copied source/Git replay controls only; no old native bank, '
                        'post-native final join, Rust compilation or PostgreSQL execution.'}
    try:
        sources = producer_inputs()
        receipt['source_inputs'] = sources
        regenerated = archive_source.prepare(ROOT, (work / 'archive.json').relative_to(ROOT))
        receipt['archive_source'] = regenerated
        archive = archive_source.archive_path(ROOT, regenerated['archive']).read_bytes()
        reconstruction = regenerated['source_reconstruction']
        recipe = archive_source.recipe
        original = recipe.driver.GitSources(ROOT, reconstruction['base_revision']).read(MAIN)
        fixture = recipe.driver.GitSources(ROOT, reconstruction['authored_revision']).read(recipe.FIXTURE)
        before, after = recipe.driver.source_images(original, fixture, recipe.MODULE,
            recipe.experiment_source, placement='append', main_source=MAIN)
        assert {name: pin(body) for name, body in before.items()} == reconstruction['before']
        assert {name: pin(body) for name, body in after.items()} == reconstruction['after']
        candidate = {'inputs': reconstruction['after']}
        proof = work / 'controls'
        proof.mkdir(mode=0o700)
        receipt['replay'] = copied_replays(proof, archive, after[MODULE], original, candidate)
        if producer_inputs() != sources:
            raise ValueError('copied replay sources changed during controls')
        receipt['qualified'] = True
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
    parser.add_argument('--source-only', metavar='target/FRESH/controls.json')
    args = parser.parse_args(arguments)
    if args.source_only is None:
        historical_controls()
        return 0
    try:
        print(json.dumps(source_only(args.source_only), sort_keys=True))
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        print(f'copied replay controls refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
