"""Original quarantine population controls for admin_quarantine_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_quarantine_recipe as recipe


class QuarantineRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = recipe.driver.GitSources(ROOT,
            recipe.driver.resolve(ROOT, 'REASONBRAID-REPAIR-0750')).read(recipe.FIXTURE)

    def test_original_four_orders_keep_structured_readbacks_and_corrected_arc_import(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 613)
        self.assertEqual(body.count(b'#[tokio::test]'), 4)
        for order in ('Live', 'FreshRetired', 'QueuedRetired', 'EarlierAction'):
            self.assertEqual(body.count(f'run(Order::{order}).await;'.encode()), 1)
        self.assertIn(b'use std::sync::Arc;', body)
        self.assertIn(b'ADMIN_QUARANTINE_JSON', body)
        self.assertIn(b'#[derive(Debug, serde::Serialize)]\nstruct Wait', body)
        self.assertIn(b'B retirement cannot commit before the admitted action finishes', body)
        self.assertNotIn(b'ADMIN_QUARANTINE_SHARED', body)
        self.assertTrue(self.fixture.startswith(body))

    def test_missing_or_ambiguous_later_boundary_refuses(self):
        marker = b'\n// Shared holders discriminate accidental over-serialization: quarantine changes\n'
        for source in (self.fixture.replace(marker, b'\n// Other controls\n'), self.fixture + marker):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_historical_formatting_removes_only_the_known_new_file_index(self):
        name = recipe.driver.SUPPORT + recipe.MODULE + '.rs'
        header = f'diff --git a/{name} b/{name}\nnew file mode 100644\n'.encode()
        main = b'diff --git a/main.rs b/main.rs\nindex 12345678..abcdef12 100644\n'
        payload = b'--- /dev/null\n+++ b/fixture.rs\n@@ -0,0 +1 @@\n+index 00000000..12345678\n'
        native = main + header + b'index 00000000..fb977ece\n' + payload
        self.assertEqual(recipe.without_new_file_index(native), main + header + payload)
        for broken in (native + header, native.replace(b'index 00000000..fb977ece', b'index malformed'),
                       native.replace(header, b'other header\n')):
            with self.subTest(patch_bytes=len(broken)), self.assertRaises(ValueError):
                recipe.without_new_file_index(broken)


if __name__ == '__main__':
    unittest.main()
