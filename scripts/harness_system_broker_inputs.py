"""Original system Task input custody, without fixture CA or provider access."""
from contextlib import ExitStack
import threading
from types import MethodType
from urllib.parse import urlsplit

from harness_guest_session import GuestSession
import harness_private_store as store
from harness_provider_credentials import InputLimits
from harness_provider_fixture import ENDPOINT as FIXTURE_ENDPOINT
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import _preparation_guard
from harness_serial_startup import SerialStartup
from harness_system_broker_wire import parse_offer
from harness_system_input_capsule import _SystemOwner


def _event(callback):
    if (type(callback) is not MethodType or callback.__func__ is not threading.Event.is_set
            or type(callback.__self__) is not threading.Event):
        raise store.Refused('original system parent cancellation Event required')
    return callback.__self__


def _cleanup_error(error, operation, message):
    try:
        operation()
    except BaseException as cleanup:
        if cleanup is error:
            raise
        raise BaseExceptionGroup(message, [error, cleanup]) from None


class SystemBrokerInputs(_SystemOwner):
    """Borrow one actual startup; own profile and task session until joined use.

    The fixed caller retains startup outermost and joins its readers/consumers
    before closure. Neither this host-local type nor its DATA authenticates Node.
    GuestSession consumes actual pending VM cleanup before outer profile closure.
    """
    __slots__ = ('_stack', '_lock', '_closed', '_offer', '_deadline', '_cancel',
                 '_profile', '_guest', '_reader', '_control_channel', '_serial_startup')

    def __init__(self):
        raise TypeError('use original system Task startup preparation')

    @classmethod
    def from_task_startup(cls, payload, startup, *, deadline, cancel):
        if cls is not SystemBrokerInputs or type(startup) is not SerialStartup:
            raise store.Refused('actual original system Task startup required')
        owner = object.__new__(cls)
        for name, value in (('_stack', ExitStack()), ('_lock', threading.RLock()),
                            ('_closed', False), ('_deadline', deadline), ('_cancel', cancel),
                            ('_serial_startup', startup)):
            object.__setattr__(owner, name, value)
        try:
            channel, data = startup._claim_task_preparation()  # Before parse/open/callback.
            offer = parse_offer(payload)
            object.__setattr__(owner, '_offer', offer)
            object.__setattr__(owner, '_control_channel', channel)
            _event(cancel)
            owner._guard()
            if (offer.guest.scope_id != startup._task_input_scope
                    or deadline > startup.startup_started + offer.guest.lifetime_ms / 1000):
                raise store.Refused('original system Task scope and preparation origin required')
            profile = owner._stack.enter_context(QualifiedProviderProfile(offer.provider.profile))
            object.__setattr__(owner, '_profile', profile)
            if urlsplit(profile.settings.endpoint).hostname == urlsplit(FIXTURE_ENDPOINT).hostname:
                raise store.Refused('explicit system provider profile required')
            owner._guard()
            # Last scope retains task/runtime/FIFO/images until actual child cleanup.
            guest = owner._stack.enter_context(GuestSession(
                offer.guest.runtime_profile, offer.guest.artifacts,
                deadline=deadline, cancel=cancel, task_data=data))
            object.__setattr__(owner, '_guest', guest)
            reader = guest.prepare_inference_channel(InputLimits.max_request_bytes)
            object.__setattr__(owner, '_reader', reader)
            owner.check_preparation()
            return owner
        except BaseException as error:
            object.__setattr__(owner, '_closed', True)
            failures = [error]
            for operation in (lambda: owner._stack.__exit__(type(error), error, error.__traceback__),
                              startup.close):
                try:
                    operation()
                except BaseException as cleanup:
                    if cleanup is not error:
                        failures.append(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('system preparation and cleanup failed', failures) from None
            raise

    def _guard(self):
        with self._lock:
            if self._closed:
                raise store.Refused('closed system broker inputs')
            _preparation_guard(self._deadline, self._cancel)
            if self._closed:
                raise store.Refused('closed system broker inputs')

    def check(self):
        """Inspect original metadata after expiry; grant no new work or cleanup."""
        with self._lock:
            if self._closed:
                raise store.Refused('closed system broker inputs')
            self._profile.check()
            guest = self._guest
        with guest._inference_lock:
            guest.check_inference_inputs()
        with self._lock:
            if self._closed:
                raise store.Refused('closed system broker inputs')

    def check_preparation(self):
        self._guard()
        self._serial_startup.check()
        if self._control_channel is not self._serial_startup.control:
            raise store.Refused('original system control association required')
        task = self._guest._task_input
        if (task is None or task.data is not self._serial_startup._task_input
                or task.deadline != self._deadline
                or self._offer.guest.scope_id != self._serial_startup._task_input_scope):
            raise store.Refused('original system startup Task input association required')
        self.check()
        self._guard()

    @property
    def offer(self):
        return self._offer

    @property
    def profile(self):
        self.check()
        return self._profile

    @property
    def guest(self):
        self.check()
        return self._guest

    @property
    def reader(self):
        self.check()
        return self._reader

    def _claim_close(self):
        with self._lock:
            if self._closed:
                return False
            object.__setattr__(self, '_closed', True)
            return True

    def close(self):
        if self._claim_close():
            self._stack.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException as error:
            _cleanup_error(error, self.close, 'system input check and cleanup failed')
            raise

    def __exit__(self, kind, error, traceback):
        if not self._claim_close():
            return False
        if error is None:
            return self._stack.__exit__(kind, error, traceback)
        _cleanup_error(error, lambda: self._stack.__exit__(kind, error, traceback),
                       'system input use and cleanup failed')
        return False

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system broker inputs cannot be extended')

    def __repr__(self):
        return '<SystemBrokerInputs private original preparation>'
