"""Original granted VM/broker coordination; host observations remain data only."""

import json
import selectors
import threading
import time

from harness_guest_broker_turn import GuestBrokerTurn
from harness_guest_session import GuestSession
from harness_guest_input_capsule import _PrivateOwner
from harness_guest_result import GuestExecutionResult
from harness_guest_task_answer_wire import frames as task_answer_frames
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS, write_channel_fd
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
                 '_running_thread', '_result', '_vm_error', '_errors',
                 '_observation_attempted')

    def __init__(self, inputs, parent, *, source_bridge=None):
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
        object.__setattr__(self, '_observation_attempted', False)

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

    def _execute_vm(self):
        """Keep the fixture-only gate in its original running coordinator.

        The shared Session kernel does not import a fixture coordinator. This
        preserves the closed fixture gate without pulling its whole execution
        graph into the independent system Task entrypoint.
        """
        if type(self) is not GuestBrokerExecution:
            raise store.Refused('exact original running broker coordinator required')
        guest = self._inputs._guest
        if (type(guest) is not GuestSession or type(self._turn) is not GuestBrokerTurn
                or self._turn._inputs is not self._inputs
                or self._turn._parent is not self._parent
                or self._running_thread != threading.get_ident()
                or not self._parent._execution_taken
                or self._parent._execution_inputs is not self._inputs):
            raise store.Refused('exact original running broker coordinator required')
        self._parent._check_execution_inputs(self._inputs)
        guest._claim_execution()
        # Join the original broker before exception-aware VM cleanup/close.
        return guest._execute_body(self._inputs.offer.guest.port)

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
                    result = self._execute_vm()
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

    def publish_observation(self):
        """Publish task answer then lifecycle once, after actual local cleanup.

        The original work cut still bounds this optional diagnostic send. No
        usage, remote cleanup or outer outcome are inferred. Task answer remains
        opaque data under the same original retired-source binding and cut.
        Failure grants no retry; original Node/source owners remain separate.
        """
        with self._lock:
            if self._observation_attempted:
                raise store.Refused('one original guest observation send required')
            object.__setattr__(self, '_observation_attempted', True)
            exchange = self._turn.exchange
            if (not self._closed or self._running_thread is not None or self._errors
                    or type(self._result) is not GuestExecutionResult
                    or not self._inputs._closed or not self._inputs._guest._closed
                    or not self._turn._closed or self._turn._thread.ident is None
                    or self._turn._thread.is_alive() or self._turn.error is not None
                    or exchange is None or exchange.call._inputs is not self._inputs):
                raise store.Refused('cleaned original guest observation required')
            if self._turn._serial:
                exchanges = self._turn.exchanges
                with self._parent._lock:
                    retired = tuple(self._parent._retired)
                if (len(exchanges) != len(retired) or not exchanges
                        or any(old is not actual for old, (actual, _) in zip(exchanges, retired))):
                    raise store.Refused('all original serial exchanges retired before observation')
                for old in exchanges:
                    if (old.call._inputs is not self._inputs or not old._closed
                            or not old.call._closed or old.error is not None
                            or old.notice is not None or not old.call._response_delivered
                            or old.call.response_delivery is None):
                        raise store.Refused('cleaned original delivered serial exchanges required')
                    old.call.response_delivery.require_original(
                        old.call, old.reply, self._inputs._reader)
            observed = self._result.data()
            value = {key: observed[key] for key in (
                'child_outcome', 'child_exit', 'direct_child_reaped',
                'group_signals_confirmed', 'output_complete', 'input_reverified',
                'original_deadline_applied', 'stdout_bytes', 'stderr_bytes',
                'provider_usage', 'outer_outcome', 'launch_qualified')}
            value.update(protocol=3 if self._turn._serial else 2, kind='guest_execution_observed',
                scope_id=self._inputs.offer.guest.scope_id,
                sequence=exchange.call._sequence,
                broker_response_delivered=exchange.call._response_delivered)
            payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
            if not 0 < len(payload) <= MAX_FRAME_BYTES:
                raise store.Refused('bounded original guest observation required')
            data = len(payload).to_bytes(4, 'big')+payload
            if self._inputs._guest._task_input is not None:
                if not self._turn._serial or self._inputs._serial_startup is None:
                    raise store.Refused('original serial task answer context required')
                data = b''.join(task_answer_frames(
                    self._inputs.offer.guest.scope_id, exchange.call._sequence,
                    self._result.task_answer()))+data
            deadline = min(self._inputs._deadline, time.monotonic()+MAX_WAIT_SECONDS)
        # The broker has joined, so no concurrent call publisher can interleave.
        # Local close intentionally cancels the work Event; this data-only send
        # uses no preparation guard or reopened input, and renews no work time.
        with selectors.DefaultSelector() as selector:
            selector.register(write_channel_fd(self._parent.channel), selectors.EVENT_WRITE)
            while data:
                remaining = deadline-time.monotonic()
                if remaining <= 0:
                    raise store.Refused('original guest observation deadline')
                if not selector.select(min(remaining, 0.05)):
                    continue
                try:
                    count = self._parent.channel.send(data)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('original guest observation channel closed')
                data = data[count:]
        if time.monotonic() >= deadline:
            raise store.Refused('original guest observation deadline')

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
