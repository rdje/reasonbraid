"""Representation and preservation controls for prune_window_publish_archive.py."""
import ast
import io
import json
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_publish_archive as publisher


class PruneWindowPublicationControls(unittest.TestCase):
    def test_actual_shared_writer_preserves_executed_bytes_and_exact_published_output(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-publication-control-') as name:
            output = Path(name) / 'publication.json'
            receipt = publisher.source_only(output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            report = receipt['publication']
            self.assertEqual(report['executed_archive']['bytes'], 7532)
            self.assertEqual(report['published_archive']['bytes'], 7530)
            self.assertNotEqual(report['executed_archive']['path'], report['published_archive']['path'])
            self.assertEqual(report['published_archive']['sha256'], '1d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd')
            original = publisher.archive_source.archive_path(ROOT, report['executed_archive']).read_bytes()
            published = publisher.archive_source.archive_path(ROOT, report['published_archive']).read_bytes()
            self.assertEqual((ROOT / receipt['work'] / 'archive_v1.patch').read_bytes(), original)
            self.assertEqual(report['zero_based_context_positions'], [7, 13])
            publisher.inverse(original, published, [7, 13], publisher.pin(original))
            self.assertEqual(report['copied_faults'], ['executed_bytes', 'published_bytes', 'missing_context', 'extra_context'])
            self.assertEqual([row['returncode'] for row in report['public_git_operations']], [0] * 6)
            reconstruction = receipt['archive_source']
            self.assertEqual([row['returncode'] for row in reconstruction['source_reconstruction']['mechanics']
                + reconstruction['executed_mechanics']], [0] * 12)
            saved = output.read_bytes()
            with self.assertRaises(ValueError):
                publisher.source_only(output.relative_to(ROOT))
            self.assertEqual(output.read_bytes(), saved)
            before, after = publisher.source_images(reconstruction)
            with self.assertRaisesRegex(ValueError, 'fresh published archive'):
                publisher.publish(ROOT / receipt['work'], report['executed_archive'], before, after)
            self.assertEqual(publisher.archive_source.archive_path(ROOT, report['executed_archive']).read_bytes(), original)

    def test_inverse_predicate_and_fault_body_remain_exact_frozen_source(self):
        driver = publisher.archive_source.recipe.driver
        revision = driver.resolve(ROOT, 'REASONBRAID-DOC-0302')
        path = 'docs/tasks/artifacts/peer-collab/prune_window_publish_archive.py'
        before = driver.GitSources(ROOT, revision).read(path).decode()
        after = (ROOT / path).read_text()
        def functions(source):
            return {node.name: ast.get_source_segment(source, node) for node in ast.parse(source).body
                    if isinstance(node, ast.FunctionDef)}
        old, new = functions(before), functions(after)
        self.assertEqual(new['inverse'], old['inverse'])
        original_faults = before[before.index('    faults = []'):before.index('    report = dict(')]
        self.assertEqual(new['falsify'].split('\n', 1)[1].removesuffix('    return faults'), original_faults)

    def test_wrong_representation_and_existing_replay_refuse_before_publication_writes(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-publication-input-') as name:
            work = Path(name)
            source = publisher.archive_source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            before, after = publisher.source_images(source)
            with self.assertRaisesRegex(AssertionError, 'two context markers'):
                publisher.publish(work, source['archives']['published'], before, after)
            self.assertFalse((work / 'published.patch').exists())
            (work / 'public_replay').mkdir()
            with self.assertRaisesRegex(ValueError, 'fresh publication replay'):
                publisher.publish(work, source['archives']['executed'], before, after)
            self.assertFalse((work / 'published.patch').exists())

    def test_wrong_source_bytes_refuse_after_real_git_exits_are_retained(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-publication-state-') as name:
            work = Path(name)
            source = publisher.archive_source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            before, after = publisher.source_images(source)
            after[publisher.archive_source.recipe.FIXTURE] = b'wrong candidate module'
            original = publisher.archive_source.archive_path(ROOT, source['archives']['executed']).read_bytes()
            with self.assertRaisesRegex(AssertionError, 'complete publication replay source'):
                publisher.publish(work, source['archives']['executed'], before, after)
            rows = json.loads((work / 'public_git_operations.json').read_text())
            self.assertEqual([row['returncode'] for row in rows], [0, 0])
            self.assertEqual(publisher.archive_source.archive_path(ROOT, source['archives']['executed']).read_bytes(), original)

    def test_legacy_source_path_refuses_without_mutating_native_banks(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-publication-bank-') as name:
            work = Path(name)
            body = json.dumps({'archive': {'path': 'docs/legacy.patch', 'bytes': 1, 'sha256': '0' * 64}}).encode()
            for filename in ('inputs.json', 'inputs_qualified.json'):
                (work / filename).write_bytes(body)
            with patch.object(publisher, 'OUT', work), self.assertRaises(ValueError):
                publisher.full_publication()
            self.assertFalse((work / 'publication').exists())
            self.assertFalse((work / 'inputs_published.json').exists())
            for filename in ('inputs.json', 'inputs_qualified.json'):
                self.assertEqual((work / filename).read_bytes(), body)

    def test_failed_publication_cannot_qualify_from_successful_reconstruction(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-publication-failure-') as name:
            output = Path(name) / 'publication.json'
            with patch.object(publisher, 'publish', side_effect=ValueError('controlled publication failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled publication failure'):
                publisher.source_only(output.relative_to(ROOT))
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['archive_source']['qualified'])
            self.assertEqual(receipt['error'], 'controlled publication failure')

    def test_cli_modes_are_separate_and_missing_output_refuses(self):
        with patch.object(publisher, 'source_only', return_value={'qualified': True}) as source, \
                patch.object(publisher, 'full_publication') as full, redirect_stdout(io.StringIO()):
            self.assertEqual(publisher.main(['--source-only', 'target/fresh.json']), 0)
            source.assert_called_once_with('target/fresh.json')
            full.assert_not_called()
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            publisher.main(['--source-only'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
