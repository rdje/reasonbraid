"""admission_predicate_comparison.py validates source-predicate comparisons."""
import importlib.util
from pathlib import Path
import subprocess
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
        tip, first, second = '1' * 40, '2' * 40, '3' * 40
        subject = 'CONTROL-UNIT (leaf CONTROL.1):'
        row = (first + '\0' + subject + ' first\n').encode()
        for output in (b'', row + (second + '\0' + subject + ' second\n').encode(),
                       b'malformed\0' + subject.encode() + b' title\n'):
            with patch.object(recipe, 'git', side_effect=[(tip + '\n').encode(), output]), self.assertRaises(ValueError):
                recipe.resolve(ROOT, 'CONTROL-UNIT')
        with patch.object(recipe, 'git', side_effect=[(tip + '\n').encode(), row]) as run:
            self.assertEqual(recipe.resolve(ROOT, subject), first)
            self.assertIn(tip, run.call_args.args)
            self.assertNotIn('HEAD', run.call_args.args)

    def test_explicit_history_and_full_subject_do_not_select_other_epochs(self):
        tip, first, other = '1' * 40, '2' * 40, '3' * 40
        subject = 'CONTROL-UNIT (leaf CONTROL.1):'
        rows = (first + '\0' + subject + ' original\n' + other +
                '\0CONTROL-UNIT (leaf CONTROL.2): other\n').encode()
        with patch.object(recipe, 'git', side_effect=[(tip + '\n').encode(), rows]) as run:
            self.assertEqual(recipe.resolve(ROOT, subject, history=tip), first)
            self.assertEqual(run.call_args_list[0].args, (ROOT, 'rev-parse', '--verify', tip + '^{commit}'))
        with patch.object(recipe, 'git', side_effect=[(tip + '\n').encode(), rows]), self.assertRaises(ValueError):
            recipe.resolve(ROOT, 'CONTROL-UNIT', history=tip)
        for history in ('main', '--all', 'HEAD~1', 'A' * 40, '', None):
            with patch.object(recipe, 'git') as run, self.assertRaises(ValueError):
                recipe.resolve(ROOT, subject, history=history)
            run.assert_not_called()
        for subject in ('', '--all', 'CONTROL-UNIT\nother', 'CONTROL-UNIT (leaf CONTROL.1): extra'):
            with patch.object(recipe, 'git') as run, self.assertRaises(ValueError):
                recipe.resolve(ROOT, subject)
            run.assert_not_called()

    def test_both_actual_doc0311_leaves_resolve_without_a_commit_map(self):
        unit = 'REASONBRAID-DOC-0311'
        subjects = (unit + ' (leaf PEER-COLLAB.4.3.2.2.2.3.37.2):',
                    unit + ' (leaf PEER-COLLAB.4.3.2.2.2.3.4):')
        revisions = [recipe.resolve(ROOT, subject) for subject in subjects]
        self.assertEqual(len(set(revisions)), 2)
        for revision, subject in zip(revisions, subjects):
            title = subprocess.check_output(['git', '--no-replace-objects', 'show',
                                             '-s', '--format=%s', revision], cwd=ROOT).decode().strip()
            self.assertTrue(title.startswith(subject + ' '))
        with self.assertRaisesRegex(ValueError, 'one available authored'):
            recipe.resolve(ROOT, unit)


if __name__ == '__main__':
    unittest.main()
