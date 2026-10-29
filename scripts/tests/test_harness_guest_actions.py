"""Subjects: harness_actions_broker_worker.py, harness_serial_broker_worker.py,
harness_guest_vm.py, harness_guest_session.py, harness_guest_broker_inputs.py.
Small protected inputs exercise selection and hashing; no actual VM/runtime.
"""
import hashlib
import json
import os
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_session as session
import harness_guest_vm as vm
import harness_private_store as store
from test_harness_guest_session import inputs
from test_harness_guest_broker_inputs import sources, prepare

PIN = (len(b'compressed'), hashlib.sha256(b'compressed').hexdigest())


def selected(profile, artifacts, **options):
    return session.GuestSession(profile, artifacts, deadline=time.monotonic()+3,
                                cancel=lambda: False, require_serial_actions=True, **options)


class ActionSelectionControls(unittest.TestCase):
    def test_selected_pin_hashes_original_input_and_retains_name_checks(self):
        with inputs() as (profile, artifacts, _), patch.object(vm, 'ACTION_INITRAMFS_PIN', PIN):
            with selected(profile, artifacts) as owner:
                original = owner._images.held['initramfs.gz']
                self.assertTrue(original.initial_pin_verified)
                self.assertEqual((original.size, original.digest), PIN)
                owner._images.artifact_receipt['program_variant'] = 'untrusted label'
                owner.check()  # Claimed label does not grant or revoke this pin.
                fd = original.fd
                with store.Directory.root() as root, root.walk(artifacts, private=True) as work:
                    os.rename('initramfs.gz', 'original.gz', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                    work.create_file('initramfs.gz', b'compressed')
                with self.assertRaises(store.Refused):
                    owner.check()
            with self.assertRaises(OSError):
                os.fstat(fd)

    def test_old_pin_and_nonboolean_selection_refuse_without_vm_disk(self):
        with inputs() as (profile, artifacts, attempts):
            for selection in (True, 1, 'serial-actions'):
                with self.subTest(selection=selection), self.assertRaises(store.Refused):
                    session.GuestSession(profile, artifacts, deadline=time.monotonic()+3,
                                         cancel=lambda: False, require_serial_actions=selection)
            for name in os.listdir(attempts.fd):
                with attempts.walk(name, private=True) as attempt:
                    self.assertNotIn('vm-disk.raw', os.listdir(attempt.fd))
            # The existing generic internal preparation still accepts this image.
            with session.GuestSession(profile, artifacts, deadline=time.monotonic()+3,
                                      cancel=lambda: False) as owner:
                owner.check()

    def test_forged_matching_receipt_and_label_cannot_replace_held_bytes(self):
        with inputs() as (profile, artifacts, attempts), patch.object(vm, 'ACTION_INITRAMFS_PIN', PIN):
            with store.Directory.root() as root, root.walk(artifacts, private=True) as work:
                receipt = json.loads(work.read_file('current-qualification.json'))
                receipt['program_variant'] = 'serial-actions'
                fd = os.open('current-qualification.json', os.O_WRONLY|os.O_TRUNC, dir_fd=work.fd)
                try:
                    os.write(fd, json.dumps(receipt).encode())
                finally:
                    os.close(fd)
                fd = os.open('initramfs.gz', os.O_WRONLY, dir_fd=work.fd)
                try:
                    os.pwrite(fd, b'X', 0)
                finally:
                    os.close(fd)
            with self.assertRaisesRegex(store.Refused, 'digest|pin'):
                selected(profile, artifacts)
            for name in os.listdir(attempts.fd):
                with attempts.walk(name, private=True) as attempt:
                    self.assertNotIn('vm-disk.raw', os.listdir(attempt.fd))

    def test_broker_propagates_fixed_selection_without_key_or_vm(self):
        with sources() as (value, _, _, attempts):
            with self.assertRaisesRegex(store.Refused, 'serial-actions'):
                prepare(value, require_serial_actions=True)
            with patch.object(vm, 'ACTION_INITRAMFS_PIN', PIN), prepare(value, require_serial_actions=True) as owner:
                self.assertTrue(owner.guest._images.held['initramfs.gz'].initial_pin_verified)
                self.assertIs(owner.guest._cancel, owner._cancel)
                self.assertEqual(owner.guest._deadline, owner._deadline)


if __name__ == '__main__':
    unittest.main()
