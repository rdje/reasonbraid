"""Owned held TLS fixture; expected bytes are DATA, never a source/grant owner.

Publish certificate/port before the VM produces its request. The parent writes
expected-request.json, sends A once, then owns shutdown through stdin EOF.
Only sanitized request/cleanup observations leave stdout.
"""
from pathlib import Path
import hashlib
import json
import os
import selectors
import stat
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
MAX_REQUEST = 2 * 1024 * 1024
SYNTHETIC_VALUE = 'synthetic-mailbox-only'


def checked_lookup():
    """Refuse stale project imports before importing any project helper."""
    if (not sys.flags.isolated or not sys.flags.no_site or not sys.dont_write_bytecode
            or sys.pycache_prefix is None or Path.cwd().resolve() != ROOT):
        raise ValueError('fixed isolated fixture and fresh lookup required')
    prefix = Path(sys.pycache_prefix)
    parts = prefix.relative_to(ROOT).parts
    if not parts:
        raise ValueError('private child lookup required')
    current = ROOT
    for part in parts:
        current /= part
        if current.is_symlink() or os.path.lexists(current / '.git'):
            raise ValueError('original same-repository lookup required')
        if current.stat().st_dev != ROOT.stat().st_dev:
            raise ValueError('same-volume lookup required')
    mode = prefix.stat()
    if (not stat.S_ISDIR(mode.st_mode) or mode.st_uid != os.geteuid()
            or mode.st_mode & 0o077 or any(prefix.iterdir())):
        raise ValueError('owned private empty lookup required')
    return prefix


class ExpectedRequestData:
    """One immutable diagnostic expectation, not a production request owner."""
    def __init__(self, work):
        self.work, self._encoded = work, None

    def arm(self):
        if self._encoded is not None:
            raise ValueError('expectation already armed')
        raw = self.work.read_file('expected-request.json', maximum=MAX_REQUEST)
        if not raw:
            raise ValueError('nonempty bounded expectation required')
        self._encoded = raw

    @property
    def encoded(self):
        if self._encoded is None:
            raise ValueError('actual captured expectation required before POST')
        return self._encoded


def await_arrival(arrival, input_stream):
    """A bounded arm-to-arrival wait also observes original parent EOF."""
    cut = time.monotonic() + 3
    with selectors.DefaultSelector() as selector:
        selector.register(input_stream, selectors.EVENT_READ)
        while not arrival.is_set():
            if time.monotonic() >= cut:
                raise ValueError('bounded actual POST arrival required')
            if selector.select(min(.05, max(0, cut-time.monotonic()))):
                if input_stream.read(1):
                    raise ValueError('fixture shutdown requires EOF')
                return False
    return True


def run(relative, response_kind='positive'):
    lookup = checked_lookup()
    sys.path.insert(0, str(ROOT / 'scripts'))
    import harness_monitored_worker as monitor
    import harness_private_store as store
    from harness_runtime_dependencies import PublicCommandCleanupPending
    from harness_runtime_profile import relative_path
    from probe_harness_provider_fixture import (
        server, response_case, mailbox_ceiling_response, mailbox_usage_response, MAILBOX_USAGE_CASES,
    )
    from probe_harness_provider_tls import material

    relative_path(relative)
    if response_kind in ('ordered-two', 'ordered-two-usage-absent'):
        sys.path.insert(0, str(ROOT / 'scripts' / 'tests'))
        import mailbox_ordered_tls_fixture
        with store.Directory.root() as root, root.walk(relative, private=True) as work:
            mailbox_ordered_tls_fixture.run(work, relative, lookup, sys.stdin.buffer,
                                           await_arrival, SYNTHETIC_VALUE, MAX_REQUEST,
                                           first_usage_absent=response_kind == 'ordered-two-usage-absent')
        return
    usage_cases = tuple('usage-'+case for case in MAILBOX_USAGE_CASES)
    if response_kind not in ('positive', 'mailbox-ceiling', 'partial') + usage_cases:
        raise store.Refused('fixed held mailbox response fixture required')
    usage = response_kind.removeprefix('usage-') if response_kind in usage_cases else None
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        packet = (mailbox_usage_response(usage) if usage is not None
                  else mailbox_ceiling_response() if response_kind == 'mailbox-ceiling'
                  else response_case(response_kind, SYNTHETIC_VALUE)[2])
        work.create_file('fixture-response.raw', packet, maximum=MAX_REQUEST)
        os.mkdir('fixture-tls', 0o700, dir_fd=work.fd)
        with work.walk('fixture-tls', private=True) as tls:
            try:
                material(tls)
            except monitor.CleanupPending as pending:
                PublicCommandCleanupPending(pending.child, tls).finish_before_unwind()
                raise store.Refused('fixture material cleanup was uncertain') from None
            work.create_file('certificate.pem', tls.read_file('certificate.pem', maximum=4096), maximum=4096)
            expected = ExpectedRequestData(work)
            arrival, release = threading.Event(), threading.Event()
            state = None
            try:
                with server(work, expected, SYNTHETIC_VALUE,
                            case='positive' if response_kind == 'mailbox-ceiling' or usage is not None else response_kind,
                            held_mailbox_ceiling=response_kind == 'mailbox-ceiling', tls_directory=tls,
                            held_mailbox_usage=usage,
                            arrival=arrival, release=release) as (port, state):
                    print(json.dumps({'phase': 'ready', 'port': port,
                                      'certificate': relative+'/certificate.pem'}), flush=True)
                    try:
                        arm = sys.stdin.buffer.read(1)
                        if arm:
                            if arm != b'A':
                                raise store.Refused('fixed fixture arm byte required')
                            expected.arm()
                            print(json.dumps({'phase': 'armed'}), flush=True)
                            if await_arrival(arrival, sys.stdin.buffer):
                                if len(state['requests']) != 1:
                                    raise store.Refused('one original fixture POST required')
                                row = state['requests'][0]
                                if (row['method'] != 'POST' or row['tls'] != 'TLSv1.3'
                                        or any(row[name] is not True for name in
                                               ('path_matches', 'host_matches', 'body_matches',
                                                'content_type_matches', 'authorization_matches'))
                                        or row['credential_in_body'] is not False):
                                    raise store.Refused('exact synthetic TLS request required')
                                print(json.dumps({'phase': 'post_arrived'}), flush=True)
                                if sys.stdin.buffer.read(1):
                                    raise store.Refused('fixture shutdown requires EOF')
                    finally:
                        release.set()
            finally:
                if state is not None:
                    state['expected_bytes'] = 0 if expected._encoded is None else len(expected.encoded)
                    state['response_kind'] = response_kind
                    state['response_bytes'] = len(packet)
                    state['response_sha256'] = hashlib.sha256(packet).hexdigest()
                    state['expected_sha256'] = None if expected._encoded is None else hashlib.sha256(expected.encoded).hexdigest()
                    state['lookup_empty'] = not any(lookup.iterdir())
                    work.create_file('tls-state.json', json.dumps(state, sort_keys=True).encode(), maximum=65536)
            if (state['handler_errors'] or len(state['requests']) > 1
                    or state['response_hold_timed_out'] or not state['threads_consumed']
                    or not state['lookup_empty']):
                raise store.Refused('owned fixture cleanup or request refused')
            print(json.dumps({'phase': 'stopped', 'state': state}), flush=True)


if __name__ == '__main__':
    os.umask(0o077)
    try:
        if len(sys.argv) not in (2, 3):
            raise ValueError('one repository-relative fixture and optional fixed response required')
        run(sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else 'positive')
    except Exception as error:
        print(json.dumps({'phase': 'refused', 'error_type': type(error).__name__}), flush=True)
        raise SystemExit(1) from None
