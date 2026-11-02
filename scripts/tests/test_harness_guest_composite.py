import copy
import gzip
import hashlib
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_composite as composite
import harness_guest_placement as placement
import harness_guest_program as program
import harness_guest_sources as sources
import harness_newc_stream as newc
import harness_private_store as store
import probe_harness_guest_composite as diagnostic
from harness_prepared_storage import PreparedFiles
from project_env import local_directory
from test_harness_guest_placement import fixture, pins, overlays
from test_harness_newc_stream import decode_fixed


def pin(data):
    return len(data), hashlib.sha256(data).hexdigest()


class GuestCompositeControls(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=local_directory(store.ROOT, 'target/harness-gateway-probes/test-tmp'))
        self.path = Path(self.temp.name)
        self.root = store.Directory.root(self.path)
        self.work = self.root.walk('work', create=True, private=True)
        self.inputs = self.root.walk('inputs', create=True, private=True)
        self.layers = fixture()
        for attribute, value in (('METADATA_PINS', pins(self.layers)), ('KNOWN_OVERLAYS', overlays(self.layers))):
            control = patch.object(placement, attribute, value)
            control.start(); self.addCleanup(control.stop)
        self.value = program.Program(diagnostic.INPUT, 'target/private/key', profile=program.PROFILE_ID)
        planned = placement.Placement(self.layers, self.value.entries, profile=program.PROFILE_ID)
        self.bodies = {'base': b'unchanged base fixture', 'kernel': b'kernel fixture', 'drivers': b'driver fixture'}
        for label in placement.LAYERS[1:]:
            directory = self.root.walk('fixture-' + label, create=True, private=True)
            try:
                files = PreparedFiles(directory, maximum_logical_bytes=4096, maximum_files=1)
                with files.file('archive', maximum=4096) as output:
                    emitter = newc.Emitter(planned.plans[label], output, deadline=time.monotonic()+5, cancel=lambda: False)
                    while True:
                        current = emitter.next_entry()
                        if current is None: break
                        if current.kind == 'file': emitter.write_body(b'abc')
                    emitter.finish()
                self.bodies[label] = directory.read_file('archive')
            finally: directory.close()
        self.fixed_pins = {label: pin(data) for label, data in self.bodies.items()}
        for attribute, value in (('PINS', self.fixed_pins), ('COMPRESSED_MAX', 1024*1024), ('DISK_BYTES', 4096)):
            control = patch.object(composite, attribute, value)
            control.start(); self.addCleanup(control.stop)
        for label, data in self.bodies.items(): self.inputs.create_file(label, data)
        self.locations = {label: (self.inputs, label) for label in composite.PINS}
        _, self.plan, _, maximum = composite.geometry(self.layers, self.value)
        self.files = PreparedFiles(self.work, maximum_logical_bytes=maximum, maximum_files=6)
        self.readback_count = 0

    def tearDown(self):
        self.inputs.close(); self.work.close(); self.root.close(); self.temp.cleanup()

    def assemble(self, **options):
        values = dict(deadline=time.monotonic()+5, cancel=lambda: False)
        values.update(options)
        return composite.assemble(self.files, self.locations, self.layers, self.value, **values)

    def readback(self, result, encoded=None, extents=None):
        if encoded is None: encoded = self.work.read_file('initramfs.gz')
        name = 'encoded-' + str(self.readback_count)
        self.readback_count += 1
        self.inputs.create_file(name, encoded)
        with sources.PreparedSource(self.inputs, name, pin(encoded), deadline=time.monotonic()+5, cancel=lambda: False) as source:
            return composite.public_readback(source, result['extents'] if extents is None else extents,
                                             deadline=time.monotonic()+5, cancel=lambda: False)

    def test_complete_eight_archives_generated_bodies_copies_and_sparse_disk(self):
        result = self.assemble()
        encoded = self.work.read_file('initramfs.gz')
        decoded = gzip.decompress(encoded)
        expected = b''.join(self.bodies[item['layer']] if item['layer'] in self.bodies else
                            self.work.read_file(composite.GENERATED_NAMES[item['layer']]) for item in result['extents'])
        self.assertEqual(decoded, expected)
        self.assertEqual(result['gzip']['expanded_sha256_received'], hashlib.sha256(expected).hexdigest())
        self.assertEqual(result['extents'][0]['sha256'], pin(self.bodies['base'])[1])
        rows = decode_fixed(self.work.read_file('controls.cpio'))
        self.assertEqual({name: body for name, _, body in rows[:-1]}, dict(self.value.bodies))
        self.assertEqual(self.work.read_file('kernel'), self.bodies['kernel'])
        self.assertEqual(self.work.read_file('drivers.squashfs'), self.bodies['drivers'])
        self.assertTrue(all(source['consumed_pin_verified'] for source in result['sources'].values()))
        self.assertEqual(len(result['storage']['files']), 6)
        disk = result['storage']['files'][-1]
        self.assertEqual((disk['logical_bytes'], disk['known_written_bytes']), (4096, 0))
        self.assertEqual(self.work.read_file('disk.raw'), b'\0'*4096)
        self.assertFalse(result['base_reencoded'])
        for key in ('artifact_qualified', 'image_qualified', 'launch_qualified'): self.assertIs(result[key], False)
        self.assertTrue(result['gzip']['input_checkpoint_passed'])
        self.readback_count = 0
        proof = self.readback(result)
        self.assertEqual(proof['decoded_sha256'], result['gzip']['expanded_sha256_received'])
        self.assertTrue(proof['all_extent_pins_verified'])
        self.assertTrue(composite.sparse_readback(self.work, deadline=time.monotonic()+5, cancel=lambda: False)['all_bytes_zero'])

    def test_mutated_fixed_program_refuses_before_source_or_output(self):
        self.value.bodies = dict(self.value.bodies, init=b'other')
        with patch.object(composite.sources, 'PreparedSource', side_effect=AssertionError('source opened')):
            with self.assertRaises(store.Refused): self.assemble()
        self.assertEqual(self.files.receipt()['files'], [])

    def test_invalid_reservation_location_metadata_and_precancel_refuse_upfront(self):
        for action in ('reserve', 'location', 'metadata', 'cancel'):
            with self.subTest(action=action):
                if action == 'reserve': self.files.maximum_files = 5
                if action == 'location': self.locations['kernel'] = (self.inputs, '../kernel')
                if action == 'metadata': self.layers[-1][1][1]['uid'] = 999
                with self.assertRaises(store.Refused): self.assemble(cancel=lambda: action == 'cancel')
                self.files.maximum_files = 6
                self.locations['kernel'] = (self.inputs, 'kernel')
                self.layers = fixture()
        self.assertEqual(self.files.receipt()['files'], [])

    def test_wrong_fixed_source_pin_refuses_before_generated_outputs(self):
        (self.path/'inputs/codex').write_bytes(b'x'*len(self.bodies['codex']))
        with self.assertRaises(store.Refused): self.assemble()
        self.assertEqual(self.files.receipt()['files'], [])
        self.assertEqual(os.listdir(self.path/'work'), [])

    def test_cancel_after_first_gzip_chunk_retains_owned_prefix(self):
        cancelled = False
        original = composite.gzip_encoder.Encoder.write
        def cancelling(encoder, data):
            nonlocal cancelled
            result = original(encoder, data)
            cancelled = True
            return result
        with patch.object(composite.gzip_encoder.Encoder, 'write', cancelling):
            with self.assertRaises(store.Refused): self.assemble(cancel=lambda: cancelled)
        item = self.files.receipt()['files'][-1]
        self.assertEqual((item['name'], item['state']), ('initramfs.gz', 'retained-incomplete'))
        self.assertGreaterEqual(item['known_written_bytes'], 10)
        self.assertFalse((self.path/'work/kernel').exists())

    def test_late_consumed_pin_failure_retains_gzip_without_footer(self):
        original = sources.PreparedSource.verify
        def refusing(source):
            if source.name == 'codex' and hasattr(source, 'initial_pin_verified'):
                raise store.Refused('injected final consumed source failure')
            return original(source)
        with patch.object(sources.PreparedSource, 'verify', refusing):
            with self.assertRaises(store.Refused): self.assemble()
        item = self.files.receipt()['files'][-1]
        self.assertEqual(item['state'], 'retained-incomplete')
        self.assertFalse((self.path/'work/kernel').exists())
        decoder = composite.zlib.decompressobj(31)
        decoder.decompress(self.work.read_file('initramfs.gz'))
        self.assertFalse(decoder.eof)

    def test_final_metadata_checkpoint_refuses_before_complete_gzip(self):
        original = composite.gzip_encoder.Encoder.finish
        def changed(encoder):
            (self.path/'inputs/base').chmod(0o644)
            return original(encoder)
        with patch.object(composite.gzip_encoder.Encoder, 'finish', changed):
            with self.assertRaises(store.Refused): self.assemble()
        self.assertEqual(self.files.receipt()['files'][-1]['state'], 'retained-incomplete')

    def test_compressed_ceiling_retains_reservation_and_stops_following_outputs(self):
        with patch.object(composite, 'COMPRESSED_MAX', 20):
            _, _, _, maximum = composite.geometry(self.layers, self.value)
            self.files.maximum_logical_bytes = maximum
            with self.assertRaises(store.Refused): self.assemble()
        self.assertEqual(self.files.receipt()['files'][-1]['state'], 'retained-incomplete')
        self.assertFalse((self.path/'work/disk.raw').exists())

    def test_public_readback_rejects_crc_truncation_extra_member_and_extent_forgery(self):
        result = self.assemble(); encoded = self.work.read_file('initramfs.gz'); self.readback_count = 0
        corrupt = bytearray(encoded); corrupt[-8] ^= 1
        for data in (bytes(corrupt), encoded[:-1], encoded + gzip.compress(b'extra'), encoded+b'\0'):
            with self.subTest(data_size=len(data)), self.assertRaises(store.Refused): self.readback(result, data)
        for key, bad in (('offset', True), ('bytes', True), ('sha256', 'a'*64), ('layer', 'other')):
            extents = copy.deepcopy(result['extents']); extents[0][key] = bad
            with self.assertRaises(store.Refused): self.readback(result, extents=extents)
        extents = copy.deepcopy(result['extents']); extents[-1]['sha256'] = 'a'*64
        with self.assertRaises(store.Refused): self.readback(result, extents=extents)

    def test_zero_disk_refuses_nonzero_size_change_and_cancel(self):
        self.assemble()
        with self.assertRaises(store.Refused): composite.sparse_readback(self.work, deadline=time.monotonic()+5, cancel=lambda: True)
        with (self.path/'work/disk.raw').open('r+b') as file: file.write(b'x')
        with self.assertRaises(store.Refused): composite.sparse_readback(self.work, deadline=time.monotonic()+5, cancel=lambda: False)
        (self.path/'work/disk.raw').write_bytes(b'\0')
        with self.assertRaises(store.Refused): composite.sparse_readback(self.work, deadline=time.monotonic()+5, cancel=lambda: False)

    def qualified_fixture(self, *, variant=program.DEFAULT_VARIANT):
        if variant != program.DEFAULT_VARIANT:
            self.value = program.Program(diagnostic.INPUT, 'target/private/key',
                                         profile=program.PROFILE_ID, variant=variant)
            _, self.plan, _, maximum = composite.geometry(self.layers, self.value)
            self.files = PreparedFiles(self.work, maximum_logical_bytes=maximum, maximum_files=6)
        encoding = self.assemble()
        # A small synthetic source fixture exercises the judge with the known
        # fixed-profile census counters. It never qualifies these fixture bytes
        # as the actual profile: all artifact pins remain explicitly patched.
        encoding['placement'].update(source_entries=900, source_unique_paths=855, source_overlays=45)
        child = {'outcome': 'completed', 'child_exit': 0, 'direct_child_reaped': True,
                 'group_signals_confirmed': True, 'output_complete': True, 'final_cpu_observed': True,
                 'strength': 'monitored', 'accounting_scope': 'trusted-direct-process', 'hard_caps': False,
                 'launch_qualified': False, 'cpu_observed_seconds': 0.1, 'cpu_guard_seconds': 30,
                 'footprint_guard_bytes': 128*1024*1024, 'footprint_max_observed_bytes': 20000, 'sample_count': 2,
                 'peak_memory_bytes': None, 'process_tree_cpu_seconds': None, 'process_tree_memory_bytes': None}
        result = {'scope': 'native-private-fixed-composite-artifacts', 'host_profile': 'darwin-27.0-arm64',
                  'private_relative': 'target/private/key', 'encoding': encoding, 'child': child,
                  'stderr_empty': True, 'vm_children': 0, 'provider_calls': 0,
                  'image_qualified': False, 'launch_qualified': False}
        if variant != program.DEFAULT_VARIANT:
            result['program_variant'] = variant
        result.update(diagnostic.reverify(self.work, encoding, result['private_relative'], variant=variant))
        self.assertTrue(diagnostic.qualifies(result))
        for label in ('darwin-27.0-arm64', 'darwin-27.0.1-arm64'):
            changed=copy.deepcopy(result);changed['host_profile']=label
            self.assertTrue(diagnostic.qualifies(changed))
        for label in ('darwin-27.0.2-arm64', 'darwin-27.0.1-x86_64', 'linux-27.0.1-arm64', None, True, [], {}):
            changed=copy.deepcopy(result);changed['host_profile']=label
            self.assertFalse(diagnostic.qualifies(changed))
        return result

    def test_serial_completion_reconstruction_and_complete_readback_reject_relabeling(self):
        original = self.qualified_fixture(variant=program.SERIAL_COMPLETION)
        self.assertEqual(original['encoding']['program']['program_variant'], program.SERIAL_COMPLETION)
        self.assertTrue(diagnostic.qualifies(original))
        for invalid in (program.DEFAULT_VARIANT, 'other', None, True, [], {}):
            forged = copy.deepcopy(original)
            forged['program_variant'] = invalid
            with self.subTest(invalid=invalid):
                self.assertFalse(diagnostic.qualifies(forged))
        missing = copy.deepcopy(original)
        del missing['program_variant']
        self.assertFalse(diagnostic.qualifies(missing))
        forged = copy.deepcopy(original)
        forged['encoding']['program']['program_variant'] = program.DEFAULT_VARIANT
        self.assertFalse(diagnostic.qualifies(forged))
        self.value.variant = program.DEFAULT_VARIANT
        with self.assertRaises(store.Refused):
            composite.bound_program(self.value)

    def test_task_input_variant_requires_its_own_complete_readbacks(self):
        original = self.qualified_fixture(variant=program.TASK_INPUT_DIAGNOSTIC)
        self.assertTrue(diagnostic.qualifies(original))
        for variant in (program.DEFAULT_VARIANT,program.SERIAL_COMPLETION,program.SERIAL_ACTIONS):
            changed = copy.deepcopy(original)
            changed['program_variant'] = variant
            self.assertFalse(diagnostic.qualifies(changed))

    def test_mailbox_variant_requires_distinct_complete_program_readbacks_without_relabeling(self):
        original = self.qualified_fixture(variant=program.MAILBOX_INPUT_DIAGNOSTIC)
        self.assertTrue(diagnostic.qualifies(original))
        for variant in (program.DEFAULT_VARIANT, program.SERIAL_COMPLETION,
                        program.SERIAL_ACTIONS, program.TASK_INPUT_DIAGNOSTIC):
            changed = copy.deepcopy(original)
            changed['program_variant'] = variant
            self.assertFalse(diagnostic.qualifies(changed))
        changed = copy.deepcopy(original)
        changed['encoding']['program']['program_variant'] = program.TASK_INPUT_DIAGNOSTIC
        self.assertFalse(diagnostic.qualifies(changed))
        self.value.variant = program.TASK_INPUT_DIAGNOSTIC
        with self.assertRaises(store.Refused):
            composite.bound_program(self.value)

    def test_diagnostic_requires_complete_private_readback_and_consumed_pins(self):
        original = self.qualified_fixture()
        mutations = [(('parent_outputs_reverified',), False), (('stderr_empty',), False),
                     (('provider_calls',), True), (('image_qualified',), True),
                     (('encoding', 'sources', 'codex', 'consumed_pin_verified'), False),
                     (('encoding', 'sources', 'kernel', 'consumed_bytes'), True),
                     (('encoding', 'program', 'required_bridge_file_bound'), False),
                     (('encoding', 'gzip', 'input_checkpoint_passed'), False),
                     (('encoding', 'gzip', 'expanded_bytes_received'), True),
                     (('encoding', 'gzip', 'maximum_returned_block_bytes'), 131073),
                     (('encoding', 'gzip', 'expanded_crc32_received'), True),
                     (('encoding', 'generated', 'generated-controls', 'complete'), False),
                     (('generated_readbacks', 'generated-controls', 'represented_dataset_sha256'), 'a'*64),
                     (('public_readback', 'decoded_sha256'), 'a'*64),
                     (('public_readback', 'decoded_crc32'), 123),
                     (('public_readback', 'members'), True),
                     (('public_readback', 'compressed_source', 'initial_pin_verified'), False),
                     (('copy_readbacks', 'drivers', 'source_sha256'), 'a'*64),
                     (('disk_readback', 'all_bytes_zero'), False),
                     (('disk_readback', 'allocated_file_blocks_bytes'), 4096),
                     (('encoding', 'storage', 'maximum_logical_bytes'), True),
                     (('encoding', 'storage', 'files', 5, 'known_written_bytes'), 1)]
        for path, bad in mutations:
            forged = copy.deepcopy(original); target = forged
            for key in path[:-1]: target = target[key]
            target[path[-1]] = bad
            with self.subTest(path=path): self.assertFalse(diagnostic.qualifies(forged))

    def test_diagnostic_refuses_hard_peak_tree_and_unconsumed_child_lifecycle(self):
        original = self.qualified_fixture()
        for key, bad in (('hard_caps', True), ('peak_memory_bytes', 20000), ('process_tree_cpu_seconds', 0.1),
                         ('direct_child_reaped', False), ('group_signals_confirmed', False), ('child_exit', True),
                         ('final_cpu_observed', False), ('footprint_guard_bytes', 256*1024*1024), ('sample_count', True)):
            forged = copy.deepcopy(original); forged['child'][key] = bad
            with self.subTest(key=key): self.assertFalse(diagnostic.qualifies(forged))

    def test_generated_geometry_and_snapshot_derive_literal_bodies_without_encoder(self):
        result = self.assemble()
        readbacks = diagnostic.reverify(self.work, result, 'target/private/key')['generated_readbacks']
        for label in composite.GENERATED_NAMES:
            snapshot = diagnostic.generated_snapshot(self.value, label)
            self.assertEqual(diagnostic.generated_extent(snapshot), self.plan.plans[label].encoded_bytes)
            measured = readbacks[label]
            self.assertEqual(measured['represented_dataset_sha256'], snapshot.dataset_digest)
