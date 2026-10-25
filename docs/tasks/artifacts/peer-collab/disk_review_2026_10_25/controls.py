"""Real same-volume fixture controls; never run a real cache retirement."""
from pathlib import Path
import gzip
import json
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache


class CacheControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = Path(tempfile.mkdtemp(prefix='controls-', dir=cache.OUT))
        print('same-volume exclusive fixture root: ' + str(cls.home.relative_to(cache.ROOT)), flush=True)

    def setUp(self):
        self.root = self.home / self._testMethodName
        self.root.mkdir()
        self.output = self.root / 'proof'
        self.output.mkdir()
        self.candidates = ('target/debug/deps', 'target/debug/incremental')
        for relative in self.candidates:
            (self.root / relative).mkdir(parents=True)
        (self.root / self.candidates[0] / 'obsolete.rlib').write_bytes(b'old dependency')
        (self.root / self.candidates[1] / 'crate/session').mkdir(parents=True)
        (self.root / self.candidates[1] / 'crate/session/graph.bin').write_bytes(b'cache')
        self.protected = self.root / 'target/debug/reasonbraid-extract'
        self.protected.write_bytes(b'protected worker')

    def freeze(self):
        return cache.freeze(self.root, self.output, self.candidates)

    def act(self, guard=lambda: dict(fixture_quiescence=True)):
        return cache.retire(self.root, self.output, self.candidates, guard)

    def test_exact_retirement_keeps_worker_and_hardlinks(self):
        outside = self.root / 'outside'
        outside.write_bytes(b'shared')
        os.link(outside, self.root / self.candidates[0] / 'shared.rlib')
        self.freeze()
        result = self.act()
        self.assertEqual(result['removed_files'], 2)
        self.assertEqual(result['logical_bytes'], len(b'old dependencycache'))
        self.assertEqual(cache.residue(self.root, self.output, self.candidates)['exact_retained_entries'], 3)
        self.assertEqual(self.protected.read_bytes(), b'protected worker')
        self.assertEqual(outside.read_bytes(), b'shared')
        # Independent native filesystem enumeration, not the manifest reader.
        result = subprocess.run(['find', str(self.root / 'target/debug'), '-type', 'f'],
                                capture_output=True, text=True, check=True)
        self.assertEqual(set(result.stdout.splitlines()), {
            str(self.protected), str(self.root / self.candidates[0] / 'shared.rlib')})

    def test_changed_entry_refuses_before_any_unlink(self):
        self.freeze()
        (self.root / self.candidates[1] / 'crate/session/graph.bin').write_bytes(b'changed')
        with self.assertRaises(AssertionError):
            self.act()
        self.assertTrue((self.root / self.candidates[0] / 'obsolete.rlib').is_file())
        self.assertFalse((self.output / 'retire_intent.json').exists())

    def test_new_entry_refuses(self):
        self.freeze()
        (self.root / self.candidates[1] / 'new').write_bytes(b'new')
        with self.assertRaises((AssertionError, StopIteration)):
            self.act()
        self.assertTrue((self.root / self.candidates[0] / 'obsolete.rlib').is_file())

    def test_live_guard_refuses_before_any_unlink(self):
        self.freeze()
        def active():
            raise AssertionError('native user still active')
        with self.assertRaises(AssertionError):
            self.act(active)
        self.assertTrue((self.root / self.candidates[0] / 'obsolete.rlib').is_file())

    def test_change_after_validation_refuses_at_unlink(self):
        self.freeze()
        path = self.root / self.candidates[0] / 'obsolete.rlib'
        def mutate():
            path.write_bytes(b'new writer after initial validation')
            return dict(synthetic_post_validation_mutation=True)
        with self.assertRaises(AssertionError):
            self.act(mutate)
        self.assertEqual(path.read_bytes(), b'new writer after initial validation')
        self.assertTrue((self.root / self.candidates[1] / 'crate/session/graph.bin').is_file())

    def test_bad_checksum_refuses(self):
        self.freeze()
        manifest = self.output / 'manifest.jsonl.gz'
        with manifest.open('ab') as stream:
            stream.write(b'corrupt')
        with self.assertRaises(AssertionError):
            self.act()
        self.assertTrue((self.root / self.candidates[0] / 'obsolete.rlib').is_file())

    def test_incremental_hardlink_refuses(self):
        os.link(self.protected, self.root / self.candidates[1] / 'shared.bin')
        with self.assertRaises(AssertionError):
            self.freeze()
        self.assertEqual(self.protected.read_bytes(), b'protected worker')

    def test_symlink_refuses_without_following(self):
        os.symlink(self.protected, self.root / self.candidates[0] / 'link')
        with self.assertRaises(AssertionError):
            self.freeze()
        self.assertEqual(self.protected.read_bytes(), b'protected worker')

    def test_fifo_refuses_without_opening(self):
        os.mkfifo(self.root / self.candidates[0] / 'pipe')
        with self.assertRaises(AssertionError):
            self.freeze()

    def test_replaced_ancestor_refuses(self):
        self.freeze()
        original = self.root / self.candidates[0]
        saved = self.root / 'saved'
        original.rename(saved)
        os.symlink(saved, original)
        with self.assertRaises(OSError):
            self.act()
        self.assertEqual((saved / 'obsolete.rlib').read_bytes(), b'old dependency')

    def test_manifest_policy_change_refuses(self):
        os.link(self.protected, self.root / self.candidates[0] / 'shared.rlib')
        self.freeze()
        rows = list(cache.records(self.output))
        next(row for row in rows if row['path'].endswith('shared.rlib'))['keep'] = False
        self.rewrite(rows)
        with self.assertRaises(AssertionError):
            self.act()
        self.assertEqual(self.protected.read_bytes(), b'protected worker')

    def rewrite(self, rows):
        with gzip.open(self.output / 'manifest.jsonl.gz', 'wt') as stream:
            for row in rows:
                stream.write(json.dumps(row) + '\n')
        meta = json.loads((self.output / 'manifest.json').read_text())
        meta['manifest_sha256'] = cache.digest(self.output / 'manifest.jsonl.gz')
        (self.output / 'manifest.json').write_text(json.dumps(meta))

    def test_truncated_manifest_refuses(self):
        self.freeze()
        self.rewrite(list(cache.records(self.output))[:-1])
        with self.assertRaises(StopIteration):
            self.act()
        self.assertTrue((self.root / self.candidates[0] / 'obsolete.rlib').is_file())

    def test_extra_manifest_path_refuses(self):
        self.freeze()
        rows = list(cache.records(self.output))
        rows.append(dict(path='../outside'))
        self.rewrite(rows)
        with self.assertRaises(AssertionError):
            self.act()

    def test_unsafe_paths_refuse(self):
        for path in ('/absolute', '../outside', 'target/../outside', 'target//debug', '.'):
            with self.subTest(path=path), self.assertRaises(AssertionError):
                cache.safe_parts(path)


if __name__ == '__main__':
    unittest.main(verbosity=2)
