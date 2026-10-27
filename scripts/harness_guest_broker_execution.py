"""Original granted VM/broker coordination; host observations remain data only."""

import threading
import time

from harness_guest_broker_turn import GuestBrokerTurn
from harness_guest_input_capsule import _PrivateOwner
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import PublicCommandCleanupPending


class GuestBrokerExecution(_PrivateOwner):
    """Retain actual VM result/error and broker through joined protected cleanup.

    Construction starts nothing. run() accepts no command, port, body, deadline
    or copied permit; the original parent receipt and Inputs supply the binding.
    No child/console observation becomes usage, Node settlement or goal outcome.
    """
    __slots__ = ('_lock', '_inputs', '_parent', '_turn', '_attempted', '_closed',
                 '_running_thread', '_result', '_vm_error', '_errors')

    def __init__(self, inputs, parent, *, source_bridge):
        if hasattr(self, '_lock'):
            raise TypeError('guest broker execution cannot be reinitialized')
        turn = GuestBrokerTurn(inputs, parent, source_bridge=source_bridge)
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_inputs', inputs)
        object.__setattr__(self, '_parent', parent)
        object.__setattr__(self, '_turn', turn)
        object.__setattr__(self, '_attempted', False)
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_running_thread', None)
        object.__setattr__(self, '_result', None)
        object.__setattr__(self, '_vm_error', None)
        object.__setattr__(self, '_errors', [])

    def _record(self, error):
        with self._lock:
            if not any(prior is error for prior in self._errors):
                self._errors.append(error)

    def _retain_vm_error(self, error):
        # A second exception during capture keeps the first in Python's actual
        # exception chain. Recover that original pending-child owner, rather
        # than passing the replacing KeyboardInterrupt to Images cleanup.
        candidates, seen = [error], set()
        while candidates:
            original = candidates.pop()
            if id(original) in seen:
                continue
            seen.add(id(original))
            if isinstance(original, (monitor.CleanupPending, PublicCommandCleanupPending)):
                object.__setattr__(self, '_vm_error', original)
                self._record(original)
                return
            if isinstance(original, BaseExceptionGroup):
                candidates.extend(original.exceptions)
            candidates.extend(cause for cause in (original.__cause__, original.__context__)
                              if cause is not None)
        if self._vm_error is None:
            object.__setattr__(self, '_vm_error', error)

    def _join_before_unwind(self):
        # Cleanup may outlive work expiry. No new read, publication, VM or
        # deadline is created. Unknown native startup keeps all inputs held;
        # only acknowledgement/join or the original outer process owner can
        # resolve it. Never manufacture a stopped fact from ident=None.
        while True:
            try:
                if (self._turn._native_start_attempted
                        and self._turn._thread.ident is None):
                    time.sleep(0.05)
                    continue
                self._turn.join()
                return
            except BaseException as error:
                self._record(error)
                try:
                    time.sleep(0.05)
                except BaseException as interrupted:
                    self._record(interrupted)

    def run(self):
        """Run once under actual original grant, joining before input close."""
        with self._lock:
            if self._attempted or self._closed:
                raise store.Refused('one original broker execution required')
            object.__setattr__(self, '_attempted', True)
            object.__setattr__(self, '_running_thread', threading.get_ident())
        try:
            vm_entered = False
            try:
                self._turn.start()
                vm_entered = True
                try:
                    result = self._inputs._guest._execute_for_broker(self)
                    object.__setattr__(self, '_result', result)
                except BaseException as error:
                    object.__setattr__(self, '_vm_error', error)
                    raise
            except BaseException as error:
                if vm_entered:
                    self._retain_vm_error(error)
                self._record(error)
            finally:
                if self._result is None:
                    try:
                        self._turn.stop()
                    except BaseException as error:
                        self._record(error)
                # A reaped VM can consume the last response bytes before the
                # writer's final guard. Let that original broker finish under
                # its existing cut; cancelling here would manufacture failure.
                self._join_before_unwind()
                if self._turn.error is not None:
                    self._record(self._turn.error)
                try:
                    error = self._vm_error
                    # Preserve the actual pending VM child exception while
                    # Images consumes it, with Call/CA/profile scopes held.
                    self._inputs._guest.__exit__(
                        type(error) if error is not None else None, error,
                        error.__traceback__ if error is not None else None)
                except BaseException as error:
                    self._record(error)
        finally:
            object.__setattr__(self, '_running_thread', None)
        errors = self.errors
        if len(errors) == 1:
            raise errors[0]
        if errors:
            raise BaseExceptionGroup('original guest broker execution failed', list(errors)) from None
        return self._result

    def close(self):
        """Release local Call after joined broker I/O and original VM cleanup.

        VM cleanup is consumed by run(). Source-side descriptors and Node/process
        loans remain separately owned; no file is deleted, no remote cleanup or
        settlement follows. Catch run errors inside the original input scope.
        """
        with self._lock:
            if self._running_thread is not None:
                raise store.Refused('running original VM/broker custody remains owned')
            object.__setattr__(self, '_closed', True)
        try:
            self._turn.close()
        except BaseException as error:
            self._record(error)
            raise

    @property
    def turn(self):
        return self._turn

    @property
    def result(self):
        return self._result

    @property
    def vm_error(self):
        return self._vm_error

    @property
    def errors(self):
        with self._lock:
            return tuple(self._errors)

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest broker execution cannot be extended')

    def __repr__(self):
        return '<GuestBrokerExecution private original lifecycle custody>'
