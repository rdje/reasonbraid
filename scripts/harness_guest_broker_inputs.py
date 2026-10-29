"""Original protected broker inputs; no VM, provider, key read or spend grant."""
from contextlib import ExitStack
import threading
import time

from harness_guest_broker import parse_offer
from harness_guest_session import GuestSession
from harness_guest_task_input import validate_task
import harness_private_store as store
from harness_provider_credentials import InputLimits
from harness_provider_fixture import ENDPOINT, HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import _preparation_guard
from harness_worker_control import prepare_channel
from harness_guest_reply_pipe import GuestReplyReader


class GuestBrokerInputs:
    """Own provider/CA before guest scopes and preserve exception-aware cleanup.

    Use on the owning turn; callers own/join any later broker threads before
    closure. Returned views borrow this owner. No adversarial host-Python
    isolation, original Node authority or fixture TLS qualification is implied.
    Transferred SCM source leases are independently owned. Local close deletes
    no staged files and releases no remote process or Node loan.
    """
    __slots__ = ('_stack', '_lock', '_closed', '_offer', '_deadline', '_cancel',
                 '_profile', '_ca_directory', '_certificate', '_guest', '_reader', '_control_channel',
                 '_reply_reader', '_serial_startup')

    def __init__(self, payload, *, deadline, cancel, control_channel=None, reply_reader=None,
                 require_serial_actions=False, task_data=None):
        if hasattr(self, '_stack'):
            raise TypeError('guest broker inputs cannot be reinitialized')
        object.__setattr__(self, '_stack', ExitStack())
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_deadline', deadline)
        object.__setattr__(self, '_cancel', cancel)
        object.__setattr__(self, '_control_channel', control_channel)
        object.__setattr__(self, '_reply_reader', reply_reader)
        object.__setattr__(self, '_serial_startup', None)
        try:
            if task_data is not None:
                if require_serial_actions:
                    raise store.Refused('exclusive fixed task/action preparation required')
                validate_task(task_data)
            offer = parse_offer(payload)  # Data validation before input opens.
            object.__setattr__(self, '_offer', offer)
            if deadline is None or not callable(cancel):
                raise store.Refused('original preparation cut/cancel required')
            self._guard()
            if reply_reader is not None:
                if type(reply_reader) is not GuestReplyReader:
                    raise store.Refused('original typed broker reply reader required')
                reply_reader.check()
            if deadline-time.monotonic() > offer.guest.lifetime_ms/1000:
                raise store.Refused('preparation cut exceeds configured lifetime')
            if control_channel is not None:
                # Borrow only: the original worker joins its parent watcher and
                # closes this same object after input cleanup. No new callback.
                prepare_channel(control_channel)
            profile = self._stack.enter_context(QualifiedProviderProfile(offer.provider.profile))
            object.__setattr__(self, '_profile', profile)
            if profile.settings.endpoint != ENDPOINT:
                raise store.Refused('fixed synthetic provider profile required')
            self._guard()
            parent, _, name = offer.provider.certificate.rpartition('/')
            if not parent:
                raise store.Refused('protected fixture certificate directory required')
            directory = self._stack.enter_context(profile.root.walk(parent, private=True))
            object.__setattr__(self, '_ca_directory', directory)
            certificate = directory.read_file(name, maximum=4096)
            if not certificate.startswith(b'-----BEGIN CERTIFICATE-----'):
                raise store.Refused('fixed fixture certificate data required')
            held = self._stack.enter_context(HeldBytes(directory, name, certificate, maximum=4096))
            object.__setattr__(self, '_certificate', held)
            self._guard()
            # Last owned scope: its Images consumes pending VM cleanup before
            # any outer provider/CA descriptor can close. Add no callback above it.
            task_options = {'task_data':task_data} if task_data is not None else {}
            guest = self._stack.enter_context(GuestSession(
                offer.guest.runtime_profile, offer.guest.artifacts,
                deadline=deadline, cancel=cancel, require_serial_actions=require_serial_actions, **task_options))
            object.__setattr__(self, '_guest', guest)
            # Raw RBINF1 bytes include the envelope; the host's request maximum
            # meters canonical POST bytes and must be checked after staging.
            reader = guest.prepare_inference_channel(InputLimits.max_request_bytes)
            object.__setattr__(self, '_reader', reader)
            self.check_preparation()
        except BaseException:
            # A callback can close while an inner constructor is still running.
            # Drain any scopes registered after that close as well. ExitStack
            # already removed earlier callbacks, so this retries no closed FD.
            object.__setattr__(self, '_closed', True)
            self._stack.close()
            raise

    @classmethod
    def from_serial_startup(cls, payload, startup, *, deadline, cancel, require_serial_actions=False):
        """Prepare one root from actual startup, borrowing no per-call slot.

        The original caller keeps startup outermost through reader/consumer
        cleanup. Failure stops its claims/control writes, retaining all read/
        slot custody. Wire normalization copies data, never admission authority.
        """
        return cls._from_startup(payload,startup,deadline=deadline,cancel=cancel,
                                 require_serial_actions=require_serial_actions,task=False)

    @classmethod
    def from_task_startup(cls, payload, startup, *, deadline, cancel):
        """Borrow only this actual startup's completed original task input.

        Fixed task worker selection is out of band. Payload labels and matched
        bytes confer no original Node, source, execution or spending authority.
        """
        return cls._from_startup(payload,startup,deadline=deadline,cancel=cancel,
                                 require_serial_actions=False,task=True)

    @classmethod
    def _from_startup(cls,payload,startup,*,deadline,cancel,require_serial_actions,task):
        from harness_serial_startup import SerialStartup
        from harness_serial_broker import _one_call_payload
        from harness_guest_task_wire import _serial_payload
        if type(startup) is not SerialStartup:
            raise store.Refused('actual fixed serial startup required')
        owner = None
        try:
            if task:
                channel,data = startup._claim_task_preparation()
                normalized = _one_call_payload(_serial_payload(payload))
            else:
                channel = startup._claim_preparation()  # Before parse/open/callback.
                data = None
                normalized = _one_call_payload(payload)
            offer = parse_offer(normalized)
            if task and offer.guest.scope_id != startup._task_input_scope:
                raise store.Refused('original received task scope required')
            if deadline is None or not callable(cancel):
                raise store.Refused('original serial preparation cut/cancel required')
            _preparation_guard(deadline, cancel)
            if deadline > startup.startup_started+offer.guest.lifetime_ms/1000:
                raise store.Refused('original serial preparation origin required')
            task_options = {'task_data':data} if task else {}
            owner = cls(normalized, deadline=deadline, cancel=cancel,
                        control_channel=channel, require_serial_actions=require_serial_actions, **task_options)
            object.__setattr__(owner, '_serial_startup', startup)
            owner.check_preparation()
            return owner
        except BaseException as error:
            failures = [error]
            if owner is not None:
                try:
                    owner.close()
                except BaseException as cleanup:
                    failures.append(cleanup)
            try:
                startup.close()  # Never close its borrowed reader or slots here.
            except BaseException as cleanup:
                failures.append(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('serial preparation and cleanup failed', failures) from None
            raise

    def _guard(self):
        with self._lock:
            if self._closed:
                raise store.Refused('closed guest broker inputs')
            _preparation_guard(self._deadline, self._cancel)
            if self._closed:
                raise store.Refused('closed guest broker inputs')

    def check(self):
        """Original metadata inspection remains usable after work expiry."""
        with self._lock:
            if self._closed:
                raise store.Refused('closed guest broker inputs')
            self._profile.check()
            self._certificate.check()
            guest = self._guest
        # Session execution can close independently of this outer owner. Hold
        # its original state lock through metadata reads, without nesting the
        # broker lock (a cancellation callback may reenter broker closure).
        with guest._inference_lock:
            guest.check_inference_inputs()
        with self._lock:
            if self._closed:
                raise store.Refused('closed guest broker inputs')

    def check_preparation(self):
        self._guard()
        if self._serial_startup is not None:
            self._serial_startup.check()
            if self._control_channel is not self._serial_startup.control:
                raise store.Refused('original serial control association required')
            task_input = self._guest._task_input
            if ((task_input is None) != (self._serial_startup._task_input is None)
                    or task_input is not None and (task_input.data is not self._serial_startup._task_input
                        or self._offer.guest.scope_id != self._serial_startup._task_input_scope)):
                raise store.Refused('original startup task input association required')
        self.check()
        if self._reply_reader is not None: self._reply_reader.check()
        self._guard()

    @property
    def offer(self):
        return self._offer  # Immutable labels are data, including after closure.

    @property
    def profile(self):
        self.check()
        return self._profile

    @property
    def certificate(self):
        self.check()
        return self._certificate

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
        except BaseException:
            self.close()
            raise

    def __exit__(self, kind, error, traceback):
        if not self._claim_close():
            return False
        # stack.close() would erase the original pending child exception.
        return self._stack.__exit__(kind, error, traceback)

    def __setattr__(self, name, value):
        raise AttributeError('guest broker inputs are read-only')

    def __delattr__(self, name):
        raise AttributeError('guest broker inputs are read-only')

    def __copy__(self):
        raise TypeError('guest broker inputs cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest broker inputs cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest broker inputs cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest broker inputs cannot be extended')

    def __repr__(self):
        return '<GuestBrokerInputs private original preparation>'
