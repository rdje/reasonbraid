import copy
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_codex_to_newc as probe
from harness_private_store import Refused
from harness_tar_stream import Entry
from harness_tar_to_newc import row_bytes
from test_probe_harness_guest_layers import row, dataset


def receipt():
    readback = {'scope':'independent-private-newc-field-readback','complete':True,'entries':54,
                'encoded_bytes':probe.EXTENT,'file_body_bytes':probe.BODIES,'fractional_timestamps_floored':51,
                'represented_dataset_sha256':probe.REPRESENTED,'sha256':'a'*64,'maximum_read_bytes':65536,
                'image_qualified':False,'launch_qualified':False}
    phase = {'tar':{'scope':'bounded-tar-measured-subset','complete':True,'refused':False,'entry_count':54,
                    'declared_body_bytes':probe.BODIES,'archive_bytes_read':probe.BODIES+1024},
             'gzip':{'scope':'bounded-gzip-exact-extent','complete':True,'refused':False,'launch_qualified':False,
                     'compressed_bytes':probe.ASSETS[probe.CODEX_PACKAGE][0],
                     'compressed_read_bytes':probe.ASSETS[probe.CODEX_PACKAGE][0],
                     'compressed_consumed_bytes':probe.ASSETS[probe.CODEX_PACKAGE][0],
                     'expanded_bytes':probe.BODIES+1024,'maximum_expanded_bytes':probe.codec.tar.MAX_ARCHIVE,
                     'maximum_members':64,'maximum_header_bytes':8192,'maximum_decoded_chunk_bytes':65536,
                     'maximum_source_request_bytes':65536,'members':[{'compressed_bytes':probe.ASSETS[probe.CODEX_PACKAGE][0],
                     'compressed_start':0,'compressed_end':probe.ASSETS[probe.CODEX_PACKAGE][0],
                     'compressed_sha256':probe.ASSETS[probe.CODEX_PACKAGE][1]}]}}
    encoding = {'complete':True,'refused':False,'source_identity_qualified':False,'timestamp_precision':'seconds-floor',
                'entries_planned':54,'entries_started':54,'fractional_timestamps_floored':51,
                'encoded_bytes_known_written':probe.EXTENT,'encoded_bytes_complete_chunks':probe.EXTENT,
                'encoded_bytes_planned':probe.EXTENT,'maximum_output_bytes':probe.codec.newc.MAX_OUTPUT,
                'maximum_body_chunk_bytes':65536,'image_qualified':False,'launch_qualified':False}
    storage = {'scope':'serial-trusted-prepared-file-output','reserved_logical_bytes':probe.EXTENT,
               'maximum_files':1,'maximum_logical_bytes':probe.codec.newc.MAX_OUTPUT,'physical_volume_limit':None,
               'filesystem_metadata_bytes':None,'launch_qualified':False,
               'files':[{'name':'converted.cpio','state':'complete','logical_bytes':probe.EXTENT,
                         'known_written_bytes':probe.EXTENT,'maximum_logical_bytes':probe.EXTENT}]}
    conversion = {'scope':'two-pass-pinned-tar-to-private-newc','name':probe.CODEX_PACKAGE,
                  'source_sha256':probe.ASSETS[probe.CODEX_PACKAGE][1],'source_bytes':probe.ASSETS[probe.CODEX_PACKAGE][0],
                  'entries':54,'file_body_bytes':probe.BODIES,'source_dataset_sha256':probe.SOURCE_DATASET,
                  'transformed_dataset_sha256':probe.TRANSFORMED,'entry_prefix':probe.PREFIX,
                  'source_names_preserved':False,'literal_symlinks_preserved':True,'complete':True,
                  'source_identity_qualified':True,'first_pass':copy.deepcopy(phase),'second_pass':copy.deepcopy(phase),
                  'representation':encoding,'readback':readback,'storage':storage,'image_qualified':False,'launch_qualified':False}
    child = {'outcome':'completed','child_exit':0,'cpu_guard_seconds':30,'footprint_guard_bytes':256*1024*1024,
             'direct_child_reaped':True,'group_signals_confirmed':True,'output_complete':True,'final_cpu_observed':True,
             'strength':'monitored','accounting_scope':'trusted-direct-process','hard_caps':False,'launch_qualified':False,
             'cpu_observed_seconds':0.1,'footprint_max_observed_bytes':1000000,'sample_count':2,
             'peak_memory_bytes':None,'process_tree_cpu_seconds':None,'process_tree_memory_bytes':None}
    return {'scope':'native-pinned-prefixed-codex-to-private-newc','host_profile':'darwin-27.0-arm64',
            'public_reader':probe.public.PUBLIC_VERSION,'reference_qualified':True,'private_output_reverified':True,
            'stderr_empty':True,'child':child,'vm_children':0,'provider_calls':0,'public_commands_consumed':4,
            'image_qualified':False,'launch_qualified':False,'conversion':conversion,'independent_readback':dict(readback),
            'public_metadata':{'scope':'fixed-public-newc-names-metadata','commands_consumed':2,'all_names_match':True,
                               'all_metadata_links_match':True,'host_extraction':False,'cpu_memory_accounting':None},
            'public_body_matches':True}


class CodexPrefixProbeControls(unittest.TestCase):
    def test_reference_derives_geometry_from_pinned_rows_not_plan_extent(self):
        rows = [row('d', uid=1001)] + [row('d/f'+str(i), 'file', uid=1001, stamp=1000000001) for i in range(53)]
        data, digest = dataset(rows)
        entries = [Entry(**{k:r[k] for k in probe.placement.ENTRY_FIELDS}) for r in rows]
        moved = [replace(e, name='opt/codex/'+e.name) for e in entries]
        transformed = hashlib.sha256(b''.join(row_bytes(e,r['body_sha256']) for e,r in zip(moved,rows))).hexdigest()
        represented = hashlib.sha256(b''.join(row_bytes(replace(e,mtime_ns=e.mtime_ns//10**9*10**9),r['body_sha256'])
                                              for e,r in zip(moved,rows))).hexdigest()
        extent = 124
        for e in moved:
            n=110+len(e.name)+1;extent+=n+(-n%4)+e.size+(-e.size%4)
        directory = Mock();directory.read_file.return_value=data
        with patch.object(probe,'SOURCE_DATASET',digest), patch.object(probe,'TRANSFORMED',transformed), \
             patch.object(probe,'REPRESENTED',represented), patch.object(probe,'EXTENT',extent), \
             patch.object(probe,'BODIES',159), patch.object(probe.placement.newc,'Plan',return_value=object()):
            snapshot=probe.reference(directory)
            self.assertEqual(snapshot.entries,tuple(moved))
            self.assertEqual(snapshot.dataset_digest,transformed)
            directory.read_file.return_value=data[:-1]
            with self.assertRaises(Refused):probe.reference(directory)
        with self.assertRaises(Refused):probe.reference(directory)

    def test_judge_requires_source_representation_readback_storage_and_public_proofs(self):
        original=receipt();self.assertTrue(probe.qualifies(original))
        for path,bad in (('conversion.source_dataset_sha256','a'*64),('conversion.transformed_dataset_sha256','b'*64),
                         ('conversion.entry_prefix','elsewhere'),('conversion.entries',True),('conversion.complete',False),
                         ('conversion.source_identity_qualified',False),('conversion.source_names_preserved',True),
                         ('conversion.first_pass.tar.complete',False),('conversion.second_pass.gzip.compressed_read_bytes',True),
                         ('conversion.second_pass.gzip.maximum_decoded_chunk_bytes',65537),
                         ('conversion.second_pass.gzip.maximum_members',True),
                         ('conversion.representation.encoded_bytes_planned',True),
                         ('conversion.representation.fractional_timestamps_floored',0),
                         ('conversion.readback.represented_dataset_sha256','a'*64),('conversion.readback.sha256','bad'),
                         ('conversion.storage.reserved_logical_bytes',True),('conversion.storage.physical_volume_limit',1),
                         ('private_output_reverified',False),('reference_qualified',False),('stderr_empty',False),
                         ('public_metadata.all_names_match',False),('public_metadata.all_metadata_links_match',False),
                         ('public_metadata.host_extraction',True),('public_metadata.commands_consumed',True),
                         ('public_body_matches',False),('public_commands_consumed',True),('image_qualified',True),
                         ('launch_qualified',True),('vm_children',True),('provider_calls',1),
                         ('independent_readback.complete',False)):
            forged=copy.deepcopy(original);target=forged
            parts=path.split('.')
            for part in parts[:-1]:target=target[part]
            target[parts[-1]]=bad;forged['conversion_qualified']=True
            with self.subTest(path=path):self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({'conversion_qualified':True}))

    def test_judge_refuses_unreaped_unsampled_hard_or_forged_resource_receipts(self):
        original=receipt()
        for key,bad in (('direct_child_reaped',False),('group_signals_confirmed',False),('output_complete',False),
                        ('final_cpu_observed',False),('cpu_guard_seconds',30.0),('child_exit',False),
                        ('hard_caps',True),('cpu_observed_seconds',float('nan')),
                        ('footprint_max_observed_bytes',True),('sample_count',1),('process_tree_memory_bytes',1)):
            forged=copy.deepcopy(original);forged['child'][key]=bad
            with self.subTest(key=key):self.assertFalse(probe.qualifies(forged))


if __name__=='__main__':unittest.main()
