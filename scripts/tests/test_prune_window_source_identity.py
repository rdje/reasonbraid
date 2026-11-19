"""Named-source and replay controls for prune_window_repair_source.py."""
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
import prune_window_repair_source as checker


class PruneWindowIdentityControls(unittest.TestCase):
    def test_actual_named_pair_preserves_predicates_all_eight_faults_and_four_replays(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-identity-control-') as name:
            output = Path(name) / 'source.json'
            result = checker.identity(output.relative_to(ROOT), from_git=True)
            self.assertTrue(result['qualified'])
            self.assertTrue(result['api_non_doc_tokens_exact'])
            self.assertTrue(result['caller_admission_retention_effect_inverse_exact'])
            self.assertEqual(result['matched_original_module']['bytes'], 6643)
            self.assertEqual(result['copied_faults'], ['unchecked_duration', 'wrong_floor', 'caller_mode',
                'retention_tenant', 'quarantine', 'dto_field', 'snapshot_field', 'matched_request'])
            self.assertEqual([row['returncode'] for row in result['public_git_operations']], [0] * 4)
            self.assertEqual(result['source_pair']['before']['unit'], 'REASONBRAID-DOC-0302')
            self.assertEqual(result['source_pair']['after']['unit'], 'REASONBRAID-REPAIR-0758')
            reconstruction = result['capture']['archive_source']
            self.assertEqual([row['returncode'] for row in reconstruction['source_reconstruction']['mechanics']
                + reconstruction['executed_mechanics']], [0] * 12)
            saved = output.read_bytes()
            with self.assertRaisesRegex(ValueError, 'preserve existing custody'):
                checker.identity(output.relative_to(ROOT), from_git=True)
            self.assertEqual(output.read_bytes(), saved)

    def test_predicate_text_and_fault_body_are_exact_authored_r0758_source(self):
        driver = checker.archive_source.recipe.driver
        revision = driver.resolve(ROOT, 'REASONBRAID-REPAIR-0758')
        path = 'docs/tasks/artifacts/peer-collab/prune_window_repair_source.py'
        before = driver.GitSources(ROOT, revision).read(path).decode()
        after = (ROOT / path).read_text()
        def functions(source):
            return {node.name: ast.get_source_segment(source, node) for node in ast.parse(source).body
                    if isinstance(node, ast.FunctionDef)}
        old, new = functions(before), functions(after)
        for name in ('without_docs', 'check'):
            self.assertEqual(new[name], old[name])
        original_faults = before[before.index('    faults = []', before.index('def main():')):before.index('    verified.update(')]
        moved = new['falsify'].split('\n', 1)[1].removesuffix('    return faults')
        self.assertEqual(moved, original_faults)

    def test_failed_inverse_cannot_qualify_from_successful_capture(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-identity-failure-') as name:
            output = Path(name) / 'source.json'
            with patch.object(checker, 'check', side_effect=ValueError('controlled source inverse failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled source inverse failure'):
                checker.identity(output.relative_to(ROOT), from_git=True)
            receipt = json.loads(output.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['capture']['qualified'])
            self.assertNotIn('returncode', receipt)
            self.assertEqual(receipt['error'], 'controlled source inverse failure')

    def test_copied_replay_refuses_wrong_complete_source_bytes_and_keeps_real_exits(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-replay-fault-') as name:
            work = Path(name)
            capture = checker.capture.source_only((work / 'capture.json').relative_to(ROOT))
            reconstruction = capture['archive_source']['source_reconstruction']
            original = ROOT / reconstruction['work'] / 'before' / checker.TEST
            module = checker.archive_source.archive_path(ROOT, capture['matched_original_module']).read_bytes()
            with self.assertRaisesRegex(AssertionError, 'complete copied replay source'):
                checker.replay({checker.TEST: original.read_bytes()}, b'wrong expanded source', module,
                    capture['archive'], work / 'proof')
            rows = json.loads((work / 'source_replay.json').read_text())
            self.assertEqual([row['returncode'] for row in rows], [0, 0])
            for index in range(2):
                self.assertTrue((work / f'source-replay-{index}.stdout.log').is_file())
                self.assertTrue((work / f'source-replay-{index}.stderr.log').is_file())
            with self.assertRaisesRegex(ValueError, 'fresh copied source replay'):
                checker.replay({checker.TEST: original.read_bytes()}, b'', module, capture['archive'], work / 'proof')

    def test_default_mode_preserves_existing_receipt_and_missing_capture_namespace(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-current-refusal-') as name:
            work = Path(name)
            missing = work / 'missing'
            with patch.object(checker, 'OUT', missing), redirect_stderr(io.StringIO()):
                self.assertEqual(checker.main([]), 1)
            self.assertFalse(missing.exists())
            existing = work / 'existing'
            existing.mkdir()
            receipt = existing / 'source_identity.json'
            receipt.write_bytes(b'previous source proof')
            with patch.object(checker, 'OUT', existing), patch.object(checker, 'current_capture') as capture, \
                    redirect_stderr(io.StringIO()):
                self.assertEqual(checker.main([]), 1)
            capture.assert_not_called()
            self.assertEqual(receipt.read_bytes(), b'previous source proof')
            self.assertEqual(list(existing.iterdir()), [receipt])

    def test_cli_dispatch_and_bad_usage_are_scoped(self):
        with patch.object(checker, 'identity', return_value={'qualified': True}) as identity, \
                redirect_stdout(io.StringIO()) as output:
            self.assertEqual(checker.main(['--from-git', 'target/fresh.json']), 0)
            identity.assert_called_once_with('target/fresh.json', from_git=True)
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            checker.main(['--from-git'])
        self.assertEqual(refused.exception.code, 2)


if __name__ == '__main__':
    unittest.main()
