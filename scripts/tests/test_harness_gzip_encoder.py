import gzip
import hashlib
import os
from pathlib import Path
import random
import struct
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_gzip_encoder as encoder
from harness_prepared_storage import PreparedFiles
from harness_private_store import Refused
import test_harness_newc_stream as fixtures


class GzipEncoderControls(unittest.TestCase):
    def setUp(self):
        self.fixture = fixtures.NewcStreamControls(); self.fixture.setUp()
        self.work, self.path = self.fixture.work, self.fixture.path

    def tearDown(self): self.fixture.tearDown()

    def run_encoding(self, data, *, maximum=1024 * 1024, verify=lambda: None, cancel=lambda: False, chunk=65536):
        files = PreparedFiles(self.work, maximum_logical_bytes=maximum, maximum_files=1)
        with files.file("encoded.gz", maximum=maximum) as output:
            stream = encoder.Encoder(output, expanded_bytes=len(data), maximum_compressed_bytes=maximum,
                                     verify_input=verify, deadline=time.monotonic() + 2, cancel=cancel)
            for offset in range(0, len(data), chunk): stream.write(data[offset:offset + chunk])
            stream.finish()
        return stream.receipt(), files.receipt(), (self.path/'work/encoded.gz').read_bytes()

    def test_fixed_wrapper_hash_count_crc_and_public_roundtrip(self):
        data = b"hello reasonbraid\n" * 8192
        receipt, storage, encoded = self.run_encoding(data)
        self.assertEqual(encoded[:10], encoder.HEADER)
        self.assertEqual(struct.unpack('<II', encoded[-8:]), (encoder.zlib.crc32(data), len(data)))
        self.assertEqual(gzip.decompress(encoded), data)
        self.assertEqual(receipt['expanded_sha256_received'], hashlib.sha256(data).hexdigest())
        self.assertEqual(receipt['encoded_sha256_complete_chunks'], hashlib.sha256(encoded).hexdigest())
        self.assertEqual(receipt['encoded_bytes_known_written'], len(encoded))
        self.assertEqual(storage['files'][0]['state'], 'complete')
        self.assertTrue(receipt['complete']); self.assertTrue(receipt['input_checkpoint_passed'])
        self.assertFalse(receipt['source_identity_qualified']); self.assertFalse(receipt['image_qualified'])

    def test_empty_source_is_one_valid_twenty_byte_member(self):
        receipt, _, encoded = self.run_encoding(b'', maximum=20)
        self.assertEqual(len(encoded), 20); self.assertEqual(gzip.decompress(encoded), b'')
        self.assertEqual(receipt['maximum_input_chunk_bytes'], 0)

    def test_incompressible_chunks_use_bounded_private_writes(self):
        data = random.Random(7).randbytes(192 * 1024)
        receipt, _, encoded = self.run_encoding(data)
        self.assertEqual(gzip.decompress(encoded), data)
        self.assertLessEqual(receipt['maximum_returned_block_bytes'], encoder.MAX_RETURNED)
        self.assertEqual(receipt['maximum_input_chunk_bytes'], encoder.CHUNK)

    def test_final_checkpoint_runs_after_all_input_and_before_finish_footer(self):
        data = b'abc'
        observed = []
        def verify():
            prefix = (self.path/'work/encoded.gz').read_bytes()
            self.assertEqual(prefix[:10], encoder.HEADER)
            with self.assertRaises(EOFError): gzip.decompress(prefix)
            observed.append(True)
        self.run_encoding(data, verify=verify)
        self.assertEqual(observed, [True])

    def test_checkpoint_failure_retains_prefix_and_no_complete_trailer(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        def refuse(): raise Refused('final source pin changed')
        with self.assertRaises(Refused):
            with files.file('encoded.gz', maximum=4096) as output:
                stream = encoder.Encoder(output, expanded_bytes=3, maximum_compressed_bytes=4096,
                                         verify_input=refuse, deadline=time.monotonic()+2, cancel=lambda:False)
                stream.write(b'abc'); stream.finish()
        self.assertFalse(stream.receipt()['complete']); self.assertFalse(stream.receipt()['input_checkpoint_passed'])
        self.assertTrue(stream.receipt()['refused']); self.assertEqual(files.receipt()['files'][0]['state'], 'retained-incomplete')
        with self.assertRaises(EOFError): gzip.decompress((self.path/'work/encoded.gz').read_bytes())

    def test_partial_input_cannot_run_checkpoint_or_finish(self):
        calls = []
        with self.assertRaises(Refused):
            files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
            with files.file('encoded.gz', maximum=4096) as output:
                stream = encoder.Encoder(output, expanded_bytes=4, maximum_compressed_bytes=4096,
                                         verify_input=lambda:calls.append(True), deadline=time.monotonic()+2, cancel=lambda:False)
                stream.write(b'abc'); stream.finish()
        self.assertEqual(calls, []); self.assertTrue(stream.receipt()['refused'])

    def test_cancel_after_valid_prefix_retains_known_bytes(self):
        cancelled = [False]
        with self.assertRaises(Refused):
            files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
            with files.file('encoded.gz', maximum=4096) as output:
                stream = encoder.Encoder(output, expanded_bytes=3, maximum_compressed_bytes=4096,
                                         verify_input=lambda:None, deadline=time.monotonic()+2, cancel=lambda:cancelled[0])
                stream.write(b'abc'); cancelled[0] = True; stream.finish()
        self.assertEqual(stream.receipt()['encoded_bytes_known_written'], 10)
        self.assertFalse(stream.receipt()['complete'])

    def test_output_ceiling_refuses_and_retains_original_reservation(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=20, maximum_files=1)
        with self.assertRaises(Refused):
            with files.file('encoded.gz', maximum=20) as output:
                stream = encoder.Encoder(output, expanded_bytes=1024, maximum_compressed_bytes=20,
                                         verify_input=lambda:None, deadline=time.monotonic()+2, cancel=lambda:False)
                stream.write(random.Random(1).randbytes(1024)); stream.finish()
        self.assertEqual(files.receipt()['reserved_logical_bytes'], 20)
        self.assertLessEqual(stream.receipt()['encoded_bytes_known_written'], 20)
        self.assertFalse(stream.receipt()['complete'])

    def test_invalid_admission_and_chunks_refuse_before_effect(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        with files.file('encoded.gz', maximum=4096) as output:
            options = dict(expanded_bytes=3, maximum_compressed_bytes=4096, verify_input=lambda:None,
                           deadline=time.monotonic()+2, cancel=lambda:False)
            for key, bad in (('expanded_bytes', True), ('maximum_compressed_bytes', 20), ('verify_input', None),
                             ('deadline', float('nan')), ('cancel', False)):
                altered = dict(options); altered[key] = bad
                with self.assertRaises(Refused): encoder.Encoder(output, **altered)
            self.assertEqual(output.count, 0)
            stream = encoder.Encoder(output, **options)
            with self.assertRaises(Refused): stream.write(b'abcd')
            self.assertEqual(stream.receipt()['expanded_bytes_received'], 0)
            with self.assertRaises(Refused): stream.write(b'a')

    def test_unexpected_verifier_return_refuses_before_footer(self):
        with self.assertRaises(Refused): self.run_encoding(b'abc', verify=lambda:False)
        with self.assertRaises(EOFError): gzip.decompress((self.path/'work/encoded.gz').read_bytes())

    def test_oversized_compressor_result_refuses_before_private_write(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=1024 * 1024, maximum_files=1)
        compressor = mock.Mock()
        compressor.compress.return_value = bytes(encoder.MAX_RETURNED + 1)
        with self.assertRaises(Refused):
            with files.file('encoded.gz', maximum=1024 * 1024) as output:
                with mock.patch.object(encoder.zlib, 'compressobj', return_value=compressor):
                    stream = encoder.Encoder(output, expanded_bytes=3, maximum_compressed_bytes=1024 * 1024,
                                             verify_input=lambda:None, deadline=time.monotonic()+2, cancel=lambda:False)
                    stream.write(b'abc')
        self.assertEqual(stream.receipt()['encoded_bytes_known_written'], 10)
        self.assertTrue(stream.receipt()['refused'])

    def test_cancellation_during_final_checkpoint_withholds_finish_and_footer(self):
        cancelled = [False]
        def verify(): cancelled[0] = True
        with self.assertRaises(Refused): self.run_encoding(b'abc', verify=verify, cancel=lambda:cancelled[0])
        with self.assertRaises(EOFError): gzip.decompress((self.path/'work/encoded.gz').read_bytes())
        self.assertEqual((self.path/'work/encoded.gz').stat().st_size, 10)

    def test_partial_os_write_counter_survives_failure(self):
        files = PreparedFiles(self.work, maximum_logical_bytes=4096, maximum_files=1)
        actual = os.write
        with self.assertRaises(Refused):
            with files.file('encoded.gz', maximum=4096) as output:
                stream = encoder.Encoder(output, expanded_bytes=3, maximum_compressed_bytes=4096,
                                         verify_input=lambda:None, deadline=time.monotonic()+2, cancel=lambda:False)
                stream.write(b'abc')
                calls = []
                def write(fd, data):
                    if not calls: calls.append(True); return actual(fd, data[:1])
                    raise OSError('fixture IO failure')
                with mock.patch('harness_prepared_storage.os.write', side_effect=write): stream.finish()
        receipt = stream.receipt()
        self.assertEqual(receipt['encoded_bytes_known_written'], 11)
        self.assertEqual(receipt['encoded_bytes_complete_chunks'], 10)
        self.assertFalse(receipt['complete'])


if __name__ == '__main__': unittest.main()
