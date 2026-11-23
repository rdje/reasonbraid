"""Original system Call publication/reply/notice custody; no Node/cleanup proof."""
import threading

from harness_system_broker_call import SystemBrokerCall
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_input_capsule import _SystemOwner
from harness_system_input_sender import SystemInputSender
from harness_system_serial_parent import SystemSerialParent
import harness_private_store as store


class SystemCallExchange(_SystemOwner):
    """Retain the actual Call/inputs/root through consuming I/O and cleanup.

    No selector, source FD, sequence, cut, copied permit or result is accepted.
    Construction publishes nothing. The owning execution retains every exchange,
    joins all consumers and consumes actual VM/source cleanup before release.
    """
    __slots__ = ('_lock', '_closed', '_attempted', '_inputs', '_parent', '_call',
                 '_source', '_notice', '_reply', '_error')

    def __init__(self, inputs, parent):
        if hasattr(self, '_lock'):
            raise TypeError('system exchange cannot be reinitialized')
        if type(inputs) is not SystemBrokerInputs or type(parent) is not SystemSerialParent:
            raise store.Refused('actual original system inputs and parent required')
        parent._check_inputs(inputs)
        with parent._lock:
            parent._live()
            if (parent._call is not None or not parent._execution_taken
                    or parent._execution_inputs is not inputs):
                raise store.Refused('original consumed system execution required')
            sequence = parent.next_sequence
            if sequence is None:
                raise store.Refused('original system source capacity exhausted')
        for name, value in (('_lock', threading.RLock()), ('_closed', False),
                            ('_attempted', False), ('_inputs', inputs), ('_parent', parent),
                            ('_notice', None), ('_reply', None), ('_error', None),
                            ('_source', None), ('_call', None)):
            object.__setattr__(self, name, value)
        try:
            call = SystemBrokerCall(inputs, sequence)
            object.__setattr__(self, '_call', call)
            object.__setattr__(self, '_source', SystemInputSender(call))
        except BaseException as error:
            try:
                self.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('system exchange construction and cleanup failed',
                                         [error, cleanup]) from None
            raise

    def _take_notice(self):
        notice = self._parent.take_notice(self._call)
        object.__setattr__(self, '_notice', notice)
        self._source.close()  # Wake an unstarted consumer; physical root remains held.
        return notice

    def receive_response(self):
        """Arm/publish/export/receive once; retain original owners on every exit."""
        with self._lock:
            if self._closed or self._attempted:
                raise store.Refused('one original system exchange attempt required')
            object.__setattr__(self, '_attempted', True)
            try:
                self._parent.arm_notice(self._call)
                try:
                    self._call.publish()
                    self._source.publish()
                    reply = self._call.receive_response()
                    object.__setattr__(self, '_reply', reply)  # Retain before final guard.
                    if not (self._parent.available.is_set() or self._parent.reason == 'call_notice'):
                        self._inputs.check_preparation()
                except (store.Refused, OSError) as error:
                    object.__setattr__(self, '_error', error)
                    if self._parent.reason == 'call_notice':
                        return self._take_notice()
                    raise
                # Observe notice and cancellation atomically with the reader's
                # original state. A reply never releases that reader or root.
                with self._parent._lock:
                    if self._parent.available.is_set() or self._parent.reason == 'call_notice':
                        return self._take_notice()
                    if self._parent.cancel.is_set():
                        raise store.Refused('original system exchange cancelled before reply')
                    return self._reply
            except BaseException as caught:
                prior = self._error
                error = (caught if prior is None or prior is caught else
                         BaseExceptionGroup('system exchange operation failures', [prior, caught]))
                object.__setattr__(self, '_error', error)
                failures = [error]
                for action in (self._source.close,
                               lambda: self._parent._cancel('exchange_failed'), self._parent.close):
                    try:
                        action()
                    except BaseException as cleanup:
                        failures.append(cleanup)
                if len(failures) > 1:
                    grouped = BaseExceptionGroup('system exchange stop failures', failures)
                    object.__setattr__(self, '_error', grouped)
                    raise grouped from None
                if error is not caught:
                    raise error from None
                raise

    @property
    def call(self):
        return self._call

    @property
    def notice(self):
        return self._notice

    @property
    def reply(self):
        return self._reply

    @property
    def error(self):
        return self._error

    def close(self):
        """Local cleanup only, after owning execution has joined actual consumers."""
        with self._lock:
            if self._closed:
                return
            object.__setattr__(self, '_closed', True)
            errors = []
            for owner in (self._source, self._call):
                if owner is not None:
                    try:
                        owner.close()
                    except BaseException as error:
                        errors.append(error)
            if len(errors) == 1:
                raise errors[0]
            if errors:
                raise BaseExceptionGroup('system exchange local cleanup failures', errors) from None

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system exchange cannot be extended')

    def __repr__(self):
        return '<SystemCallExchange private original Call custody>'
