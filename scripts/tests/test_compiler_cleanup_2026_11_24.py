"""Current compiler roots/citations/handles and original selective safety.

Subjects: compiler_cleanup_2026_11_24.py.
Only disposable same-volume fixtures are removed; no real cache is retired.
"""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/'docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/compiler_cleanup_2026_11_24.py'
spec=importlib.util.spec_from_file_location('current_compiler_cleanup',SOURCE)
cleanup=importlib.util.module_from_spec(spec)
spec.loader.exec_module(cleanup)


class CurrentCleanupControls(unittest.TestCase):
    def test_output_stays_in_owned_ignored_volume_and_never_follows_alias(self):
        with self.assertRaises(ValueError):
            cleanup.checked_output(Path('/outside-project'))
        with self.assertRaises(AssertionError):
            cleanup.checked_output(ROOT/'docs/forbidden-output')
        parent=ROOT/'target/cleanup_2026-11-24/control-fixtures'
        parent.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as temporary:
            root=Path(temporary)
            (root/'real').mkdir()
            os.symlink(root/'real',root/'alias')
            with self.assertRaises(AssertionError):
                cleanup.checked_output(root/'alias'/'output')
            self.assertFalse((root/'real'/'output').exists())

    def test_every_declared_root_has_exact_citation_coverage(self):
        for root in cleanup.CANDIDATES:
            value=root+'/cited/subtree/file.o'
            self.assertEqual(cleanup.CITATION.findall('before '+value+' after'),[value])
        self.assertEqual(cleanup.CITATION.findall('other/target/deps/file.o'),[])

    def test_native_handles_cover_legacy_and_current_parents_and_boundaries(self):
        root=Path('/fixture-project')
        for name in ('target/debug/deps/held.rlib','target/cargo-build/debug/deps/held.o',
                     'target/cargo-build/release/incremental','target/cargo-build/.lock'):
            self.assertEqual(cleanup.active_handles('p123\nf4\nn'+str(root/name)+'\n',root),
                             [str(root/name)])
        self.assertEqual(cleanup.active_handles('n/fixture-project/target/debug-other/held.o\n',root),[])
        self.assertEqual(cleanup.active_handles('n/other-project/target/cargo-build/debug/deps/file.o\n',root),[])

    def test_exact_pinned_runtime_does_not_exempt_other_open_files(self):
        root=Path('/fixture-project')
        runtime=root/cleanup.LIVE_CLI
        other=[root/'target/debug/rb-copy',root/'target/debug/deps/held.o',
               root/'target/cargo-build/debug/incremental/held.bin']
        handles=''.join(f'n{path}\n' for path in [runtime,*other])
        self.assertEqual(cleanup.active_handles(handles,root),[str(path) for path in [runtime,*other]])
        self.assertEqual(cleanup.active_handles(handles,root,(cleanup.LIVE_CLI,)),[str(path) for path in other])

    def test_protected_runtime_pin_covers_original_bytes_and_named_identity(self):
        out=ROOT/'target/cleanup_2026-11-24/control-fixtures'
        out.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(dir=out) as temporary,cleanup.operation(out) as op:
            root=Path(temporary)
            runtime=root/cleanup.LIVE_CLI
            runtime.parent.mkdir(parents=True)
            runtime.write_bytes(b'original executable')
            with patch.object(cleanup,'ROOT',root):
                original=cleanup.live_cli_identity(op)
                self.assertEqual(original['path'],cleanup.LIVE_CLI)
                runtime.write_bytes(b'a different executable')
                self.assertNotEqual(cleanup.live_cli_identity(op)['sha256'],original['sha256'])
                runtime.unlink()
                runtime.symlink_to(root/'other')
                with self.assertRaises(OSError):
                    cleanup.live_cli_identity(op)

    def test_all_roots_preserve_citations_hardlinks_logs_unknown_and_exact_residue(self):
        out=ROOT/'target/cleanup_2026-11-24/control-fixtures'
        out.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(dir=out) as temporary,cleanup.operation(out) as op:
            root=Path(temporary)
            proof=root/'proof';proof.mkdir()
            shared=root/'shared';shared.write_bytes(b'unique keeper')
            references={}
            for candidate in cleanup.CANDIDATES:
                directory=root/candidate;directory.mkdir(parents=True)
                rebuild='rebuild.bin' if candidate.endswith('/incremental') else 'rebuild.rlib'
                (directory/rebuild).write_bytes(b'rebuild')
                (directory/'cited').mkdir()
                (directory/'cited/kept.o').write_bytes(b'cited subtree')
                (directory/'evidence.log').write_bytes(b'original log')
                (directory/'source.rs').write_bytes(b'unknown authored input')
                os.link(shared,directory/'shared.o')
                references[candidate+'/cited']=True
            with op.selection(root,references):
                op.cache.freeze(root,proof,cleanup.CANDIDATES)
                result=op.cache.retire(root,proof,cleanup.CANDIDATES,
                                      lambda:dict(fixture_quiescence=True))
                self.assertEqual(result['removed_files'],6)
                self.assertEqual(result['logical_bytes'],6*len(b'rebuild'))
                op.cache.residue(root,proof,cleanup.CANDIDATES)
            self.assertEqual(shared.read_bytes(),b'unique keeper')
            for candidate in cleanup.CANDIDATES:
                directory=root/candidate
                self.assertEqual((directory/'cited/kept.o').read_bytes(),b'cited subtree')
                self.assertEqual((directory/'shared.o').read_bytes(),b'unique keeper')
                self.assertEqual((directory/'evidence.log').read_bytes(),b'original log')
                self.assertEqual((directory/'source.rs').read_bytes(),b'unknown authored input')

    def test_new_modern_citation_invalidates_frozen_plan_before_unlink(self):
        out=ROOT/'target/cleanup_2026-11-24/control-fixtures'
        out.mkdir(parents=True,exist_ok=True)
        with tempfile.TemporaryDirectory(dir=out) as temporary,cleanup.operation(out) as op:
            root=Path(temporary);proof=root/'proof';proof.mkdir()
            for candidate in cleanup.CANDIDATES:
                (root/candidate).mkdir(parents=True)
            name='target/cargo-build/release/deps/new-cited.rlib'
            (root/name).write_bytes(b'keep original')
            with op.selection(root,{}):
                op.cache.freeze(root,proof,cleanup.CANDIDATES)
            with op.selection(root,{name:True}),self.assertRaises(AssertionError):
                op.cache.retire(root,proof,cleanup.CANDIDATES,lambda:dict(fixture_quiescence=True))
            self.assertEqual((root/name).read_bytes(),b'keep original')
            self.assertFalse((proof/'retire_intent.json').exists())


if __name__=='__main__':
    unittest.main()
