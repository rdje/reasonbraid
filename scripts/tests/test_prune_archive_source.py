"""Archive custody for prune_archive_source.py, prune_repair_prepare.py and prune_adjacent_prepare.py."""
import copy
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
import prune_archive_source as source
import prune_repair_prepare as consumer
import prune_adjacent_prepare as adjacent


class PruneArchiveControls(unittest.TestCase):
    def test_real_consumer_preparation_materializes_exact_source_without_overwrite(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-archive-control-') as name:
            work = Path(name)
            receipt = consumer.source_only((work / 'source.json').relative_to(ROOT))
            self.assertTrue(receipt['qualified'])
            expected = {'bytes': 26036,
                'sha256': 'b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760'}
            self.assertEqual(receipt['source_reconstruction']['published_patch'], expected)
            destination = (work / 'bank.patch').relative_to(ROOT)
            entry = source.materialize(ROOT, destination, receipt)
            self.assertEqual(entry, {'path': destination.as_posix(), **expected})
            body = (ROOT / destination).read_bytes()
            self.assertEqual(source.materialize(ROOT, destination, receipt), entry)
            self.assertEqual((ROOT / destination).read_bytes(), body)
            (ROOT / destination).write_bytes(b'previous output')
            with self.assertRaisesRegex(ValueError, 'retain it without overwrite'):
                source.materialize(ROOT, destination, receipt)
            self.assertEqual((ROOT / destination).read_bytes(), b'previous output')

    def test_broken_source_custody_and_linked_files_refuse(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-archive-custody-') as name:
            work = Path(name)
            receipt = source.prepare(ROOT, (work / 'source.json').relative_to(ROOT))
            destination = (work / 'bank.patch').relative_to(ROOT)
            mutations = []
            changed = copy.deepcopy(receipt)
            changed['qualified'] = False
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['source_reconstruction']['mechanics'][-1]['returncode'] = 1
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['producer_inputs'].clear()
            mutations.append(changed)
            changed = copy.deepcopy(receipt)
            changed['archive']['bytes'] += 1
            mutations.append(changed)
            for changed in mutations:
                with self.assertRaises(ValueError):
                    source.materialize(ROOT, destination, changed)
            linked = work / 'linked.patch'
            linked.symlink_to(ROOT / receipt['archive']['path'])
            with self.assertRaises(ValueError):
                source.materialize(ROOT, linked.relative_to(ROOT), receipt)
            changed = copy.deepcopy(receipt)
            changed['archive']['path'] = linked.relative_to(ROOT).as_posix()
            with self.assertRaises(ValueError):
                source.materialize(ROOT, destination, changed)
            with self.assertRaises(ValueError):
                source.materialize(ROOT, Path('docs/baseline.patch'), receipt)
            original = ROOT / receipt['archive']['path']
            original.write_bytes(original.read_bytes() + b'changed')
            with self.assertRaisesRegex(ValueError, 'identity changed'):
                source.materialize(ROOT, destination, receipt)
            self.assertFalse((ROOT / destination).exists())

    def test_failure_receipt_and_existing_custody_remain_unqualified_and_intact(self):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-archive-failure-') as name:
            destination = Path(name) / 'source.json'
            with patch.object(source.recipe, 'generate', side_effect=ValueError('controlled source failure')), \
                    self.assertRaisesRegex(ValueError, 'controlled source failure'):
                source.prepare(ROOT, destination.relative_to(ROOT))
            raw = destination.read_bytes()
            receipt = json.loads(raw)
            self.assertFalse(receipt['qualified'])
            self.assertIn('producer_inputs', receipt)
            self.assertEqual(receipt['error'], 'controlled source failure')
            with self.assertRaises(ValueError):
                source.prepare(ROOT, destination.relative_to(ROOT))
            self.assertEqual(destination.read_bytes(), raw)

    def test_explicit_source_cli_bypasses_native_bank_and_modes_are_exclusive(self):
        with patch.object(consumer, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(consumer, 'build') as build, redirect_stdout(io.StringIO()) as output:
            consumer.main(['--source-only', 'target/FRESH/source.json'])
            prepare.assert_called_once_with('target/FRESH/source.json')
            build.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            consumer.main(['--check-existing', '--source-only', 'target/FRESH/source.json'])
        self.assertEqual(refused.exception.code, 2)

    def test_adjacent_archive_loop_never_reads_the_specific_prune_blob(self):
        names = [adjacent.ART + f'/older-{index}.patch' for index in range(19)]
        retired = adjacent.ART + '/admin_prune_retirement_baseline.patch'
        calls = []

        def historical_git(*arguments):
            if arguments[0] == 'ls-tree':
                return ('\0'.join(names + [retired]) + '\0').encode()
            self.assertEqual(arguments[0], 'show')
            name = arguments[1].removeprefix(adjacent.BASE + ':')
            self.assertIn(name, names, 'the generated prune blob must never be requested')
            calls.append(name)
            return name.encode()

        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='prune-adjacent-archive-') as name:
            work = Path(name)
            regenerate = source.prepare
            with patch.object(adjacent, 'git', side_effect=historical_git), \
                    patch.object(adjacent, 'ARCHIVE', (work / Path(retired).name).relative_to(ROOT).as_posix()), \
                    patch.object(source, 'prepare', side_effect=lambda root:
                        regenerate(root, (work / 'source.json').relative_to(root))):
                archives, archive, producers = adjacent.archive_inputs()
            self.assertEqual(calls, names)
            self.assertEqual(len(archives), 20)
            self.assertNotIn(retired, archives)
            self.assertEqual(archives[archive['path']], {key: archive[key] for key in ('bytes', 'sha256')})
            self.assertEqual(producers, source.producer_inputs(ROOT))
            self.assertEqual(archive['bytes'], 26036)
            self.assertEqual(archive['sha256'],
                'b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760')

    def test_adjacent_bad_membership_and_explicit_source_dispatch(self):
        for names in (['older.patch'] * 20, [f'older-{index}.patch' for index in range(20)]):
            with patch.object(adjacent, 'git', return_value=('\0'.join(names) + '\0').encode()), \
                    self.assertRaisesRegex(AssertionError, 'twenty-archive membership'):
                adjacent.archive_inputs()
        with patch.object(adjacent, 'source_only', return_value={'qualified': True}) as prepare, \
                patch.object(adjacent, 'prepare_full_bank') as build, redirect_stdout(io.StringIO()) as output:
            adjacent.main(['--source-only', 'target/FRESH/source.json'])
            prepare.assert_called_once_with('target/FRESH/source.json')
            build.assert_not_called()
            self.assertEqual(json.loads(output.getvalue()), {'qualified': True})


if __name__ == '__main__':
    unittest.main()
