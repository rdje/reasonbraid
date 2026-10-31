"""One director-requested deps cleanup using the reviewed parameterized guard.

Owner: PEER-COLLAB.4.4.11.1. No old checkpoint main is executed and no old
receipt is overwritten. This is a quiescent, frozen operation, not a cache daemon.
"""

from pathlib import Path
import argparse
import fcntl
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[5]
PREVIOUS = ROOT / 'docs/tasks/artifacts/peer-collab/disk_review_2026_10_25'
sys.path.insert(0, str(PREVIOUS))
import cache
import controls
import protect

OUT = ROOT / 'target/cleanup_2026-10-31'
PROOF = OUT / 'deps-1'
CANDIDATES = ('target/debug/deps',)
CITATION = re.compile(r'target/debug/deps/[A-Za-z0-9_.+-]+(?:/[A-Za-z0-9_.+-]+)*')


def binding():
    """Freeze source/citation premises; an existing exact citation refuses all."""
    result = subprocess.run(['git', 'grep', '-l', '-e', 'target/debug/deps/'],
                            cwd=ROOT, capture_output=True, text=True)
    assert result.returncode in (0, 1), result.stderr
    sources, references = {}, set()
    for name in result.stdout.splitlines():
        path = ROOT / name
        sources[name] = cache.digest(path)
        references.update(CITATION.findall(path.read_text(errors='replace')))
    return dict(
        custody=str(PROOF.relative_to(ROOT)),
        head=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
        candidates=list(CANDIDATES),
        producers={str(path.relative_to(ROOT)): cache.digest(path) for path in (
            Path(__file__), Path(cache.__file__), Path(controls.__file__), Path(protect.__file__))},
        citation_sources=sources,
        references={name: os.path.lexists(ROOT / name) for name in sorted(references)},
    )


def check_binding(saved, current):
    assert saved == current, 'source, HEAD, candidate or citation premises changed'
    assert not any(current['references'].values()), 'exact cited deps path exists; retain it'


def controls_record(root, attempt):
    return root / 'control-results' / f'attempt-{attempt}.json'


def scope():
    assert ROOT.stat().st_dev == (ROOT / CANDIDATES[0]).stat().st_dev
    actual = subprocess.check_output(
        ['git', '-C', str(ROOT / CANDIDATES[0]), 'rev-parse', '--show-toplevel'],
        env=dict(os.environ, GIT_OPTIONAL_LOCKS='0'), text=True).strip()
    assert Path(actual).resolve() == ROOT, 'candidate crosses a Git repository boundary'


def protected():
    # Use the existing reader only. It hashes named evidence and all retained
    # debug outputs outside deps/incremental; sibling/worktree identities remain
    # explicit metadata observations, not a claim to hash every target byte.
    extra = [str(Path(__file__).parent.relative_to(ROOT)),
             'target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53']
    for day in ('2026-10-30', '2026-10-31'):
        extra.extend(str(path.relative_to(ROOT))
                     for path in sorted((ROOT / 'target').glob('mailbox*' + day)))
    previous = protect.SELECTED
    try:
        protect.SELECTED = (*previous, *extra)
        return protect.inventory()
    finally:
        protect.SELECTED = previous


class BindingControls(unittest.TestCase):
    def test_control_report_is_separate_from_outer_capture_receipts(self):
        with tempfile.TemporaryDirectory(dir=OUT) as temporary:
            root = Path(temporary)
            report = controls_record(root, 1)
            report.parent.mkdir()
            cache.save(report, dict(exit_code=0, binding={'source': 'original'}))
            cache.save(root / 'controls-1.json', dict(native_child_exit=0))
            self.assertEqual(json.loads(report.read_text()),
                             dict(exit_code=0, binding={'source': 'original'}))

    def test_same_binding_passes(self):
        value = dict(head='original', references={'target/debug/deps/old': False})
        check_binding(value, dict(value))

    def test_existing_exact_citation_refuses(self):
        value = dict(head='original', references={'target/debug/deps/old': True})
        with self.assertRaises(AssertionError):
            check_binding(value, dict(value))

    def test_changed_source_or_head_refuses(self):
        original = dict(head='original', producers={'reader': 'original'}, references={})
        for changed in (dict(original, head='changed'),
                        dict(original, producers={'reader': 'changed'})):
            with self.subTest(changed=changed), self.assertRaises(AssertionError):
                check_binding(original, changed)

    def test_new_citation_refuses_even_while_absent(self):
        original = dict(references={})
        with self.assertRaises(AssertionError):
            check_binding(original, dict(references={'target/debug/deps/new': False}))


def main():
    global PROOF
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=(
        'controls', 'freeze', 'protect-before', 'retire', 'residue', 'protect-after', 'qualify'))
    parser.add_argument('--confirm', action='store_true')
    parser.add_argument('--attempt', type=int, default=1)
    args = parser.parse_args()
    assert args.attempt > 0, 'attempt must be positive'
    PROOF = OUT / f'deps-{args.attempt}'
    controls_path = controls_record(OUT, args.attempt)
    OUT.mkdir(exist_ok=True)
    controls_path.parent.mkdir(exist_ok=True)
    # The earlier fixture controls are parameterized through cache.OUT only;
    # their old checkpoint entrypoint and receipt destinations are never used.
    cache.OUT = OUT
    with (OUT / 'operation.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.action == 'controls':
            suite = unittest.TestSuite((
                unittest.defaultTestLoader.loadTestsFromTestCase(controls.CacheControls),
                unittest.defaultTestLoader.loadTestsFromTestCase(BindingControls)))
            result = unittest.TextTestRunner(verbosity=2).run(suite)
            cache.save(controls_path, dict(
                exit_code=0 if result.wasSuccessful() else 1, tests=result.testsRun,
                binding=binding(), finished_at=cache.now()))
            return 0 if result.wasSuccessful() else 1
        if args.action == 'freeze':
            scope()
            current = binding()
            check_binding(current, current)
            qualified_controls = json.loads(controls_path.read_text())
            assert qualified_controls['exit_code'] == 0
            check_binding(qualified_controls['binding'], current)
            PROOF.mkdir(exist_ok=False)
            result = cache.freeze(ROOT, PROOF, CANDIDATES)
            assert all('.git' not in row['path'].split('/') for row in cache.records(PROOF))
            cache.save(PROOF / 'binding.json', current)
        elif args.action == 'protect-before':
            check_binding(json.loads((PROOF / 'binding.json').read_text()), binding())
            result = protected()
            cache.save(PROOF / 'protected_before.json', result)
            result = dict(identities=len(result['entries']),
                          hashes=sum('sha256' in row for row in result['entries'].values()))
        elif args.action == 'retire':
            assert args.confirm, 'explicit --confirm required'
            scope()
            check_binding(json.loads((PROOF / 'binding.json').read_text()), binding())
            assert json.loads((PROOF / 'protected_before.json').read_text()) == protected()
            result = cache.retire(ROOT, PROOF, CANDIDATES,
                                  lambda: cache.native_guard(PROOF, 'native_before_retire'))
        elif args.action == 'residue':
            result = cache.residue(ROOT, PROOF, CANDIDATES)
        elif args.action == 'protect-after':
            result = protected()
            assert result == json.loads((PROOF / 'protected_before.json').read_text())
            cache.save(PROOF / 'protected_after.json', result)
            result = dict(identities=len(result['entries']),
                          hashes=sum('sha256' in row for row in result['entries'].values()))
        else:
            before = json.loads((PROOF / 'protected_before.json').read_text())
            assert before == json.loads((PROOF / 'protected_after.json').read_text())
            residue = json.loads((PROOF / 'residue.json').read_text())
            retired = json.loads((PROOF / 'retired.json').read_text())
            files = size = retained = 0
            for row in cache.records(PROOF):
                retained += row['keep']
                if not row['keep'] and not row['directory']:
                    files += 1
                    size += row['identity']['bytes']
                    assert not os.path.lexists(ROOT / row['path']), row['path']
            assert (files, size, retained) == (
                retired['removed_files'], retired['logical_bytes'], residue['exact_retained_entries'])
            assert residue['all_selected_entries_absent']
            result = dict(qualified_at=cache.now(), removed_files=files,
                          logical_bytes=size, retained_entries=retained,
                          protected_identities=len(before['entries']),
                          protected_hashes=sum('sha256' in row for row in before['entries'].values()),
                          scope='deps-only; exact residue/named protection, not exclusive physical recovery')
            cache.save(PROOF / 'qualified.json', result)
        print(json.dumps(result, indent=2), flush=True)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
