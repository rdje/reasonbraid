"""Restore the owned temporary prune fixture after completed native qualification."""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757'
MODULE = 'crates/reasonbraid-server/tests/support/admin_prune_retirement.rs'


def pin(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def verify(bank, module_present):
    for name, saved in bank['inputs'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    assert (ROOT / MODULE).exists() == module_present


def main():
    assert json.loads((OUT / 'baseline_verified.json').read_text())['returncode'] == 0
    assert json.loads((OUT / 'native_closed.json').read_text())['returncode'] == 0
    assert not (OUT / 'restored.json').exists(), 'retain existing restoration evidence'
    original = json.loads((OUT / 'original_inputs.json').read_text())
    candidate = json.loads((OUT / 'baseline_inputs.json').read_text())
    archive = candidate['archive']
    assert pin((ROOT / archive['path']).read_bytes()) == {key: archive[key] for key in ('bytes', 'sha256')}
    verify(candidate, True)
    operations = []
    for flags in (['--reverse', '--check'], ['--reverse'], ['--check'], [],
                  ['--reverse', '--check'], ['--reverse']):
        command = ['git', 'apply', *flags, archive['path']]
        child = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        operations.append({'command': command, 'returncode': child.returncode,
                           'stdout': child.stdout, 'stderr': child.stderr})
        (OUT / 'restore_operations.json').write_text(json.dumps(operations, indent=2) + '\n')
        assert child.returncode == 0, operations[-1]
        if flags == ['--reverse']:
            verify(original, False)
        elif not flags:
            verify(candidate, True)
    for name, saved in original['historical_producers'].items():
        assert pin((ROOT / name).read_bytes()) == saved, name
    result = {'returncode': 0, 'restored_inputs': len(original['inputs']),
              'temporary_module_absent': True, 'public_git_operations': operations,
              'historical_producers': len(original['historical_producers']),
              'archive': archive, 'producer': pin(Path(__file__).read_bytes())}
    (OUT / 'restored.json').write_text(json.dumps(result, indent=2) + '\n')
    print('public prune restore/replay/restore0; original source exact')


if __name__ == '__main__':
    main()
