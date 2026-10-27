import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_guest_sources as probe


def source(expected):
    return {'scope':'held-private-prepared-input','source_bytes':expected[0],'source_sha256':expected[1],
            'initial_pin_verified':True,'consumed_bytes':expected[0],'consumed_sha256':expected[1],
            'consumed_pin_verified':True,'maximum_read_bytes':65536,'prepared_file_ceiling_bytes':probe.sources.MAX_FILE,
            'image_qualified':False,'launch_qualified':False}


def receipt():
    framing={'scope':'bounded-gzip-exact-extent','complete':True,'refused':False,
             'compressed_bytes':probe.sources.BASE_COMPRESSED[0],'compressed_read_bytes':probe.sources.BASE_COMPRESSED[0],
             'compressed_consumed_bytes':probe.sources.BASE_COMPRESSED[0],'expanded_bytes':probe.sources.BASE_RAW[0],
             'maximum_expanded_bytes':probe.sources.MAX_BASE_EXPANDED,'maximum_members':1,'launch_qualified':False,
             'members':[{'compressed_sha256':probe.sources.BASE_COMPRESSED[1],'expanded_sha256':probe.sources.BASE_RAW[1]}]}
    storage={'scope':'serial-trusted-prepared-file-output','maximum_files':1,'maximum_logical_bytes':probe.sources.BASE_RAW[0],
             'reserved_logical_bytes':probe.sources.BASE_RAW[0],'physical_volume_limit':None,'filesystem_metadata_bytes':None,
             'launch_qualified':False,'files':[{'name':'base.cpio','state':'complete','maximum_logical_bytes':probe.sources.BASE_RAW[0],
             'logical_bytes':probe.sources.BASE_RAW[0],'known_written_bytes':probe.sources.BASE_RAW[0]}]}
    preserved={'scope':'unchanged-fixed-base-private-output','decoded_bytes':probe.sources.BASE_RAW[0],
               'decoded_sha256':probe.sources.BASE_RAW[1],'source':source(probe.sources.BASE_COMPRESSED),
               'gzip':framing,'storage':storage,'base_reencoded':False,'artifact_qualified':False,
               'image_qualified':False,'launch_qualified':False}
    child={'outcome':'completed','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
           'output_complete':True,'strength':'monitored','accounting_scope':'trusted-direct-process','hard_caps':False,
           'launch_qualified':False,'cpu_observed_seconds':0.1,'final_cpu_observed':True,
           'footprint_max_observed_bytes':1000000,'sample_count':2,'cpu_guard_seconds':10,'footprint_guard_bytes':128*1024*1024,
           'peak_memory_bytes':None,'process_tree_cpu_seconds':None,'process_tree_memory_bytes':None}
    return {'scope':'native-private-prepared-composition-sources','host_profile':'darwin-27.0-arm64',
            'codex_producer_qualified':True,'parent_raw_reverified':True,'stderr_empty':True,'child':child,
            'vm_children':0,'provider_calls':0,'public_commands_consumed':0,'image_qualified':False,'launch_qualified':False,
            'sources':{'scope':'fixed-private-composition-inputs','codex':source(probe.CODEX_PREPARED),
                       'base':preserved,'raw_base_readback':source(probe.sources.BASE_RAW),'image_qualified':False,'launch_qualified':False},
            'parent_raw_source':source(probe.sources.BASE_RAW)}


class GuestSourceProbeControls(unittest.TestCase):
    def test_judge_requires_current_producer_full_pins_framing_and_complete_storage(self):
        original=receipt();self.assertTrue(probe.qualifies(original))
        for label in ('darwin-27.0-arm64', 'darwin-27.0.1-arm64'):
            changed=copy.deepcopy(original);changed['host_profile']=label
            self.assertTrue(probe.qualifies(changed))
        for label in ('darwin-27.0.2-arm64', 'darwin-27.0.1-x86_64', 'linux-27.0.1-arm64', None, True, [], {}):
            changed=copy.deepcopy(original);changed['host_profile']=label
            self.assertFalse(probe.qualifies(changed))
        for path,bad in (('codex_producer_qualified',False),('parent_raw_reverified',False),('stderr_empty',False),
                         ('sources.codex.source_bytes',True),('sources.codex.source_sha256','a'*64),
                         ('sources.codex.initial_pin_verified',False),('sources.codex.consumed_pin_verified',False),
                         ('sources.codex.consumed_sha256','b'*64),('sources.codex.maximum_read_bytes',65537),
                         ('sources.codex.prepared_file_ceiling_bytes',True),('sources.base.base_reencoded',True),
                         ('sources.base.decoded_bytes',True),('sources.base.artifact_qualified',True),
                         ('sources.base.source.consumed_bytes',1),('sources.base.gzip.complete',False),
                         ('sources.base.gzip.maximum_members',True),('sources.base.gzip.maximum_expanded_bytes',True),
                         ('sources.raw_base_readback.consumed_sha256','b'*64),('parent_raw_source.consumed_pin_verified',False),
                         ('sources.base.storage.reserved_logical_bytes',True),('sources.base.storage.physical_volume_limit',1),
                         ('image_qualified',True),('launch_qualified',True),('vm_children',True),('provider_calls',True),
                         ('public_commands_consumed',1)):
            forged=copy.deepcopy(original);target=forged;parts=path.split('.')
            for part in parts[:-1]:target=target[part]
            target[parts[-1]]=bad;forged['sources_qualified']=True
            with self.subTest(path=path):self.assertFalse(probe.qualifies(forged))
        self.assertFalse(probe.qualifies({'sources_qualified':True}))

    def test_judge_refuses_unconsumed_lifecycle_and_false_resource_scope(self):
        original=receipt()
        for key,bad in (('direct_child_reaped',False),('group_signals_confirmed',False),('output_complete',False),
                        ('final_cpu_observed',False),('child_exit',False),('sample_count',True),
                        ('footprint_max_observed_bytes',0),('cpu_observed_seconds',float('nan')),
                        ('hard_caps',True),('peak_memory_bytes',1),('process_tree_cpu_seconds',1)):
            forged=copy.deepcopy(original);forged['child'][key]=bad
            with self.subTest(key=key):self.assertFalse(probe.qualifies(forged))


if __name__=='__main__':unittest.main()
