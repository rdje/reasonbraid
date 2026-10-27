"""Actual original/producer FD comparison; synthetic runtimes and local key only."""
from contextlib import contextmanager
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_guest_call import parse_offer
from harness_guest_input_capsule import GuestInputReceiver
from harness_guest_input_sender import GuestInputSender
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
import harness_runtime_dependencies as dependencies
import harness_worker_session as worker
from test_harness_command_cleanup import child
from test_harness_guest_input_capsule import pair
from test_harness_guest_input_sender import original
from test_harness_provider_credentials import KEY
from test_harness_provider_fixture import PublicTool
from test_harness_worker_session import PublicPython


@contextmanager
def bound():
    with original() as (call, inputs, cancel), pair() as (bridge, peer):
        offer = parse_offer(call.offer_frame()[4:])
        sender = GuestInputSender(call, bridge)
        receiver = GuestInputReceiver(peer, deadline=inputs._deadline)
        sender.publish()
        with receiver.receive() as capsule:
            yield call, inputs, cancel, capsule, offer


def session(inputs, capsule, offer, *, profile=None, work=None):
    return worker.FixtureWorkerSession(profile or inputs._profile.relative, work or offer.work,
        12345, deadline=inputs._deadline, cancel=inputs._cancel.__self__,
        input_capsule=capsule, call_offer=offer)


def key(profile):
    data = json.dumps({'kind': 'api-key', 'version': profile.settings.credential_version,
                       'value': KEY}).encode()
    profile.credential_directory.create_file('api-key.json', data, maximum=1024)


@contextmanager
def synthetic_runtimes():
    with patch.object(worker, 'WorkerPythonRuntime', side_effect=PublicPython) as python, \
            patch.object(transport, 'Executable', PublicTool), \
            patch.object(transport, 'qualify_runtime', return_value={'synthetic': True}) as query:
        yield python, query


class GuestInputMatchControls(unittest.TestCase):
    def test_exact_producer_handles_match_before_synthetic_runtime_and_actual_synthetic_key(self):
        with bound() as (call, inputs, _, capsule, offer), synthetic_runtimes() as (python, query), \
                patch.object(monitor, '_run') as run:
            key(inputs._profile)
            with session(inputs, capsule, offer) as owned:
                actual = (owned.work.fd, owned.body.fd, owned.ca.fd, owned.profile.fd,
                          owned.profile.directory.fd, owned.profile.credential_directory.fd,
                          owned.profile.attempts.fd, owned.profile.root.fd)
                for received, producer in zip(capsule._fds, actual):
                    a, b = os.fstat(received), os.fstat(producer)
                    self.assertEqual((a.st_dev, a.st_ino), (b.st_dev, b.st_ino))
                self.assertIsNone(capsule.match_inputs(profile=owned.profile, work=owned.work,
                    body=owned.body, certificate=owned.ca, request=owned.request, offer=offer))
                self.assertEqual(owned.lease.reads, 1)  # actual synthetic key read, not zero
                self.assertFalse(owned.call.used)
                self.assertEqual(python.call_count, 1)
                self.assertEqual(query.call_count, 1)
                fds = (*actual, owned.lease.fd, owned.source.fd)
            for fd in fds:
                with self.assertRaises(OSError): os.fstat(fd)
            capsule.check(); call.check_preparation()
            run.assert_not_called()

    def test_equal_bytes_profile_and_work_copies_refuse_before_queries_or_key(self):
        for case in ('work', 'profile'):
            with self.subTest(case=case), bound() as (call, inputs, _, capsule, offer), \
                    patch.object(worker, 'WorkerPythonRuntime') as python, \
                    patch.object(transport, 'FixtureRuntime') as runtime, \
                    patch.object(worker, 'CredentialLease') as lease:
                profile, work = inputs._profile.relative, offer.work
                if case == 'work':
                    with inputs._profile.attempts.walk('equal-copy', create=True, private=True) as copy:
                        copy.create_file('request.json', call._staged._body.expected)
                        copy.create_file('certificate.pem', call._certificate.expected)
                        work = copy.relative
                        # Every body/count/hash/scope/sequence label still agrees
                        # with this counterfeit work. Kernel objects must differ.
                        offer = replace(offer, work=work)
                        self.assertEqual(hashlib.sha256(copy.read_file('request.json')).hexdigest(),
                                         offer.request_sha256)
                else:
                    directory = inputs._profile.directory
                    directory.create_file('equal-provider.json', directory.read_file(inputs._profile.name))
                    profile = directory.relative+'/equal-provider.json'
                capsule.check()  # original source versions did not change
                with self.assertRaises(store.Refused):
                    session(inputs, capsule, offer, profile=profile, work=work)
                python.assert_not_called(); runtime.assert_not_called(); lease.assert_not_called()
                capsule.check(); call.check_preparation()

    def test_foreign_labels_closed_leases_and_unpaired_arguments_refuse_before_queries_or_key(self):
        for case in ('scope', 'sequence', 'bool_sequence', 'work', 'bytes', 'output', 'hash',
                     'closed', 'capsule_only', 'offer_only', 'foreign_capsule'):
            with self.subTest(case=case), bound() as (call, inputs, _, capsule, offer), \
                    patch.object(worker, 'WorkerPythonRuntime') as python, \
                    patch.object(transport, 'FixtureRuntime') as runtime, \
                    patch.object(worker, 'CredentialLease') as lease:
                actual_work = offer.work
                changed = {'scope': {'scope_id': 'foreign_scope'}, 'sequence': {'sequence': 2},
                           'bool_sequence': {'sequence': True}, 'work': {'work': offer.work+'-foreign'},
                           'bytes': {'request_bytes': offer.request_bytes+1},
                           'output': {'output_tokens': offer.output_tokens+1},
                           'hash': {'request_sha256': '0'*64}}
                if case in changed: offer = replace(offer, **changed[case])
                elif case == 'closed': capsule.close()
                elif case == 'capsule_only': offer = None
                elif case == 'offer_only': capsule = None
                elif case == 'foreign_capsule': capsule = object()
                with self.assertRaises(store.Refused):
                    session(inputs, capsule, offer, work=actual_work)
                python.assert_not_called(); runtime.assert_not_called(); lease.assert_not_called()
                call.check_preparation()

    def test_binding_rechecked_after_runtime_preparation_before_key_and_on_session_check(self):
        for case in ('during_runtime', 'after_preparation'):
            with self.subTest(case=case), bound() as (call, inputs, _, capsule, offer):
                key(inputs._profile)
                if case == 'during_runtime':
                    def runtime_query(*args, **kwargs):
                        capsule.close()
                        return {'synthetic': True}
                    with synthetic_runtimes(), \
                            patch.object(transport, 'qualify_runtime', side_effect=runtime_query), \
                            patch.object(worker, 'CredentialLease') as lease:
                        with self.assertRaises(store.Refused): session(inputs, capsule, offer)
                        lease.assert_not_called()
                    self.assertTrue(PublicPython.instances[-1].closed)
                else:
                    with synthetic_runtimes(), session(inputs, capsule, offer) as owned:
                        capsule.close()
                        with self.assertRaises(store.Refused): owned.check()
                call.check_preparation()

    def test_pending_query_cleanup_keeps_capsule_and_original_sources_until_consumed(self):
        actual = child()
        try:
            with bound() as (call, inputs, _, capsule, offer), synthetic_runtimes(), \
                    patch.object(worker, 'CredentialLease') as lease:
                pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
                def consumed(process):
                    self.assertIs(process, actual)
                    capsule.check(); call.check_preparation()
                    python = PublicPython.instances[-1]
                    self.assertFalse(python.closed); python.work.check()
                    process.returncode = -9
                with patch.object(transport, 'qualify_runtime', side_effect=pending), \
                        patch.object(dependencies, 'kill_and_reap', side_effect=consumed) as cleanup:
                    with self.assertRaisesRegex(store.Refused, 'preparation had uncertain cleanup'):
                        session(inputs, capsule, offer)
                    cleanup.assert_called_once_with(actual); lease.assert_not_called()
                self.assertTrue(PublicPython.instances[-1].closed)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                capsule.check(); call.check_preparation()
        finally:
            actual.stdout.close(); actual.stderr.close()


if __name__ == '__main__':
    unittest.main()
