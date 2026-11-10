"""Original protected mailbox profile/certificate sources; no key or execution."""
from contextlib import ExitStack
import threading
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_provider import MODEL
from harness_mailbox_startup import MailboxStartup
import harness_private_store as store
from harness_provider_fixture import ENDPOINT, HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import QualifiedProfile, _preparation_guard


class _Cancelled:
    def __init__(self, startup, stop):
        self.startup = weakref.ref(startup)
        self.stop = stop

    def is_set(self):
        startup = self.startup()
        return self.stop.is_set() or startup is None or startup.is_set()


class _ProfileSources:
    """Actual retained file state, with no strong startup/handle backreference."""
    def __init__(self, startup):
        self.startup = weakref.ref(startup)
        self.deadline = startup.deadline
        self.offer = startup.offer
        self.stack = ExitStack()
        self.lock = threading.RLock()
        self.stop = threading.Event()
        self.signal = _Cancelled(startup, self.stop)
        self.runtime = self.provider = self.certificate = self.certificate_directory = None
        self.prepared = self.closed = self.finished = False
        self.primary = None
        self.errors = []

    def guard(self):
        startup = self.startup()
        if self.closed or startup is None:
            raise store.Refused('closed original mailbox profile sources')
        startup.check_preparation()
        _preparation_guard(self.deadline, self.signal.is_set)

    def check(self):
        if self.closed or not self.prepared:
            raise store.Refused('incomplete or closed mailbox profile sources')
        self.runtime.check()
        self.provider.check()
        if not self.certificate_directory.still_named_by(self.provider.root):
            raise store.Refused('original mailbox certificate directory changed')
        self.certificate.check()

    def close(self):
        with self.lock:
            self.stop.set()
            if not self.closed:
                self.closed = True  # Claim callbacks before their native closes.
                try:
                    self.stack.close()
                except BaseException as error:
                    self.errors.append(error)
                finally:
                    self.finished = True
            if len(self.errors) == 1:
                raise self.errors[0]
            if self.errors:
                raise BaseExceptionGroup('mailbox profile source close failures', self.errors)


class MailboxProfileSources(_PrivateOwner):
    """Alias of once-claimed actual startup-retained protected sources.

    All returned settings/identity observations are DATA. The actual startup
    retains this state through handle loss and refuses premature pipe cleanup.
    No Node/root/Call, credential contents, work, boot, VM or grant is created.
    """
    __slots__ = ('_startup', '_state')

    def __init__(self):
        raise TypeError('actual mailbox startup profile preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox profile sources cannot be extended')

    @classmethod
    def _alias(cls, startup, state):
        if (type(startup) is not MailboxStartup or type(state) is not _ProfileSources
                or startup._sources is not state or state.startup() is not startup):
            raise store.Refused('actual retained mailbox profile sources required')
        owner = object.__new__(cls)
        object.__setattr__(owner, '_startup', startup)
        object.__setattr__(owner, '_state', state)
        return owner

    @classmethod
    def from_startup(cls, startup):
        if type(startup) is not MailboxStartup:
            raise store.Refused('original mailbox pipe/input owner required')
        state = _ProfileSources(startup)
        # Allocate the handle before installing state or opening any file.
        owner = object.__new__(cls)
        object.__setattr__(owner, '_startup', startup)
        object.__setattr__(owner, '_state', state)
        try:
            with state.lock:
                startup._claim_profile_sources(state)
                state.guard()
                state.runtime = state.stack.enter_context(QualifiedProfile(
                    state.offer.runtime_profile, deadline=state.deadline, cancel=state.signal.is_set))
                state.guard()
                state.provider = state.stack.enter_context(QualifiedProviderProfile(state.offer.provider_profile))
                if state.provider.settings.endpoint != ENDPOINT or state.provider.settings.model != MODEL:
                    raise store.Refused('fixed synthetic mailbox provider profile required')
                state.guard()
                parent, _, name = state.offer.certificate.rpartition('/')
                if not parent:
                    raise store.Refused('protected mailbox certificate directory required')
                state.certificate_directory = state.stack.enter_context(state.provider.root.walk(parent, private=True))
                data = state.certificate_directory.read_file(name, maximum=4096)
                if not data.startswith(b'-----BEGIN CERTIFICATE-----'):
                    raise store.Refused('fixed mailbox certificate data required')
                state.certificate = state.stack.enter_context(HeldBytes(state.certificate_directory, name, data, maximum=4096))
                state.guard()
                state.prepared = True
                state.check()
                state.guard()
            return owner
        except BaseException as initial:
            state.primary = initial
            try:
                state.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('mailbox profile preparation and cleanup failed', [initial, cleanup]) from None
            raise

    @property
    def deadline(self):
        return self._state.deadline

    @property
    def provider_settings(self):
        """Immutable operator intent, not credentials or current admission."""
        if not self._state.prepared:
            raise store.Refused('complete mailbox profile data required')
        return self._state.provider.settings

    @property
    def private_causes(self):
        state = self._state
        return tuple(([state.primary] if state.primary is not None else []) + state.errors)

    def is_bound_to(self, startup):
        return (type(startup) is MailboxStartup and self._startup is startup
                and startup._sources is self._state)

    def is_same_sources(self, other):
        return type(other) is MailboxProfileSources and self._state is other._state

    def check(self):
        """Held metadata/bytes inspection, available after cut or cancellation."""
        with self._state.lock:
            self._state.check()

    def check_preparation(self):
        with self._state.lock:
            self._state.guard()
            self._state.check()
            self._state.guard()

    def close(self):
        self._state.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *_):
        self.close()

    def __repr__(self):
        return '<MailboxProfileSources original retained files; no launch permit>'
