"""Protected small inputs and pending cleanup; no actual VM/provider/runtime."""
from contextlib import contextmanager
import copy
import io
import json
import os
from pathlib import Path
import pickle
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_broker_inputs as broker
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_guest_broker import offer
from test_harness_guest_session import inputs
from test_harness_provider_credentials import key_fixture

CERTIFICATE = b'-----BEGIN CERTIFICATE-----\nsynthetic input only\n-----END CERTIFICATE-----\n'


@contextmanager
def sources():
    with inputs() as (guest_profile, artifacts, attempts), key_fixture(with_key=False) as (work, profile, _):
        work.create_file('certificate.pem', CERTIFICATE)
        value = offer()
        value.update(runtime_profile=guest_profile, artifacts=artifacts)
        value['provider'].update(profile=profile.relative, certificate=work.relative+'/certificate.pem')
        # Canonical request max is deliberately below a raw frame's size.
        value['provider']['maximum']['request_bytes'] = 32
        yield value, work, profile, attempts


def prepare(value, **options):
    return broker.GuestBrokerInputs(json.dumps(value).encode(),
        deadline=options.pop('deadline', time.monotonic()+3),
        cancel=options.pop('cancel', lambda: False), **options)


class GuestBrokerInputControls(unittest.TestCase):
    def test_original_profile_CA_session_reader_and_owned_close_without_key_or_query(self):
        with sources() as (value, work, original_profile, _):
            opened = []; original_open = os.open
            def open_file(name, *args, **kwargs):
                if name == 'api-key.json':
                    opened.append(name)
                return original_open(name, *args, **kwargs)
            with patch.object(os, 'open', side_effect=open_file):
                owner = prepare(value)
                try:
                    profile, certificate, guest, reader = owner.profile, owner.certificate, owner.guest, owner.reader
                    self.assertEqual(profile.relative, original_profile.relative)
                    self.assertEqual(certificate.expected, CERTIFICATE)
                    self.assertEqual(guest._deadline, owner._deadline)
                    self.assertIs(guest._cancel, owner._cancel)
                    self.assertIs(reader._session, guest)
                    raw = b'x'*64
                    os.write(guest._fifos['inference.out'], b'RBINF1 64\n'+raw)
                    self.assertEqual(reader.read_request(), raw)
                    self.assertGreater(len(raw), owner.offer.provider.maximum.request_bytes)
                    # Reading untrusted bytes creates no staged call or spend.
                    self.assertEqual(os.listdir(profile.attempts.fd), [])
                    for action in (lambda: copy.copy(owner), lambda: copy.deepcopy(owner),
                                   lambda: pickle.dumps(owner), lambda: setattr(owner, '_deadline', 0),
                                   lambda: owner.__init__(b'{}', deadline=time.monotonic()+3, cancel=lambda: False)):
                        with self.assertRaises((TypeError, AttributeError)):
                            action()
                    self.assertEqual(repr(owner), '<GuestBrokerInputs private original preparation>')
                    fds = [profile.fd, certificate.fd, reader._fd, guest._work.fd,
                           *guest._fifos.values(), *guest._images.pass_fds]
                    owner.close(); owner.close()
                    for fd in fds:
                        with self.assertRaises(OSError):
                            os.fstat(fd)
                    with self.assertRaises(store.Refused):
                        owner.check()
                    self.assertEqual(work.read_file('certificate.pem'), CERTIFICATE)
                    self.assertEqual(opened, [])
                    original_profile.check()
                finally:
                    owner.close()

    def test_invalid_expired_cancelled_nonfixture_and_bad_CA_refuse_before_guest_attempt(self):
        with sources() as (value, work, profile, attempts):
            with self.assertRaises(store.Refused):
                broker.GuestBrokerInputs(b'{}', deadline=time.monotonic()+3, cancel=lambda: False)
            for options in ({'deadline':None}, {'deadline':True}, {'deadline':time.monotonic()-1},
                            {'deadline':time.monotonic()+20}, {'cancel':None}, {'cancel':lambda:True}):
                with self.subTest(options=options), self.assertRaises(store.Refused):
                    prepare(value, **options)
            work.create_file('invalid.pem', b'invalid certificate data')
            bad = copy.deepcopy(value); bad['provider']['certificate'] = work.relative+'/invalid.pem'
            with self.assertRaises(store.Refused):
                prepare(bad)
            original = profile.directory.read_file(profile.name)
            changed = json.loads(original); changed['endpoint'] = 'https://foreign.invalid/v1/responses'
            fd = os.open(profile.name, os.O_WRONLY|os.O_TRUNC, dir_fd=profile.directory.fd)
            try:
                os.write(fd, json.dumps(changed).encode())
            finally:
                os.close(fd)
            with self.assertRaises(store.Refused):
                prepare(value)
            self.assertEqual(os.listdir(attempts.fd), [])

    def test_replaced_CA_and_expired_cancelled_enter_close_without_deleting_inputs(self):
        with sources() as (value, work, _, _):
            owner = prepare(value)
            os.rename('certificate.pem', 'original.pem', src_dir_fd=work.fd, dst_dir_fd=work.fd)
            work.create_file('certificate.pem', CERTIFICATE)
            with self.assertRaises(store.Refused):
                with owner:
                    self.fail('replaced certificate entered')
            self.assertTrue(owner._closed)
            self.assertEqual(work.read_file('original.pem'), CERTIFICATE)
            self.assertEqual(work.read_file('certificate.pem'), CERTIFICATE)
            cancel = threading.Event()
            with prepare(value, cancel=cancel.is_set) as owner:
                cancel.set()
                owner.check()  # original metadata can be inspected after cancel
                with self.assertRaises(store.Refused):
                    owner.check_preparation()
            now = time.monotonic()
            with patch.object(broker.time, 'monotonic', return_value=now) as clock:
                cut = now+0.05
                owner = prepare(value, deadline=cut)
                clock.return_value = cut+0.005
                owner.check()
                with self.assertRaises(store.Refused):
                    with owner:
                        self.fail('expired preparation entered')
            self.assertTrue(owner._closed)

    def test_original_pending_child_cleanup_sees_all_outer_inputs_and_reader_held(self):
        with sources() as (value, _, _, _):
            owner = prepare(value)
            guest = owner.guest
            fds = [owner.profile.fd, owner.certificate.fd, owner.reader._fd, guest._work.fd,
                   *guest._fifos.values(), *guest._images.pass_fds]
            class Child:
                returncode = None
                stdout, stderr = io.BytesIO(), io.BytesIO()
            child = Child(); observed = []
            def consume(original):
                try:
                    observed.append(original is child and not guest._qemu.closed
                                    and all(os.fstat(fd).st_ino > 0 for fd in fds))
                except OSError:
                    observed.append(False)
                original.returncode = -15
            with patch.object(runtime, 'kill_and_reap', side_effect=consume):
                with self.assertRaises(store.Refused):
                    with owner:
                        raise monitor.CleanupPending(child, {'outcome':'cleanup_unknown'})
            self.assertEqual(observed, [True])
            for fd in fds:
                with self.assertRaises(OSError):
                    os.fstat(fd)

    def test_close_callback_during_inner_constructor_drains_later_registered_scopes(self):
        with sources() as (value, _, _, _):
            owner = object.__new__(broker.GuestBrokerInputs)
            calls = []
            def cancel():
                calls.append(True)
                if len(calls) == 4:  # original GuestSession's first guard
                    owner.close()
                return False
            try:
                with self.assertRaises(store.Refused):
                    owner.__init__(json.dumps(value).encode(), deadline=time.monotonic()+3, cancel=cancel)
                guest = owner._guest
                self.assertTrue(guest._closed)
                self.assertTrue(guest._qemu.closed)
                self.assertEqual(owner._reader._fd, -1)
                for fd in [guest._work.fd, *guest._fifos.values(), *guest._images.pass_fds]:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
            finally:
                owner._stack.close()


if __name__ == '__main__':
    unittest.main()
