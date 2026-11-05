"""One director-requested selective compiler-cache cleanup with frozen guards.

Owner: PEER-COLLAB.4.4.11.5. No old checkpoint main is executed and no old
receipt is overwritten. This is a quiescent, frozen operation, not a cache daemon.
"""

from pathlib import Path
import argparse
import fcntl
import json
import os
import stat
from contextlib import contextmanager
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

OUT = ROOT / 'target/cleanup_2026-11-05'
PROOF = OUT / 'compiler-1'
CANDIDATES = ('target/debug/deps', 'target/debug/incremental')
CITATION = re.compile(r'target/debug/(?:deps|incremental)/[A-Za-z0-9_.+-]+(?:/[A-Za-z0-9_.+-]+)*')


def binding():
    """Freeze source/citation premises; every existing citation is retained."""
    result = subprocess.run(['git', 'grep', '-l', '-e', 'target/debug/deps/', '-e', 'target/debug/incremental/'],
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
    for candidate in CANDIDATES:
        with cache.directory(ROOT, candidate):
            actual = subprocess.check_output(
                ['git', '-C', str(ROOT / candidate), 'rev-parse', '--show-toplevel'],
                env=dict(os.environ, GIT_OPTIONAL_LOCKS='0'), text=True).strip()
            assert Path(actual).resolve() == ROOT, 'candidate crosses a Git repository boundary'


def reference_pins(root, references):
    result = {}
    for name, exists in references.items():
        if not exists:
            continue
        cache.safe_parts(name)
        assert any(name.startswith(candidate + '/') for candidate in CANDIDATES), name
        parent, leaf = name.rsplit('/', 1)
        with cache.directory(root, parent) as descriptor:
            metadata = os.stat(leaf, dir_fd=descriptor, follow_symlinks=False)
        assert metadata.st_dev == root.stat().st_dev and metadata.st_uid == os.getuid(), name
        assert stat.S_ISREG(metadata.st_mode) or stat.S_ISDIR(metadata.st_mode), name
        result[name] = stat.S_ISDIR(metadata.st_mode)
    return result


def check_selection_binding(saved, current):
    assert saved == current, 'source, HEAD, candidate or citation premises changed'
    # An existing citation is legal only as an explicitly retained path/subtree.
    reference_pins(ROOT, current['references'])


@contextmanager
def selection(root, references):
    pins = reference_pins(root, references)
    previous = cache.planned

    def planned(project, candidate):
        retained = {candidate}
        for row in cache.walk(project, candidate):
            path = row['path']
            cited = any(path == name or (directory and path.startswith(name + '/'))
                        for name, directory in pins.items())
            suffix = Path(path).suffix
            compiler_file = (suffix in ('.bin', '.o', '.lock') if candidate.endswith('/incremental')
                             else suffix in ('.d', '.rlib', '.rmeta', '.o', '.dylib', '.a', '.so')
                             or re.fullmatch(r'[A-Za-z0-9_+-]+-[0-9a-f]{16}', Path(path).name) is not None)
            keep = ((not row['directory'] and (row['identity']['links'] != 1 or not compiler_file))
                    or path in retained or cited)
            if keep:
                parent = path
                while parent == candidate or parent.startswith(candidate + '/'):
                    retained.add(parent)
                    parent = parent.rsplit('/', 1)[0]
            row['keep'] = keep
            yield row

    cache.planned = planned
    try:
        yield
    finally:
        cache.planned = previous


def protected():
    # Named evidence and debug outputs outside the two cache candidates remain
    # byte-hashed. Cited candidate files additionally retain byte hashes; all
    # other kept candidate rows receive exact metadata/residue verification.
    extra = [str(Path(__file__).parent.relative_to(ROOT)),
             'target/harness-gateway-probes/guest-composite/5aff2e1dd7604c499dded9e7a0894a53']
    extra.extend(('target/publication_2026-11-05',
                  'target/publication_dependency_repair_2026-11-04',
                  'target/ci-browser/mac-arm64-56ni59lz'))
    for day in ('2026-10-30', '2026-10-31', '2026-11-01', '2026-11-02', '2026-11-03', '2026-11-04'):
        extra.extend(str(path.relative_to(ROOT))
                     for path in sorted((ROOT / 'target').glob('mailbox*' + day)))
    previous = protect.SELECTED
    try:
        protect.SELECTED = (*previous, *extra)
        result = protect.inventory()
        # Its stable identity stays fixed; removal legitimately changes directory
        # times/link counts. Exact retained incremental rows are proved by residue.
        result['incremental_root'] = {key: result['incremental_root'][key]
                                      for key in ('device', 'inode', 'uid', 'mode')}
        for name in reference_pins(ROOT, binding()['references']):
            path = ROOT / name
            if path.is_file():
                result.setdefault('cited_hashes', {})[name] = cache.digest(path)
        return result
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


class SelectiveControls(unittest.TestCase):
    def test_actual_selection_preserves_citations_subtrees_and_both_roots_hardlinks(self):
        with tempfile.TemporaryDirectory(dir=OUT) as temporary:
            root = Path(temporary)
            proof = root / 'proof'
            proof.mkdir()
            for candidate in CANDIDATES:
                (root / candidate).mkdir(parents=True)
                rebuild = 'rebuild.bin' if candidate.endswith('/incremental') else 'rebuild.rlib'
                (root / candidate / rebuild).write_bytes(b'rebuild')
                (root / candidate / 'evidence.log').write_bytes(b'retain log')
                (root / candidate / 'unknown.json').write_bytes(b'retain unknown')
            pinned = 'target/debug/deps/cited.dylib'
            (root / pinned).write_bytes(b'cited library')
            subtree = 'target/debug/incremental/cited-session'
            (root / subtree).mkdir()
            (root / subtree / 'graph.bin').write_bytes(b'cited subtree')
            outside = root / 'shared'
            outside.write_bytes(b'shared bytes')
            for candidate in CANDIDATES:
                os.link(outside, root / candidate / 'shared.o')
            refs = {pinned: True, subtree: True, 'target/debug/deps/absent': False}
            with selection(root, refs):
                cache.freeze(root, proof, CANDIDATES)
                rows = {r['path']: r for r in cache.records(proof)}
                self.assertTrue(rows[pinned]['keep'])
                self.assertTrue(rows[subtree + '/graph.bin']['keep'])
                self.assertTrue(all(rows[c + '/shared.o']['keep'] for c in CANDIDATES))
                result = cache.retire(root, proof, CANDIDATES, lambda: {'fixture_quiescence': True})
                self.assertEqual(result['removed_files'], 2)
                cache.residue(root, proof, CANDIDATES)
            self.assertEqual((root / pinned).read_bytes(), b'cited library')
            self.assertEqual((root / subtree / 'graph.bin').read_bytes(), b'cited subtree')
            self.assertEqual(outside.read_bytes(), b'shared bytes')
            self.assertTrue(all((root / c / 'shared.o').read_bytes() == b'shared bytes'
                                for c in CANDIDATES))
            self.assertFalse((root / CANDIDATES[0] / 'rebuild.rlib').exists())
            self.assertFalse((root / CANDIDATES[1] / 'rebuild.bin').exists())
            self.assertTrue(all((root / c / 'evidence.log').read_bytes() == b'retain log'
                                for c in CANDIDATES))
            self.assertTrue(all((root / c / 'unknown.json').read_bytes() == b'retain unknown'
                                for c in CANDIDATES))

    def test_added_citation_invalidates_selection_before_unlink(self):
        with tempfile.TemporaryDirectory(dir=OUT) as temporary:
            root = Path(temporary)
            proof = root / 'proof'
            proof.mkdir()
            for candidate in CANDIDATES:
                (root / candidate).mkdir(parents=True)
            name = 'target/debug/deps/newly-cited.rlib'
            (root / name).write_bytes(b'keep this')
            with selection(root, {}):
                cache.freeze(root, proof, CANDIDATES)
            with selection(root, {name: True}), self.assertRaises(AssertionError):
                cache.retire(root, proof, CANDIDATES, lambda: {'fixture_quiescence': True})
            self.assertEqual((root / name).read_bytes(), b'keep this')
            self.assertFalse((proof / 'retire_intent.json').exists())

    def test_new_planner_retains_original_safety_refusals(self):
        # Run the unchanged baseline bank against the new planner, apart from
        # the deliberately replaced whole-incremental hardlink refusal. The
        # preceding positive proves those hardlinks are retained instead.
        names = [name for name in unittest.defaultTestLoader.getTestCaseNames(controls.CacheControls)
                 if name != 'test_incremental_hardlink_refuses']
        with selection(ROOT, {}):
            suite = unittest.TestSuite(controls.CacheControls(name) for name in names)
            result = unittest.TextTestRunner(verbosity=1).run(suite)
        self.assertTrue(result.wasSuccessful())


def main():
    global PROOF
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=(
        'controls', 'freeze', 'protect-before', 'retire', 'residue', 'protect-after', 'qualify'))
    parser.add_argument('--confirm', action='store_true')
    parser.add_argument('--attempt', type=int, default=1)
    args = parser.parse_args()
    assert args.attempt > 0, 'attempt must be positive'
    PROOF = OUT / f'compiler-{args.attempt}'
    controls_path = controls_record(OUT, args.attempt)
    OUT.mkdir(exist_ok=True)
    controls_path.parent.mkdir(exist_ok=True)
    # The earlier fixture controls are parameterized through cache.OUT only;
    # their old checkpoint entrypoint and receipt destinations are never used.
    cache.OUT = OUT
    with (OUT / 'operation.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return action(args, controls_path)


def action(args, controls_path):
    if args.action == 'controls':
        suite = unittest.TestSuite((
            unittest.defaultTestLoader.loadTestsFromTestCase(controls.CacheControls),
            unittest.defaultTestLoader.loadTestsFromTestCase(BindingControls),
            unittest.defaultTestLoader.loadTestsFromTestCase(SelectiveControls)))
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        cache.save(controls_path, dict(
            exit_code=0 if result.wasSuccessful() else 1, tests=result.testsRun,
            binding=binding(), finished_at=cache.now()))
        return 0 if result.wasSuccessful() else 1
    with selection(ROOT, binding()['references']):
        return selected_action(args, controls_path)


def selected_action(args, controls_path):
    if args.action == 'freeze':
        scope()
        current = binding()
        check_selection_binding(current, current)
        qualified_controls = json.loads(controls_path.read_text())
        assert qualified_controls['exit_code'] == 0
        check_selection_binding(qualified_controls['binding'], current)
        PROOF.mkdir(exist_ok=False)
        result = cache.freeze(ROOT, PROOF, CANDIDATES)
        assert all('.git' not in row['path'].split('/') for row in cache.records(PROOF))
        cache.save(PROOF / 'binding.json', current)
    elif args.action == 'protect-before':
        check_selection_binding(json.loads((PROOF / 'binding.json').read_text()), binding())
        result = protected()
        cache.save(PROOF / 'protected_before.json', result)
        result = dict(identities=len(result['entries']),
                      hashes=sum('sha256' in row for row in result['entries'].values()))
    elif args.action == 'retire':
        assert args.confirm, 'explicit --confirm required'
        scope()
        check_selection_binding(json.loads((PROOF / 'binding.json').read_text()), binding())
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
                      scope='selective deps/incremental; cited/hardlinked/unknown entries retained; exact residue/named protection, not exclusive physical recovery')
        cache.save(PROOF / 'qualified.json', result)
    print(json.dumps(result, indent=2), flush=True)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
