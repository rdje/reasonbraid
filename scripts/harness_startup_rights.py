"""Private complete native receipt at fixed quiescent startup, never active I/O.

Original main-thread/signal/held-owner premises are supplied by the fixed caller.
No concurrent census, generic host isolation or authority follows from this helper.
"""
import array
from contextlib import contextmanager
import errno
import fcntl
import os
import signal
import socket
import sys
import threading
import time
import warnings

import harness_private_store as store
from harness_provider_credentials import guard

INT_BYTES = array.array('i').itemsize


def _startup():
    if (threading.current_thread() is not threading.main_thread()
            or threading.active_count() != 1):
        raise store.Refused('single-threaded source adoption before exec required')


def _drain(descriptors):
    # Claim all integers before any native close. Never retry an ambiguous close.
    failures = []
    for fd in descriptors:
        try:
            os.close(fd)
        except BaseException as error:
            failures.append(error)
    return failures


def _raise_cleanup(failures):
    if len(failures) == 1:
        raise failures[0]
    if failures:
        raise BaseExceptionGroup('input source cleanup failures', failures)


def _descriptor_snapshot(directory):
    """Kernel names from an original held directory; startup quiescence only."""
    _startup()
    result = set()
    for name in os.listdir(directory):
        if not name.isascii() or not name.isdecimal():
            raise store.Refused('kernel descriptor inventory required')
        fd = int(name)
        try:
            fcntl.fcntl(fd, fcntl.F_GETFD)
        except OSError as error:
            if error.errno == errno.EBADF:
                continue  # os.listdir's own transient duplicate has closed.
            raise
        result.add(fd)
    return result


@contextmanager
def _receive_descriptors(owned):
    """Claim the actual native FD delta before interpreting ancillary labels.

    Only the fixed startup phase is supported: one main Python thread, blocked
    signals, before any runtime, watcher, exec or other FD-mutating actor. This
    must never become a concurrent table sweep. Reserve a directory and spare
    before recvmsg; releasing our spare makes post-receive inspection possible
    even if incoming rights fill the table. Unknown reported integers confer no
    ownership. Every auxiliary close is claimed once; failures remain visible.
    """
    directory = spare = before = None
    added, failures = [], []
    try:
        _startup()
        if sys.platform not in ('darwin', 'linux'):
            raise store.Refused('source descriptor inventory host unqualified')
        directory = os.open('/dev/fd', os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
        spare = os.dup(directory)
        before = _descriptor_snapshot(directory)
        yield added
    except BaseException as error:
        failures.append(error)
    finally:
        if before is not None:
            closing, spare = spare, None
            try:
                os.close(closing)
            except BaseException as error:
                failures.append(error)
            try:
                added.extend(sorted(_descriptor_snapshot(directory)-before))
                owned.extend(added)  # Claim every actual import before any mark.
                for fd in added:
                    try:
                        os.set_inheritable(fd, False)
                    except BaseException as error:
                        failures.append(error)
            except BaseException as error:
                failures.append(error)
        closing = tuple(fd for fd in (spare, directory) if fd is not None)
        spare = directory = None
        failures.extend(_drain(closing))
        _raise_cleanup(failures)


class _StartupRightsReader:
    """Private shared mechanics; subclasses fix capacity/channel/cut internally."""
    __slots__ = ()

    def _wait(self, selector):
        while True:
            guard(self._cut, None)
            if selector.select(min(self._cut-time.monotonic(), 0.05)):
                guard(self._cut, None)
                return

    def _piece(self, selector, count, owned):
        while True:
            self._wait(selector)
            # No thread/exec or async Python signal handler may intervene between
            # recvmsg and tracking/marking all delivered descriptors. Restore the
            # original mask even on refusal; outer cleanup already owns the FDs.
            mask = signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP}
            previous = signal.pthread_sigmask(signal.SIG_BLOCK, mask)
            try:
                prior_count = len(owned)
                try:
                    with warnings.catch_warnings(record=True) as notices:
                        warnings.simplefilter('always', RuntimeWarning)
                        with _receive_descriptors(owned) as imported:
                            data, ancillary, flags, _ = self._channel.recvmsg(
                                count, socket.CMSG_SPACE(self._rights_capacity*INT_BYTES),
                                getattr(socket, 'MSG_CMSG_CLOEXEC', 0))
                except (BlockingIOError, InterruptedError) as error:
                    if len(owned) != prior_count:
                        raise store.Refused('source imports on incomplete receive') from error
                    continue
                invalid = bool(notices) or flags & ~getattr(socket, 'MSG_CMSG_CLOEXEC', 0)
                reported = []
                for level, kind, control in ancillary:
                    if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                        rights = array.array('i')
                        rights.frombytes(control[:len(control)-len(control) % INT_BYTES])
                        reported.extend(rights)
                        invalid = invalid or len(control) % INT_BYTES != 0
                    else:
                        invalid = True
                if len(reported) != len(set(reported)) or set(reported) != set(imported):
                    invalid = True
                if invalid:
                    raise store.Refused('complete source ancillary data required')
                # Numeric table order is ownership evidence, never role order.
                # Only complete reported rights may select protocol positions.
                owned[prior_count:] = reported
                return data, bool(ancillary)
            finally:
                signal.pthread_sigmask(signal.SIG_SETMASK, previous)

    def _read(self, selector, count, owned):
        result = bytearray()
        while len(result) < count:
            # Harvest/mark even forbidden later rights before refusing them.
            data, ancillary = self._piece(selector, count-len(result), owned)
            if ancillary:
                raise store.Refused('source rights belong to first byte only')
            if not data:
                raise store.Refused('incomplete source capsule')
            result.extend(data)
        return bytes(result)
