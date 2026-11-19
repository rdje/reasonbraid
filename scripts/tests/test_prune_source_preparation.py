"""Controls for prune_baseline_outputs.py, both setups, prune_run_and_collect.py
and prune_qualify_baseline.py; source-only projection and native input custody.
"""
import ast
import json
import copy
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import admin_node_projection as preparation
import admin_node_recipe
import prune_baseline_projection as projection
import prune_baseline_setup as legacy
import prune_baseline_setup_from_git as git_setup
import prune_baseline_outputs as outputs
import adjudication_projection
import prune_verify_restored


class PruneSourcePreparationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = admin_node_recipe.original_controls(ROOT).decode()

    def test_pure_prune_projection_keeps_four_orders_and_original_stored_premise(self):
        candidate, report = projection.project(self.original)
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertEqual(len(report['common_helpers']), 17)
        self.assertIn('"min_age_seconds"', candidate)
        self.assertIn('retained quarantine evidence', candidate)
        self.assertIn('ADMIN_PRUNE_JSON', candidate)
        self.assertNotIn('Verb::', candidate)
        with self.assertRaises(AssertionError):
            projection.project(self.original.replace('    attempt: String,', '    changed: String,'))

    def test_both_entry_points_exercise_real_writer_and_exact_original_outputs(self):
        for consumer in (legacy, git_setup):
            with self.subTest(consumer=consumer.__name__), tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-writer-controls-') as name:
                destination = Path(name) / 'source.json'
                receipt = consumer.source_only(destination.relative_to(ROOT))
                self.assertTrue(receipt['qualified'])
                self.assertEqual(receipt['formatted'], {'bytes': 24646,
                    'sha256': '5562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f'})
                result = receipt['outputs']
                source = receipt['predecessor_source']
                self.assertEqual(source['profile'], 'duplicate-repaired')
                self.assertFalse(source['native_qualification'])
                self.assertEqual(receipt['producer_inputs'], outputs.producer_inputs(ROOT, source))
                bank = {'predecessor_source': source, 'producers': receipt['producer_inputs'],
                        'expected_suites': [{'suite': 'administrative_effects', 'named_results': result['expected']}]}
                self.assertEqual(len(outputs.verify_bank(ROOT, bank)), 80)
                self.assertEqual(result['archive']['bytes'], 26036)
                self.assertEqual(result['archive']['sha256'],
                    'b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760')
                original_source = outputs.registries.generate(ROOT,
                    (Path(name) / 'original.json').relative_to(ROOT), 'prune-original')
                self.assertEqual(result['expected'],
                    outputs.registries.verified(ROOT, original_source, 'prune-original'))
                self.assertEqual(len(result['expected']), 84)
                self.assertEqual(list(result['expected'].values()).count('FAILED'), 2)
                for key in ('archive', 'raw', 'expectations'):
                    self.assertTrue(result[key]['path'].startswith('target/'))
                    self.assertTrue((ROOT / result[key]['path']).is_file())
                self.assertEqual(len(receipt['output_mechanics']), 6)
                self.assertTrue(all(step['returncode'] == 0 for step in receipt['output_mechanics']))
                raw = destination.read_bytes()
                with self.assertRaises(ValueError):
                    consumer.source_only(destination.relative_to(ROOT))
                self.assertEqual(destination.read_bytes(), raw)

    def test_writer_refuses_source_paths_existing_output_and_wrong_population(self):
        with self.assertRaises(ValueError):
            outputs.write_outputs(ROOT, Path('docs/baseline.patch'), b'', b'', {})
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-output-controls-') as name:
            work = Path(name)
            source = outputs.predecessor(ROOT, (work / 'source' / 'prior.json').relative_to(ROOT))
            prior = outputs.predecessor_values(ROOT, source)
            self.assertEqual(len(outputs.expected_results(prior)), 84)
            changed_name = dict(prior)
            changed_name['unexpected'] = changed_name.pop(next(iter(prior)))
            changed_result = dict(prior)
            changed_result[next(iter(prior))] = 'FAILED'
            for bad in ({**prior, 'unexpected': 'ok'}, changed_name, changed_result,
                        dict(reversed(list(prior.items())))):
                with self.subTest(population=list(bad)[:1]), self.assertRaises(ValueError):
                    outputs.expected_results(bad)
            folder = work / 'outputs'
            folder.mkdir()
            destination = folder / 'baseline.patch'
            destination.write_bytes(b'existing')
            with self.assertRaises(ValueError):
                outputs.write_outputs(ROOT, destination.relative_to(ROOT), b'', b'', source)
            self.assertEqual(destination.read_bytes(), b'existing')
            self.assertEqual(sorted(path.name for path in folder.iterdir()), ['baseline.patch'])

    def test_bank_requires_source_pair_exact_population_and_complete_producer_pins(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-prior-custody-') as name:
            source = outputs.predecessor(ROOT, (Path(name) / 'prior.json').relative_to(ROOT))
            prior = outputs.predecessor_values(ROOT, source)
            bank = {'predecessor_source': source, 'producers': outputs.producer_inputs(ROOT, source),
                    'expected_suites': [{'suite': 'administrative_effects',
                                        'named_results': outputs.expected_results(prior)}]}
            self.assertEqual(outputs.verify_bank(ROOT, bank), prior)
            mutations = []
            missing = copy.deepcopy(bank)
            del missing['predecessor_source']
            mutations.append(missing)
            for field in ('profile', 'source', 'producer_inputs', 'qualified', 'native_qualification'):
                bad = copy.deepcopy(bank)
                bad['predecessor_source'][field] = None
                mutations.append(bad)
            bad = copy.deepcopy(bank)
            bad['expected_suites'][0]['named_results'].pop(next(iter(prior)))
            mutations.append(bad)
            for field in (source['result']['path'], source['receipt'], outputs.SOURCE_FILES[0]):
                bad = copy.deepcopy(bank)
                del bad['producers'][field]
                mutations.append(bad)
            bad = copy.deepcopy(bank)
            bad['producers'][source['receipt']]['sha256'] = '0' * 64
            mutations.append(bad)
            for bad in mutations:
                with self.assertRaises(ValueError):
                    outputs.verify_bank(ROOT, bad)
            for filename in (source['result']['path'], source['receipt']):
                path = ROOT / filename
                original = path.read_bytes()
                try:
                    path.write_bytes(original + b' ')
                    with self.assertRaises(ValueError):
                        outputs.verify_bank(ROOT, bank)
                finally:
                    path.write_bytes(original)
            self.assertEqual(outputs.verify_bank(ROOT, bank), prior)

    def test_collector_and_qualifier_check_receipt_immediately_after_bank_load(self):
        # The collector must refuse before reading the run census or opening output;
        # the qualifier must refuse before reader/raw use or a report write.
        base = ROOT / 'docs/tasks/artifacts/peer-collab'
        for filename in ('prune_run_and_collect.py', 'prune_qualify_baseline.py'):
            tree = ast.parse((base / filename).read_text())
            if filename == 'prune_run_and_collect.py':
                nodes, name = tree.body, 'BANK'
                wanted = ast.parse('baseline_outputs.verify_bank(ROOT, BANK)').body[0]
            else:
                nodes = next(node.body for node in tree.body
                             if isinstance(node, ast.FunctionDef) and node.name == 'main')
                name = 'bank'
                wanted = ast.parse('previous = baseline_outputs.verify_bank(ROOT, bank)').body[0]
            positions = [index for index, node in enumerate(nodes) if isinstance(node, ast.Assign)
                         and any(isinstance(target, ast.Name) and target.id == name for target in node.targets)]
            self.assertEqual(len(positions), 1)
            self.assertEqual(ast.dump(nodes[positions[0] + 1]), ast.dump(wanted))

    def test_failed_writer_cannot_qualify_after_projection_success(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-writer-failure-') as name:
            destination = Path(name) / 'failure.json'
            with patch.object(outputs, 'write_outputs', side_effect=ValueError('controlled writer failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled writer failure'):
                legacy.source_only(destination.relative_to(ROOT))
            receipt = json.loads(destination.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertTrue(receipt['projection_receipt']['qualified'])
            self.assertEqual(receipt['error'], 'controlled writer failure')
            self.assertNotIn('output_mechanics', receipt)

    def test_adjacent_adjudication_uses_its_frozen_lexer_after_projection_refactor(self):
        candidate, report = adjudication_projection.project(self.original)
        self.assertEqual(candidate.count('#[tokio::test]'), 4)
        self.assertEqual(report['wrappers'], 4)
        self.assertIn('"verdict":"failed_known"', candidate)
        self.assertNotIn('Verb::', candidate)

    def test_restored_verifier_requires_source_identity_and_six_successful_mechanics(self):
        source = self.original.encode()
        mechanics = [{'returncode': 0} for _ in range(6)]
        receipt = {'qualified': True, 'scope': 'Source reconstruction control',
                   'after': {preparation.ORIGINAL_MODULE: preparation.identity(source)},
                   'mechanics': mechanics}
        prune_verify_restored.verify_original_source(receipt, source, mechanics)
        refused = copy.deepcopy(receipt)
        refused['qualified'] = False
        failed = copy.deepcopy(receipt)
        failed['mechanics'][0]['returncode'] = 1
        for saved, body, steps in ((refused, source, mechanics),
                                   (receipt, source + b'changed', mechanics),
                                   (receipt, source, mechanics[:-1]),
                                   (failed, source, failed['mechanics'])):
            with self.assertRaises(AssertionError):
                prune_verify_restored.verify_original_source(saved, body, steps)

    def test_existing_receipt_and_failed_projection_cannot_qualify(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-preparation-controls-') as name:
            destination = Path(name) / 'source.json'
            destination.write_text('existing')
            with self.assertRaises(ValueError):
                preparation.prepare(ROOT, destination.relative_to(ROOT), projection.project,
                                    'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py')
            self.assertEqual(destination.read_text(), 'existing')
            failed = Path(name) / 'failed.json'

            def refuse(source):
                raise ValueError('controlled projection failure')

            with patch.object(preparation, 'reconstruct_original', return_value=(self.original.encode(), {})), \
                    self.assertRaisesRegex(ValueError, 'controlled projection failure'):
                preparation.prepare(ROOT, failed.relative_to(ROOT), refuse,
                    'docs/tasks/artifacts/peer-collab/prune_baseline_projection.py')
            receipt = json.loads(failed.read_text())
            self.assertFalse(receipt['qualified'])
            self.assertEqual(receipt['error'], 'controlled projection failure')
            self.assertNotIn('formatted', receipt)


if __name__ == '__main__':
    unittest.main()
