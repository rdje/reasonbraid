import copy
import hashlib
import io
from pathlib import Path
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_gzip_encoder as probe
import test_harness_gzip_encoder as fixtures


class GzipEncoderProbeControls(unittest.TestCase):
    def test_current_qualification_needs_complete_private_source_readback_and_cleanup(self):
        fixture = fixtures.GzipEncoderControls(); fixture.setUp()
        try:
            data = b'bounded private gzip control\n' * 10
            encoded, storage, output = fixture.run_encoding(data)
            expanded, digest = len(data), hashlib.sha256(data).hexdigest()
            framing = probe.gzip.Reader(io.BytesIO(output), compressed_bytes=len(output), maximum_expanded_bytes=probe.base.MAX_EXPANDED,
                                        maximum_members=1, deadline=time.monotonic()+2, cancel=lambda:False)
            while framing.read(probe.gzip.CHUNK): pass
            source = copy.deepcopy(framing.receipt())
            for field in ('compressed_bytes', 'compressed_read_bytes', 'compressed_consumed_bytes'): source[field] = probe.base.PIN[0]
            encoded['maximum_compressed_bytes'] = probe.MAX_OUTPUT
            storage['reserved_logical_bytes'] = probe.MAX_OUTPUT
            child = {'outcome':'completed', 'child_exit':0, 'direct_child_reaped':True, 'group_signals_confirmed':True,
                     'output_complete':True, 'strength':'monitored', 'accounting_scope':'trusted-direct-process', 'hard_caps':False,
                     'launch_qualified':False, 'cpu_observed_seconds':.1, 'final_cpu_observed':True,
                     'footprint_max_observed_bytes':100000, 'sample_count':3, 'cpu_guard_seconds':10,
                     'footprint_guard_bytes':128 * 1024 * 1024, 'peak_memory_bytes':None,
                     'process_tree_cpu_seconds':None, 'process_tree_memory_bytes':None}
            value = {'encoding':encoded, 'storage':storage, 'source_gzip':source, 'readback_gzip':framing.receipt(),
                     'public_decoded':probe.base.public_digest(io.BytesIO(output),len(output),time.monotonic()+2),
                     'decoded_bytes':expanded, 'decoded_sha256':digest, 'source_bytes':probe.base.PIN[0],
                     'source_sha256':probe.base.PIN[1], 'source_identity_qualified':True, 'image_qualified':False, 'launch_qualified':False}
            result = {'scope':'native-pinned-base-private-gzip-encoding', 'host_profile':'darwin-27.0-arm64',
                      'stderr_empty':True, 'private_output_reverified':True, 'child':child, 'image_qualified':False,
                      'launch_qualified':False, 'vm_children':0, 'provider_calls':0, 'conversion':value}
            with mock.patch.object(probe,'EXPANDED',expanded),mock.patch.object(probe,'DIGEST',digest):
                self.assertTrue(probe.qualifies(result))
                for path,bad in (('private_output_reverified',False),('vm_children',False),('child.direct_child_reaped',False),
                                 ('conversion.encoding.input_checkpoint_passed',False),('conversion.encoding.complete',False),
                                 ('conversion.encoding.encoded_bytes_known_written',True),('conversion.encoding.expanded_bytes_received',True),
                                 ('conversion.encoding.maximum_returned_block_bytes',True),('conversion.source_gzip.complete',False),
                                 ('conversion.encoding.expanded_crc32_received',True),('conversion.readback_gzip.maximum_members',True),
                                 ('conversion.public_decoded.decoded_sha256','a'*64),('conversion.storage.reserved_logical_bytes',True)):
                    forged = copy.deepcopy(result); forged['gzip_encoding_qualified'] = True
                    current = forged; parts = path.split('.')
                    for part in parts[:-1]: current = current[part]
                    current[parts[-1]] = bad
                    self.assertFalse(probe.qualifies(forged),path)
        finally: fixture.tearDown()


if __name__ == '__main__': unittest.main()
