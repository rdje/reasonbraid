import gzip
import hashlib
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_guest_sources as sources
import harness_private_store as store
from harness_prepared_storage import PreparedFiles
from project_env import local_directory


def pin(data):return len(data),hashlib.sha256(data).hexdigest()


class GuestSourceControls(unittest.TestCase):
    def setUp(self):
        parent=local_directory(store.ROOT,'target/harness-gateway-probes/test-tmp')
        self.temp=tempfile.TemporaryDirectory(dir=parent)
        self.path=Path(self.temp.name)
        self.root=store.Directory.root(self.path)
        self.work=self.root.walk('work',create=True,private=True)

    def tearDown(self):
        self.work.close();self.root.close();self.temp.cleanup()

    def source(self,data=b'private source',**options):
        self.work.create_file('source',data,maximum=max(len(data),1))
        arguments={'deadline':time.monotonic()+5,'cancel':lambda:False}
        arguments.update(options)
        return sources.PreparedSource(self.work,'source',pin(data),**arguments)

    def consume(self,source):
        result=bytearray()
        while True:
            data=source.read(sources.CHUNK)
            if not data:break
            result.extend(data)
        source.verify()
        return bytes(result)

    def test_initial_then_consumed_pin_bounded_io_and_context_closes(self):
        data=b'x'*150000
        with self.source(data) as source:
            self.assertEqual(source.count,0);self.assertFalse(source.verified)
            self.assertTrue(source.initial_pin_verified)
            self.assertEqual(source.read(0),b'')
            self.assertEqual(self.consume(source),data)
            receipt=source.receipt();fd=source.fd
            self.assertEqual((receipt['consumed_bytes'],receipt['consumed_sha256']),pin(data))
            self.assertTrue(receipt['consumed_pin_verified']);self.assertEqual(receipt['maximum_read_bytes'],65536)
            self.assertFalse(receipt['image_qualified']);self.assertFalse(receipt['launch_qualified'])
            with self.assertRaises(store.Refused):source.read(1)
        with self.assertRaises(OSError):os.fstat(fd)

    def test_invalid_contracts_refuse_before_open(self):
        for expected in ((True,'a'*64),(0,'a'*64),(sources.MAX_FILE+1,'a'*64),(1,True),(1,'A'*64),[1,'a'*64]):
            with patch.object(sources.os,'open',side_effect=AssertionError('opened')):
                with self.assertRaises(store.Refused):
                    sources.PreparedSource(self.work,'source',expected,deadline=time.monotonic()+5,cancel=lambda:False)
        for deadline,cancel in ((float('nan'),lambda:False),(float('inf'),lambda:False),
                                (time.monotonic()-1,lambda:False),(True,lambda:False),(time.monotonic()+5,None),
                                (time.monotonic()+5,lambda:True)):
            with patch.object(sources.os,'open',side_effect=AssertionError('opened')):
                with self.assertRaises(store.Refused):
                    sources.PreparedSource(self.work,'source',(1,'a'*64),deadline=deadline,cancel=cancel)

    def test_wrong_initial_size_digest_and_read_failure_close_descriptor(self):
        self.work.create_file('source',b'abc')
        original=sources.os.close;closed=[]
        def closing(fd):closed.append(fd);return original(fd)
        with patch.object(sources.os,'close',closing):
            for expected in ((4,hashlib.sha256(b'abc').hexdigest()),(3,'a'*64)):
                with self.assertRaises(store.Refused):
                    sources.PreparedSource(self.work,'source',expected,deadline=time.monotonic()+5,cancel=lambda:False)
        self.assertEqual(len(closed),2)
        for fd in closed:
            with self.assertRaises(OSError):os.fstat(fd)
        with patch.object(sources.os,'read',return_value=b''):
            with self.assertRaises(store.Refused):
                sources.PreparedSource(self.work,'source',pin(b'abc'),deadline=time.monotonic()+5,cancel=lambda:False)

    def test_private_mode_symlink_hardlink_and_nonregular_inputs_refuse(self):
        self.work.create_file('source',b'abc')
        path=self.path/'work/source'
        path.chmod(0o644)
        with self.assertRaises(store.Refused):
            sources.PreparedSource(self.work,'source',pin(b'abc'),deadline=time.monotonic()+5,cancel=lambda:False)
        path.chmod(0o600)
        os.symlink('source',self.path/'work/link')
        with self.assertRaises(OSError):
            sources.PreparedSource(self.work,'link',pin(b'abc'),deadline=time.monotonic()+5,cancel=lambda:False)
        os.link(path,self.path/'work/hard')
        with self.assertRaises(store.Refused):
            sources.PreparedSource(self.work,'source',pin(b'abc'),deadline=time.monotonic()+5,cancel=lambda:False)
        os.mkfifo(self.path/'work/fifo',0o600)
        with self.assertRaises(store.Refused):
            sources.PreparedSource(self.work,'fifo',(1,'a'*64),deadline=time.monotonic()+5,cancel=lambda:False)

    def test_cursor_change_refuses_and_failed_state_cannot_be_reset(self):
        with self.source() as source:
            os.lseek(source.fd,1,os.SEEK_SET)
            with self.assertRaises(store.Refused):source.read(1)
            os.lseek(source.fd,0,os.SEEK_SET)
            with self.assertRaises(store.Refused):source.read(1)
            self.assertFalse(source.receipt()['consumed_pin_verified'])

    def test_changed_same_size_bytes_after_initial_pin_refuse(self):
        with self.source() as source:
            (self.path/'work/source').write_bytes(b'changed source')
            with self.assertRaises(store.Refused):source.read(1)

    def test_incomplete_cancelled_oversize_and_forged_consumed_reads_refuse(self):
        with self.source() as source:
            source.read(1)
            with self.assertRaises(store.Refused):source.verify()
        # Separate held descriptors keep each negative state's refusal permanent.
        for size in (True,-1,65537):
            with sources.PreparedSource(self.work,'source',pin(b'private source'),deadline=time.monotonic()+5,cancel=lambda:False) as source:
                with self.assertRaises(store.Refused):source.read(size)
        with sources.PreparedSource(self.work,'source',pin(b'private source'),deadline=time.monotonic()+5,cancel=lambda:False) as source:
            source.cancel=lambda:True
            with self.assertRaises(store.Refused):source.read(1)
        with sources.PreparedSource(self.work,'source',pin(b'private source'),deadline=time.monotonic()+5,cancel=lambda:False) as source:
            original=sources.os.read
            def altered(fd,size):
                data=original(fd,size)
                return bytes([data[0]^1])+data[1:] if data else data
            with patch.object(sources.os,'read',altered):
                while source.read(sources.CHUNK):pass
                with self.assertRaises(store.Refused):source.verify()

    def base(self,raw=b'070701unchanged raw identity and trailer',**options):
        encoded=gzip.compress(raw,mtime=0)
        self.work.create_file('base.gz',encoded)
        files=PreparedFiles(self.work,maximum_logical_bytes=1024*1024,maximum_files=1)
        source=sources.PreparedSource(self.work,'base.gz',pin(encoded),deadline=time.monotonic()+5,cancel=lambda:False)
        self.addCleanup(source.close)
        return raw,encoded,files,source

    def test_fixed_base_preserves_exact_bytes_and_complete_framing_before_success(self):
        raw,encoded,files,source=self.base()
        with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),patch.object(sources,'BASE_RAW',pin(raw)):
            receipt=sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
        self.assertEqual(self.work.read_file('base.cpio'),raw)
        self.assertTrue(receipt['source']['consumed_pin_verified']);self.assertTrue(receipt['gzip']['complete'])
        self.assertFalse(receipt['base_reencoded']);self.assertFalse(receipt['artifact_qualified'])
        self.assertEqual(receipt['storage']['files'][0]['state'],'complete')

    def test_wrong_fixed_base_or_used_pass_refuses_before_output(self):
        raw,encoded,files,source=self.base()
        with self.assertRaises(store.Refused):
            sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
        source.read(1)
        with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),self.assertRaises(store.Refused):
            sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
        self.assertEqual(files.receipt()['files'],[])

    def test_wrong_decoded_digest_retains_incomplete_raw_output(self):
        raw,encoded,files,source=self.base()
        with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),patch.object(sources,'BASE_RAW',(len(raw),'a'*64)):
            with self.assertRaises(store.Refused):
                sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
        self.assertEqual(files.receipt()['files'][0]['state'],'retained-incomplete')
        self.assertEqual(self.work.read_file('base.cpio'),raw)

    def test_corrupt_framing_retains_prefix_without_claiming_source_or_output_complete(self):
        raw=b'x'*150000;encoded=bytearray(gzip.compress(raw,mtime=0));encoded[-8]^=1;encoded=bytes(encoded)
        self.work.create_file('base.gz',encoded)
        files=PreparedFiles(self.work,maximum_logical_bytes=200000,maximum_files=1)
        with sources.PreparedSource(self.work,'base.gz',pin(encoded),deadline=time.monotonic()+5,cancel=lambda:False) as source:
            with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),patch.object(sources,'BASE_RAW',pin(raw)):
                with self.assertRaises(store.Refused):
                    sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
            self.assertFalse(source.receipt()['consumed_pin_verified'])
        item=files.receipt()['files'][0]
        self.assertEqual(item['state'],'retained-incomplete');self.assertGreater(item['known_written_bytes'],0)

    def test_final_consumed_pin_refusal_retains_full_unfinished_raw_output(self):
        raw,encoded,files,source=self.base()
        with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),patch.object(sources,'BASE_RAW',pin(raw)), \
             patch.object(source,'verify',side_effect=store.Refused('final pin refused')):
            with self.assertRaises(store.Refused):
                sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=lambda:False)
        item=files.receipt()['files'][0]
        self.assertEqual(item['state'],'retained-incomplete');self.assertEqual(item['known_written_bytes'],len(raw))
        self.assertFalse(source.receipt()['consumed_pin_verified'])

    def test_cancel_after_streamed_base_prefix_retains_owned_bytes(self):
        raw,encoded,files,source=self.base(b'x'*150000)
        def cancel():return bool(files.entries and files.entries['base.cpio']['known_written_bytes'])
        with patch.object(sources,'BASE_COMPRESSED',pin(encoded)),patch.object(sources,'BASE_RAW',pin(raw)):
            with self.assertRaises(store.Refused):
                sources.preserve_base(source,files,'base.cpio',deadline=time.monotonic()+5,cancel=cancel)
        item=files.receipt()['files'][0]
        self.assertEqual(item['state'],'retained-incomplete')
        self.assertEqual(item['known_written_bytes'],65536)
        self.assertFalse(source.receipt()['consumed_pin_verified'])


if __name__=='__main__':unittest.main()
