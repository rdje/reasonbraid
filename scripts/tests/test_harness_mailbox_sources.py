"""Actual native input and protected source FDs; controlled small asset pins."""
import copy
import errno
import gc
import hashlib
import json
import os
from pathlib import Path
import pickle
import subprocess
import sys
import tempfile
import unittest
import weakref
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_sources as module
import harness_private_store as store
import harness_provider_fixture as fixture
import harness_runtime_profile as runtime
from harness_mailbox_startup import MailboxStartupCleanupPending
from test_harness_mailbox_startup import run_case
from test_harness_serial_startup import live


def private(path, data):
    path.write_bytes(data)
    path.chmod(0o600)


def settings(startup, work, case):
    relative = work.relative_to(ROOT).as_posix()
    for name in ('assets', 'runtime-attempts', 'provider-attempts', 'credentials'):
        (work / name).mkdir(mode=0o700)
    body = b'controlled readonly runtime asset'
    private(work / 'assets/small.dat', body)
    private(work / 'runtime.json', json.dumps({'version': 1, 'profile': runtime.PROFILE_ID,
        'assets': relative + '/assets', 'attempts': relative + '/runtime-attempts'}).encode())
    endpoint = 'https://system.example.invalid/v1/responses' if case == 'system' else module.ENDPOINT
    model = {'invalid': 'wrong-model', 'system': 'operator-model'}.get(case, module.MODEL)
    private(work / 'provider.json', json.dumps({'version': 1, 'profile': runtime.PROFILE_ID,
        'endpoint': endpoint, 'model': model,
        'credential': {'path': relative + '/credentials/unopened.key', 'version': 'v1'},
        'attempts': relative + '/provider-attempts', 'tls': {'minimum': '1.3', 'trust': 'system'}}).encode())
    if not case.startswith('system'):
        private(work / 'certificate.pem', b'-----BEGIN CERTIFICATE-----\ncontrolled-data\n-----END CERTIFICATE-----\n')
    return {'small.dat': (len(body), hashlib.sha256(body).hexdigest())}


def run_sources(case):
    references, close_errors = [], []
    native_close = os.close
    close_file_owner = fixture._close_file_owner
    def cleanup(startup):
        try:
            startup.finish()
        except MailboxStartupCleanupPending as pending:
            assert case == 'close-reuse' and pending.causes == tuple(close_errors)
            assert startup._finished and startup._sources.finished

    def inspect(startup, work):
        references.append(weakref.ref(startup))
        assert startup.retained_profile_sources() is None
        pins = settings(startup, work, case)
        before = live()
        with patch.object(runtime, 'supported_host', return_value=True), \
                patch.object(runtime, 'ASSETS', pins):
            if case in ('invalid', 'system-fixture-domain'):
                try:
                    module.MailboxProfileSources.from_startup(startup)
                except store.Refused:
                    pass
                else:
                    raise AssertionError('incompatible mailbox provider model accepted')
                failed = startup.retained_profile_sources()
                assert failed is not None and failed.private_causes
                assert failed._state.finished
                failed.close()
                assert live() == before
                return {'refused': True, 'files_closed': True}
            source = module.MailboxProfileSources.from_startup(startup)
            source.check_preparation()
            state = source._state
            acquired = {fd: pin for fd, pin in live().items() if fd not in before}
            assert acquired
            assert source.is_bound_to(startup) and not source.is_bound_to(object())
            assert source.deadline == startup.deadline
            assert source.provider_settings.credential_version == 'v1'
            if case == 'system':
                assert state.system and state.certificate is state.certificate_directory is None
                assert source.provider_settings.model == 'operator-model'
                assert not (work / 'certificate.pem').exists()
            assert not (work / 'credentials/unopened.key').exists()
            assert not list((work / 'runtime-attempts').iterdir())
            assert not list((work / 'provider-attempts').iterdir())
            assert not (work / 'artifacts').exists()
            for operation in (module.MailboxProfileSources,
                              lambda: module.MailboxProfileSources.from_startup({'scope': startup.offer.scope_id}),
                              lambda: module.MailboxProfileSources.from_startup(startup),
                              lambda: copy.copy(source), lambda: pickle.dumps(source)):
                try:
                    operation()
                except (TypeError, store.Refused):
                    pass
                else:
                    raise AssertionError('recreated source custody from data/alias')
            alias = startup.retained_profile_sources()
            assert alias.is_same_sources(source) and alias._state is state
            del source
            gc.collect()
            assert all(os.fstat(fd) for fd in acquired), 'handle loss released original sources'
            if case in ('provider-name', 'certificate-name'):
                path = work / ('provider.json' if case == 'provider-name' else 'certificate.pem')
                data = path.read_bytes()
                path.rename(work / 'original-source')
                private(path, data)
                try:
                    alias.check_preparation()
                except store.Refused:
                    pass
                else:
                    raise AssertionError('equal-byte replacement replaced a retained source')
            if case == 'close-reuse':
                error = OSError(errno.EIO, 'controlled released source close failure')
                close_errors.append(error)
                target = state.certificate.fd
                calls = []
                with tempfile.TemporaryFile(dir=work) as canary:
                    identity = os.fstat(canary.fileno()).st_ino
                    def close(owner):
                        fd = owner.fileno()
                        calls.append(fd)
                        close_file_owner(owner)
                        if fd == target:
                            os.dup2(canary.fileno(), fd, inheritable=False)
                            raise error
                    with patch.object(fixture, '_close_file_owner', side_effect=close):
                        for _ in range(2):
                            try:
                                alias.close()
                            except OSError as actual:
                                assert actual is error
                            else:
                                raise AssertionError('original source close error forgotten')
                    assert calls.count(target) == 1, 'injected native close must land exactly once'
                    assert len(calls) == len(set(calls))
                    assert os.fstat(target).st_ino == identity
                    assert alias.private_causes == (error,)
                    native_close(target)  # Exactly the test-created replacement owner.
            else:
                # Startup cleanup cannot close imports while protected sources
                # retain the original borrow, even after the returned handle is lost.
                try:
                    startup.finish()
                except MailboxStartupCleanupPending as pending:
                    assert pending.owner is startup
                else:
                    raise AssertionError('live profile borrow released startup imports')
                if case == 'original':
                    alias.check()  # Metadata inspection remains after cancellation.
                    try:
                        alias.check_preparation()
                    except store.Refused:
                        pass
                    else:
                        raise AssertionError('canceled source preparation accepted')
                alias.close()
                with patch.object(os, 'close', side_effect=AssertionError('native source close retried')):
                    alias.close()
            assert state.finished
            assert live() == before, 'source cleanup changed an original or retained a descriptor'
            return {'source_fds': len(acquired), 'files_closed': True,
                    'original_cut': alias.deadline == startup.deadline,
                    'cause_retained': case == 'close-reuse'}

    result = run_case('full', inspect, cleanup, system=case.startswith('system'))
    if case != 'close-reuse':
        gc.collect()
        assert references[0]() is None, 'startup/profile state created an ownership cycle'
    return {'case': case, 'native': result}


class MailboxProfileSourceControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-profile-cache-') as cache:
            result = subprocess.run(
                [sys.executable, '-X', 'pycache_prefix=' + cache, '-I', '-B', '-S', __file__, '--child', case],
                cwd=ROOT, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['native']['leftovers'], 0)
        self.assertTrue(record['native']['sources']['files_closed'])
        print(result.stdout.decode().strip())

    def test_original_retained_source_borrow_handle_loss_and_cleanup(self):
        self.child('original')

    def test_named_source_replacements_refuse(self):
        for case in ('provider-name', 'certificate-name'):
            with self.subTest(case=case):
                self.child(case)

    def test_wrong_provider_fails_without_opening_key_or_work(self):
        self.child('invalid')

    def test_original_system_profiles_allow_the_operator_model_and_refuse_fixture_domain(self):
        self.child('system')
        self.child('system-fixture-domain')

    def test_close_error_stays_owned_and_reused_descriptor_is_not_retried(self):
        self.child('close-reuse')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_sources(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
