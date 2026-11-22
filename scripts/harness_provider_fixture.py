"""Fixed synthetic loopback TLS producer; no production dispatch or spend API.

The trusted caller owns the lease, stdin, held files and runtime until every
child cleanup is consumed. Raw child output stays private until SSE admission.
"""

import os
import stat
import time

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_native_file import open_readonly_at
from harness_provider_credentials import CredentialLease, guard
from harness_provider_response import AcceptedStream
from harness_provider_receipt import CompletedResponse
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import Executable, PROVIDER_CURL_VERSION, PublicCommandCleanupPending
from harness_runtime_profile import metadata_stamp

HOST = 'provider.example.invalid'
ENDPOINT = 'https://' + HOST + '/v1/responses'
OUTPUT_BYTES = 16384
TLS_LIBRARY = b'OpenSSL/3.6.4'


def _close_file_owner(owner):
    owner.close()


class HeldBytes:
    """Bounded exact private fixture file, held and still named, read-only."""

    def __init__(self, work, name, expected, *, maximum):
        self._file_owner = None
        try:
            store.component(name); store.size_limit(maximum)
            if not work.private or type(expected) is not bytes or not 0 < len(expected) <= maximum:
                raise store.Refused('bounded private fixture file required')
            work.check()
            self.work, self.name, self.expected, self.maximum = work, name, expected, maximum
            self._file_owner = open_readonly_at(work.fd, name)
            self.stamp = metadata_stamp(store.validate(self.fd, work.device, directory=False, private=True))
            self.check()
        except BaseException as error:
            try:
                self.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('private file acquisition and cleanup failed',
                                         [error, cleanup]) from None
            raise

    @property
    def fd(self):
        return -1 if self._file_owner is None else self._file_owner.fileno()

    def check(self):
        if self.fd < 0: raise store.Refused('closed private fixture file')
        self.work.check()
        with store.Directory.root() as root:
            if not self.work.still_named_by(root): raise store.Refused('fixture directory changed')
        held = store.validate(self.fd, self.work.device, directory=False, private=True)
        named = os.stat(self.name, dir_fd=self.work.fd, follow_symlinks=False)
        if (metadata_stamp(held) != self.stamp or metadata_stamp(named) != self.stamp
                or not stat.S_ISREG(named.st_mode) or held.st_size != len(self.expected)
                or os.pread(self.fd, self.maximum + 1, 0) != self.expected
                or metadata_stamp(os.fstat(self.fd)) != self.stamp):
            raise store.Refused('held private fixture bytes changed')

    def rewind(self):
        self.check()
        os.lseek(self.fd, 0, os.SEEK_SET)

    def close(self):
        owner, self._file_owner = self._file_owner, None
        if owner is not None: _close_file_owner(owner)

    def __enter__(self): return self
    def __exit__(self, *args): self.close()
    def __repr__(self): return '<HeldBytes private redacted>'


def qualify_runtime(curl, work, *, deadline=None, cancel=None):
    """Query once, consuming pending child cleanup before executable/work unwind."""
    if type(curl) is not Executable: raise store.Refused('held provider runtime required')
    curl.check()
    if deadline is None:
        deadline = time.monotonic()+6
    guard(deadline, cancel)
    limits = monitor.Limits(2, 128*1024*1024, min(deadline, time.monotonic()+6), output_bytes=8192)
    try:
        stdout, stderr, process = monitor.monitored_command([str(curl.path), '-q', '--version'], work, limits,
            strength='monitored', accounting_scope='trusted-direct-process', cancel=cancel)
    except monitor.CleanupPending as pending:
        # FixtureRuntime closes its executable if this query fails. Consume
        # the exact original child while both holders are still live, even
        # past the use cut. Recovery is cleanup only, never a second query or
        # a replacement success observation for the original unknown row.
        owner = PublicCommandCleanupPending(pending.child, work, errors=pending.errors)
        try:
            owner.finish_before_unwind()
        except BaseException as cleanup:
            raise BaseExceptionGroup('runtime query and consumed cleanup failures', [pending, cleanup]) from None
        raise store.Refused('runtime query cleanup was pending') from pending
    from harness_provider_response import child_complete
    child_complete(process, len(stdout)+len(stderr))
    curl.check()
    if (stderr or not stdout.startswith(b'curl '+PROVIDER_CURL_VERSION.encode()+b' ')
            or b'libcurl/'+PROVIDER_CURL_VERSION.encode()+b' '+TLS_LIBRARY+b' ' not in stdout.splitlines()[0]):
        raise store.Refused('measured provider runtime required')
    return process


class FixtureRuntime:
    """Held provider executable bound to its own consumed native version query."""

    def __init__(self, work, *, deadline=None, cancel=None):
        self.curl = Executable('provider-curl')
        try:
            self.query = qualify_runtime(self.curl, work, deadline=deadline, cancel=cancel)
            self.check()
        except BaseException:
            self.close()
            raise

    @property
    def path(self): return self.curl.path
    def check(self): self.curl.check()
    def close(self): self.curl.close()
    def __enter__(self): return self
    def __exit__(self, *args): self.close()


def arguments(curl, port, body, ca):
    if type(port) is not int or not 1 <= port <= 65535:
        raise store.Refused('fixed loopback fixture port required')
    return [str(curl.path), '-q', '--silent', '--show-error', '--globoff', '--noproxy', '*',
            '--proto', '=https', '--retry', '0', '--max-time', '3', '--connect-timeout', '2',
            '--tlsv1.3', '--tls-max', '1.3', '--http1.1', '--header', 'Content-Type: application/json',
            '--config', '-', '--data-binary', '@/dev/fd/'+str(body.fd), '--write-out',
            '\nRB_PROVIDER_META\n%{http_code}\n%{ssl_verify_result}\n%{num_redirects}\n%{content_type}\n',
            '--connect-to', HOST+':443:127.0.0.1:'+str(port), '--cacert', '/dev/fd/'+str(ca.fd), ENDPOINT]


def preflight(lease, source, curl, body, ca, port, work):
    """Check exact fixed inputs without starting a child or granting spend."""
    try:
        if (type(lease) is not CredentialLease or type(source) is not CredentialStdin
                or source.lease is not lease or type(curl) is not FixtureRuntime
                or type(body) is not HeldBytes or type(ca) is not HeldBytes
                or body.work is not work or ca.work is not work
                or lease.profile.settings.endpoint != ENDPOINT
                or not lease._value.startswith(b'synthetic-') or body.expected != lease.request.encoded
                or not ca.expected.startswith(b'-----BEGIN CERTIFICATE-----')):
            raise store.Refused('bound synthetic fixture inputs required')
        lease.check(); source.check(); curl.check(); body.rewind(); ca.rewind()
        return arguments(curl, port, body, ca)
    except (store.Refused, OSError, TypeError, AttributeError):
        raise store.Refused('fixed protected TLS fixture refused') from None


def dispatch(lease, source, curl, body, ca, port, work):
    """One fixed fixture POST; ownership stays with caller on CleanupPending.

    No raw output escapes a refusal. No retry occurs, including after an
    ambiguous child outcome. This function never opens or chooses a key.
    """
    try:
        args = preflight(lease, source, curl, body, ca, port, work)
        limits = monitor.Limits(2, 128*1024*1024, min(lease.deadline, time.monotonic()+6), output_bytes=OUTPUT_BYTES)
        stdout, stderr, process = monitor._run(args, work, limits, strength='monitored',
            accounting_scope='trusted-direct-process', cancel=lease.cancel,
            _pass_fds=(body.fd, ca.fd), _stdin_source=source)
        # A caller-selected dictionary cannot replace the actual engine result.
        lease.check(); source.check(); curl.check(); body.check(); ca.check()
        accepted = AcceptedStream(lease, stdout, stderr, process)
        return accepted, process
    except (store.Refused, OSError, TypeError, AttributeError):
        raise store.Refused('fixed protected TLS fixture refused') from None


def dispatch_completed(lease, source, curl, body, ca, port, work):
    """Admit completion facts from the fixed host producer's own result.

    There is no caller-supplied child receipt or response dictionary. Existing
    dispatch owns filtering/cleanup and is invoked once; pending cleanup still
    transfers to the caller unchanged. This is not a durable spending decision.
    """
    accepted, process = dispatch(lease, source, curl, body, ca, port, work)
    return CompletedResponse(accepted, lease), process
