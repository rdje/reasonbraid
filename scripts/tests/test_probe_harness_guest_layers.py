import copy
import hashlib
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_guest_layers as probe
from harness_private_store import Refused


def row(name,kind='directory',target='',uid=0,stamp=0):
    return {'name':name,'kind':kind,'mode':0o755,'uid':uid,'gid':uid,'mtime_ns':stamp,
            'size':3 if kind=='file' else 0,'target':target,
            'body_sha256':hashlib.sha256(b'abc' if kind=='file' else b'').hexdigest()}


def dataset(rows):
    data=b''.join((json.dumps(r,sort_keys=True,separators=(',',':'))+'\n').encode() for r in rows)
    return data,hashlib.sha256(data).hexdigest()


def layers():
    return [(label,[row('layer-'+str(i))]) for i,label in enumerate(probe.LAYERS)]


class GuestLayerControls(unittest.TestCase):
    def test_qualified_rows_require_digest_exact_types_and_topology(self):
        original=[row('bin'),row('bin/tool','file'),row('bin/alias','hardlink','bin/tool')]
        data,digest=dataset(original)
        self.assertEqual(probe.tar_rows(data,digest),original)
        for key,bad in (('uid',True),('size',False),('mtime_ns',True),('name','../escape'),('target','unexpected'),
                        ('body_sha256','not-a-digest')):
            forged=copy.deepcopy(original);forged[0][key]=bad;data,digest=dataset(forged)
            with self.assertRaises(Refused):probe.tar_rows(data,digest)
        data,digest=dataset(original)
        with self.assertRaises(Refused):probe.tar_rows(data,'a'*64)
        for values in ([row('bin'),row('bin')],[row('bin','symlink','/elsewhere'),row('bin/tool','file')],
                       [dict(row('directory'),body_sha256='a'*64)]):
            data,digest=dataset(values)
            with self.assertRaises(Refused):probe.tar_rows(data,digest)

    def test_codex_prefix_rebases_hardlinks_preserves_literal_symlinks_and_ownership(self):
        original=[row('bin',uid=1001),row('bin/tool','file',uid=1001,stamp=1000000001),
                  row('bin/hard','hardlink','bin/tool',uid=1001,stamp=1000000001),
                  row('bin/absolute','symlink','/lib/tool',uid=1001)]
        moved=probe.prefixed_codex(original)
        self.assertEqual(moved[2]['target'],'opt/codex/bin/tool')
        self.assertEqual(moved[3]['target'],'/lib/tool')
        self.assertEqual(moved[1]['mtime_ns'],1000000001)
        self.assertEqual((moved[1]['uid'],moved[1]['gid']),(1001,1001))
        self.assertEqual(original[1]['name'],'bin/tool')
        self.assertTrue(all(r['name'].startswith('opt/codex/') for r in moved))
        measured = probe.prefix_metrics(original, moved)
        self.assertEqual(measured['hardlink_targets_rebased'], 1)
        self.assertEqual(measured['literal_symlinks_preserved'], 1)
        self.assertEqual(measured['fractional_timestamps_requiring_floor'], 2)
        self.assertGreater(measured['encoded_delta_bytes'], 0)
        self.assertFalse(measured['output_created'])

    def test_root_prefix_is_directory_not_a_dot_component(self):
        moved=probe.prefixed_codex([row('.'),row('tool','file')])
        self.assertEqual([r['name'] for r in moved],['opt/codex','opt/codex/tool'])

    def test_ordered_inventory_distinguishes_type_transition_and_file_bytes(self):
        values=layers()
        values[0]=('base',[row('bin','symlink','usr/bin'),row('usr'),row('usr/bin'),row('etc'),row('etc/file','file')])
        values[1]=('root',[row('bin'),row('bin/tool','file'),row('etc'),row('etc/file','file')])
        measured=probe.inventory(values)
        self.assertEqual(measured['transition_counts'],{'symlink->directory':1,'directory->directory':1,'file->file':1})
        change=next(r for r in measured['overlaps'] if r['name']=='bin')
        self.assertIsNone(change['file_body_same'])
        same=next(r for r in measured['overlaps'] if r['name']=='etc/file')
        self.assertTrue(same['file_body_same']);self.assertEqual(measured['non_directory_ancestors'],[])
        self.assertFalse(measured['image_qualified']);self.assertFalse(measured['generated_files_built'])

    def test_unreplaced_symlink_ancestor_is_measured_not_silently_followed(self):
        values=layers();values[0]=('base',[row('bin','symlink','usr/bin')]);values[1]=('root',[row('bin/tool','file')])
        measured=probe.inventory(values)
        self.assertEqual(measured['non_directory_ancestors'],[{'layer':'root','name':'bin/tool','ancestor':'bin','prior_layer':'base','kind':'symlink'}])
        self.assertFalse(measured['final_literal_links'][0]['lexical_target_present'])

    def test_inventory_requires_fixed_order_and_does_not_manufacture_generated_namespace(self):
        values=layers();values[0]=('base',[row('init','file'),row('probe'),row('probe/occupied','file')])
        measured=probe.inventory(values)
        self.assertEqual(measured['generated_init_prior']['layer'],'base')
        self.assertEqual(measured['generated_probe_namespace'],['probe','probe/occupied'])
        self.assertEqual(measured['vm_children'],0);self.assertEqual(measured['provider_calls'],0)
        with self.assertRaises(Refused):probe.inventory(list(reversed(values)))
        with self.assertRaises(Refused):probe.inventory(values[:-1])


if __name__=='__main__':unittest.main()
