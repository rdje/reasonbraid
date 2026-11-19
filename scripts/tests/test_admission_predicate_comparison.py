"""admission_predicate_comparison.py validates source-predicate comparisons."""
import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
DIRECTORY = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(DIRECTORY))
spec = importlib.util.spec_from_file_location('predicate_comparison', DIRECTORY / 'admission_predicate_comparison.py')
recipe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recipe)


def row(route='GET /v1/example', *, gate='pool authorize', reaches=1, mutates=False):
    return dict(route=route, handler='handler', gate=gate, reaches=reaches, mutates=mutates)


class AdmissionPredicateComparisonControls(unittest.TestCase):
    def test_full_rows_and_individual_gate_and_closure_differences_survive(self):
        before = [row(), row('POST /v1/other', reaches=4, mutates=True)]
        after = [row(gate='identity only'), row('POST /v1/other', reaches=2, mutates=True)]
        result = recipe.compare(before, after)
        self.assertEqual(result['original_rows'], before)
        self.assertEqual(result['corrected_rows'], after)
        self.assertEqual(result['population'], dict(routes=2, mutating=1, changed_rows=2,
                         gate_changes=1, label_counts={'identity only': 1, 'pool authorize': 1}))
        self.assertEqual([item['route'] for item in result['changed_rows']],
                         ['GET /v1/example', 'POST /v1/other'])
        self.assertEqual(recipe.compare(after, list(reversed(after)))['changed_rows'], [])

    def test_duplicate_missing_and_changed_same_source_route_facts_refuse(self):
        for before, after in [([row(), row()], [row()]), ([row()], [row('GET /missing')]),
                              ([row()], [dict(row(), handler='different')]),
                              ([row()], [dict(row(), mutates=True)])]:
            with self.subTest(before=before, after=after), self.assertRaises(ValueError):
                recipe.compare(before, after)

    def test_predicate_output_types_extent_and_closed_fields_refuse(self):
        for invalid in ([], {}, [dict(row(), extra=1)], [dict(row(), reaches=True)],
                        [dict(row(), reaches=0)], [dict(row(), mutates=1)], [dict(row(), gate='')]):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                recipe.indexed_rows(invalid)

    def test_work_unit_resolution_requires_one_available_authored_revision(self):
        for output in (b'', b'one\ntwo\n'):
            with patch.object(recipe, 'git', return_value=output), self.assertRaises(ValueError):
                recipe.resolve(ROOT, 'CONTROL-UNIT')
        with patch.object(recipe, 'git', return_value=b'authored\n'):
            self.assertEqual(recipe.resolve(ROOT, 'CONTROL-UNIT'), 'authored')


if __name__ == '__main__':
    unittest.main()
