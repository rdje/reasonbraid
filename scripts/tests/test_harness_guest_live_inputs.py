"""Actual small held inputs/live disk mutations with injected VM producer."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_session as session
import harness_private_store as store
from test_harness_guest_execution import report
from test_harness_guest_session import inputs, prepare


class GuestLiveInputControls(unittest.TestCase):
    def test_original_execution_can_inspect_mutable_live_disk_without_relaxing_initial_pin(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            owner.check_inference_inputs()
            def producer(qemu, images, work, port, **kwargs):
                self.assertIs(images, owner._images)
                os.pwrite(images.disk_fd, b'guest wrote state', 0)
                with self.assertRaises(store.Refused):
                    owner.check()  # initial pin is deliberately still strict
                owner.check_inference_inputs()
                return b'guest data', b'', report(owner)
            with patch.object(session.vm, 'run', side_effect=producer):
                result = owner.execute(12345)
            self.assertIsNone(result.data()['provider_usage'])
            self.assertIsNone(result.data()['outer_outcome'])
            self.assertTrue(owner._closed)
            with self.assertRaises(store.Refused):
                owner.check_inference_inputs()

    def test_live_identity_accepts_real_between_snapshot_mtime_change_while_postrun_stays_strict(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            images = owner._images
            original_validate = store.validate
            changed = [False]
            def updating(fd, *args, **kwargs):
                metadata = original_validate(fd, *args, **kwargs)
                if fd == images.disk_fd and not changed[0]:
                    os.utime(fd, ns=(metadata.st_atime_ns, metadata.st_mtime_ns+1_000_000))
                    changed[0] = True
                return metadata
            with patch.object(store, 'validate', side_effect=updating):
                with self.assertRaises(store.Refused):
                    images.check(consumed=True)
            self.assertTrue(changed[0])
            changed[0] = False
            with patch.object(store, 'validate', side_effect=updating):
                images.check_live()
            self.assertTrue(changed[0])
            with self.assertRaises(store.Refused):
                images.check()  # original pre-launch snapshot is still enforced

    def test_equal_size_foreign_disk_and_resized_original_refuse_live_check(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            images, work = owner._images, owner._work
            work.create_file('foreign.disk', b'\0'*4096)
            foreign = os.open('foreign.disk', os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC,
                              dir_fd=work.fd)
            original = images.disk_read_fd
            try:
                images.disk_read_fd = foreign
                with self.assertRaises(store.Refused):
                    images.check_live()
            finally:
                images.disk_read_fd = original
                os.close(foreign)
            os.ftruncate(images.disk_fd, 4097)
            with self.assertRaises(store.Refused):
                images.check_live()

    def test_identical_immutable_boot_source_replacement_still_refuses_live_check(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            owner._images.check_live()
            directory = owner._artifacts
            raw = directory.read_file('kernel')
            os.rename('kernel', 'held-kernel', src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
            directory.create_file('kernel', raw)
            with self.assertRaises(store.Refused):
                owner._images.check_live()
            self.assertEqual(directory.read_file('kernel'), raw)
            self.assertEqual(directory.read_file('held-kernel'), raw)


if __name__ == '__main__':
    unittest.main()
