"""Original source and framing controls for prune_window_recipe.py."""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import prune_window_recipe as recipe


class PruneWindowRecipeControls(unittest.TestCase):
    def authored(self):
        revision = recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0758')
        return recipe.driver.GitSources(ROOT, revision).read(recipe.FIXTURE)

    def test_exact_seven_original_requests_recovery_and_assertions_survive(self):
        module = recipe.experiment_source(self.authored())
        self.assertEqual(recipe.driver.identity(module), {'bytes': 6643,
            'sha256': '89ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc'})
        self.assertEqual(len(module.splitlines()), 169)
        self.assertEqual(module.count(b'#[tokio::test]'), 7)
        for request in (b'"negative", -1, 400', b'"zero", 0, 200', b'"normal", 60, 200',
                        b'"supported_large", 86400, 200', b'"duration_overflow", i64::MAX, 400',
                        b'"date_overflow", chrono::Duration::MAX.num_seconds(), 400',
                        b'"store_unsupported", 315_360_000_000, 400'):
            self.assertIn(request, module)
        self.assertIn(b'assert_eq!(recovery["status"], 200, "healthy public recovery");', module)
        self.assertIn(b'assert_eq!(reply["status"], desired_status, "supported-window contract");', module)
        self.assertIn(b'"recovery": recovery, "recovered": recovered})', module)
        self.assertNotIn(b'assert_receipts_and_state', module)
        self.assertNotIn(b'async fn h_supported_bc_window', module)
        self.assertNotIn(b'async fn i_store_boundary_codec', module)
        self.assertNotIn(b'let observation', module)

    def test_changed_or_ambiguous_recovery_seams_refuse(self):
        authored = self.authored()
        for before, after in (
            (b'async fn h_supported_bc_window()', b'async fn changed_bc_window()'),
            (b'fn assert_receipts_and_state(', b'fn changed_state_helper('),
            (b'//! Matched prune-window controls, promoted from DOC0302 for R0758.', b'//! changed header'),
            (b'    println!("PRUNE_WINDOW_JSON {observation}");', b'    println!("changed observation");'),
            (b'"recovered": recovered})', b'"changed_recovered": recovered})'),
        ):
            self.assertEqual(authored.count(before), 1)
            with self.subTest(before=before), self.assertRaises(ValueError):
                recipe.experiment_source(authored.replace(before, after, 1))
        with self.assertRaises(ValueError):
            recipe.experiment_source(authored + b'\n#[tokio::test]\nasync fn h_supported_bc_window()')

    def test_actual_generation_preserves_two_context_markers_and_all_source_states(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-window-recipe-control-') as name:
            output = Path(name) / 'baseline.patch'
            receipt = recipe.generate(ROOT, output.relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            self.assertEqual(receipt['published_patch'], {'bytes': 7530,
                'sha256': '1d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd'})
            self.assertEqual(receipt['raw_patch'], {'bytes': 7532,
                'sha256': 'beadd0875a29808718b1cb503a3c69c7ae02f6e44065639a418827c7a26a6615'})
            raw = (ROOT / receipt['work'] / 'raw.patch').read_bytes()
            self.assertEqual([i for i, line in enumerate(raw.splitlines(keepends=True)) if line == b' \n'], [7, 13])
            self.assertEqual(b''.join(b'\n' if line == b' \n' else line for line in raw.splitlines(keepends=True)), output.read_bytes())
            self.assertEqual([row['returncode'] for row in receipt['mechanics']], [0] * 6)
            with self.assertRaisesRegex(ValueError, 'fresh patch and receipt'):
                recipe.generate(ROOT, output.relative_to(ROOT))


if __name__ == '__main__':
    unittest.main()
