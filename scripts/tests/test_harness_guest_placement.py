import copy
from dataclasses import replace
import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_placement as placement
from harness_private_store import Refused
from harness_tar_stream import Entry
from harness_tar_to_newc import row_bytes
import probe_harness_guest_layers as probe
import probe_harness_guest_placement as native
from test_probe_harness_guest_layers import row


def fixture():
    layers = [(label, [row('layer-' + str(i))]) for i, label in enumerate(placement.LAYERS)]
    layers[0] = ('base', [row('usr'), row('usr/bin'), row('usr/sbin'), row('usr/lib'),
                         row('bin', 'symlink', 'usr/bin'), row('sbin', 'symlink', 'usr/sbin'),
                         row('lib', 'symlink', 'usr/lib'), row('etc'), row('proc'),
                         row('etc/mtab', 'symlink', '../proc/mounts')])
    layers[1] = ('root', [row('bin'), row('sbin'), row('lib'), dict(placement.ROOT_OPT)])
    layers[-1] = ('codex', [row('bin', uid=1001), row('bin/tool', 'file', uid=1001, stamp=1000000001)])
    return layers


def generated():
    return tuple(Entry(name=name, kind=kind, mode=mode, uid=0, gid=0, mtime_ns=0,
                       size=0 if kind == 'directory' else 1, target='')
                 for name, (kind, mode, _) in placement.GENERATED_RULES.items())


def pins(layers):
    return {label: (len(rows), hashlib.sha256(b''.join(
        row_bytes(Entry(**{key: r[key] for key in placement.ENTRY_FIELDS}), r['body_sha256'])
        for r in rows)).hexdigest()) for label, rows in layers}


def overlays(layers):
    transformed = layers[:-1] + [('codex', placement.prefixed_codex(layers[-1][1]))]
    return frozenset((r['name'], r['from'], r['to'], r['old_kind'], r['new_kind'])
                     for r in placement.inventory(transformed)['overlaps'])


class GuestPlacementControls(unittest.TestCase):
    def setUp(self):
        self.layers = fixture()
        self.pin_patch = patch.object(placement, 'METADATA_PINS', pins(self.layers))
        self.overlay_patch = patch.object(placement, 'KNOWN_OVERLAYS', overlays(self.layers))
        self.pin_patch.start(); self.addCleanup(self.pin_patch.stop)
        self.overlay_patch.start(); self.addCleanup(self.overlay_patch.stop)

    def build(self, layers=None, controls=None, profile=placement.PROFILE_ID):
        return placement.Placement(self.layers if layers is None else layers,
                                   generated() if controls is None else controls, profile=profile)

    def test_plan_preserves_metadata_orders_parents_and_grants_no_output_authority(self):
        plan = self.build()
        self.assertNotIn('base', plan.plans)
        self.assertLess(list(plan.entries).index('generated-parents'), list(plan.entries).index('codex'))
        binary = plan.entries['codex'][1]
        self.assertEqual((binary.name, binary.uid, binary.gid, binary.mtime_ns),
                         ('opt/codex/bin/tool', 1001, 1001, 1000000001))
        self.assertEqual(plan.plans['codex'].rounded_timestamps, 1)
        receipt = plan.receipt()
        for key in ('directory_transitions_qualified', 'virtual_link_runtime_verified',
                    'source_identity_qualified', 'generated_contents_qualified',
                    'artifact_qualified', 'image_qualified', 'launch_qualified'):
            self.assertIs(receipt[key], False)
        self.assertEqual(receipt['output_files_created'], 0)
        self.assertEqual(receipt['generated_entries'], 8)
        self.assertEqual(self.layers[-1][1][1]['name'], 'bin/tool')

    def test_mutated_metadata_or_body_digest_cannot_reuse_profile_pin(self):
        for key, value in (('mode', 0o700), ('uid', 999), ('gid', 999), ('mtime_ns', 2),
                           ('size', 4), ('body_sha256', 'a' * 64), ('name', 'bin/other')):
            values = copy.deepcopy(self.layers); values[-1][1][1][key] = value
            with self.subTest(key=key), self.assertRaises(Refused): self.build(values)
        values = copy.deepcopy(self.layers); values[0][1][4]['target'] = 'usr/sbin'
        with self.assertRaises(Refused): self.build(values)
        values = copy.deepcopy(self.layers); values[-1][1].append(row('extra'))
        with self.assertRaises(Refused): self.build(values)

    def test_profile_order_and_malformed_layer_shapes_refuse(self):
        for values in ([], list(reversed(self.layers)), self.layers[:-1],
                       [None] + self.layers[1:], [('base',)] + self.layers[1:],
                       [['base', self.layers[0][1]]] + self.layers[1:]):
            with self.subTest(values=values), self.assertRaises(Refused): self.build(values)
        for value in ('other-profile', True, None):
            with self.assertRaises(Refused): self.build(profile=value)

    def test_unmeasured_overlap_refuses_even_with_synthetic_metadata_repin(self):
        values = copy.deepcopy(self.layers); values[2][1].append(row('bin'))
        with patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused):
            self.build(values)

    def test_unreplaced_non_directory_ancestor_refuses(self):
        values = copy.deepcopy(self.layers); values[0][1].append(row('alias', 'symlink', 'usr/bin'))
        values[1][1].append(row('alias/tool', 'file'))
        with patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused):
            self.build(values)

    def test_generated_namespace_and_parent_collisions_refuse(self):
        for name in ('probe', 'probe/occupied', 'opt/codex'):
            values = copy.deepcopy(self.layers); values[1][1].append(row(name))
            with self.subTest(name=name), patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused):
                self.build(values)

    def test_existing_opt_requires_exact_measured_root_directory_metadata(self):
        for key, value in (('mode', 0o700), ('uid', 1001), ('mtime_ns', 0), ('kind', 'file')):
            values = copy.deepcopy(self.layers); values[1][1][-1][key] = value
            with self.subTest(key=key), patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused):
                self.build(values)
        values = copy.deepcopy(self.layers); values[1][1].pop()
        with patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused): self.build(values)

    def test_only_exact_virtual_mount_link_exception_is_accepted(self):
        for target in ('../proc/other', '../usr/bin'):
            values = copy.deepcopy(self.layers); values[0][1][-1]['target'] = target
            with patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused): self.build(values)
        values = copy.deepcopy(self.layers); values[0][1].append(row('etc/extra', 'symlink', '../proc/extra'))
        with patch.object(placement, 'METADATA_PINS', pins(values)), self.assertRaises(Refused): self.build(values)

    def test_generated_order_missing_duplicate_and_unexpected_entries_refuse(self):
        entries = generated()
        for values in (list(entries), entries[:-1], entries + (entries[0],), tuple(reversed(entries)),
                       entries[:-1] + (replace(entries[-1], name='untrusted'),)):
            with self.assertRaises(Refused): self.build(controls=values)

    def test_generated_metadata_rules_refuse_wrong_scalar_bounds_and_authority(self):
        entries = generated()
        for key, value in (('uid', True), ('gid', 1001), ('mtime_ns', True), ('mode', 0o777),
                           ('size', 0), ('size', 65537), ('size', True), ('target', 'elsewhere'),
                           ('kind', 'symlink')):
            values = entries[:-1] + (replace(entries[-1], **{key: value}),)
            with self.subTest(key=key, value=value), self.assertRaises(Refused): self.build(controls=values)
        with self.assertRaises(Refused): self.build(controls=(replace(entries[0], size=1),) + entries[1:])

    def test_metadata_boundaries_refuse_before_serializing_invalid_values(self):
        for key, value in (('name', 'x' * 1025), ('target', ['nested']), ('uid', [0]),
                           ('mtime_ns', False), ('body_sha256', {})):
            values = [dict(row('bin'), **{key: value})]
            with patch.object(placement, 'row_bytes', side_effect=AssertionError('unexpected serialization')):
                with self.subTest(key=key), self.assertRaises(Refused): placement.checked_rows(values)
        with patch.object(placement.store, 'MAX_BYTES', 1), self.assertRaises(Refused):
            placement.checked_rows([row('bin')])
        with patch.object(placement, 'ROW_MAX', 1), self.assertRaises(Refused):
            placement.checked_rows([row('bin')])

    def test_deep_json_refuses_as_contract_error(self):
        data = b'[' * 1500 + b'0' + b']' * 1500 + b'\n'
        with self.assertRaises(Refused): placement.tar_rows(data, hashlib.sha256(data).hexdigest())

    def test_diagnostic_reports_generated_size_fixtures_without_content_authority(self):
        with patch.object(native, 'load_layers', return_value=(self.layers, [])):
            receipt = native.probe('base', 'tar', 'apk')
        self.assertEqual(receipt['generated_size_fixture'], 'one-byte-regular-files-no-content')
        self.assertIs(receipt['generated_contents_qualified'], False)
        self.assertEqual((receipt['vm_children'], receipt['provider_calls'], receipt['output_files_created']), (0, 0, 0))

    def test_frozen_plans_do_not_follow_caller_metadata_mutation(self):
        plan = self.build(); expected = plan.plans['codex'].encoded_bytes
        self.layers[-1][1][1]['size'] = 999
        self.assertEqual(plan.entries['codex'][1].size, 3)
        self.assertEqual(plan.plans['codex'].encoded_bytes, expected)
        with self.assertRaises(TypeError): plan.entries['untrusted'] = ()
        self.assertIs(probe.tar_rows, placement.tar_rows)


if __name__ == '__main__': unittest.main()
