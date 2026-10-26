"""Canonical protected guest request staging; no key, runtime or Node grant.

The trusted synchronous caller retains the original provider profile. Guest
bytes cannot select endpoint, credential, command, work base or spending policy.
This association authenticates no FIFO/guest origin and starts no transport.
"""
from contextlib import ExitStack
import hashlib
import os
import uuid

import harness_private_store as store
from harness_inference_broker import strict_json
from harness_provider_credentials import InputLimits, ValidatedRequest, guard
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import relative_path


class GuestRequestInput:
    """Own fresh canonical input/body descriptors; borrow the exact profile.

    Keep the original profile alive until this owner's consumer finishes.
    Closing retains private input files and never closes the caller's profile.
    This is no sandbox against adversarial Python code in the host process.
    """
    __slots__ = ('_stack', '_closed', '_profile', '_request', '_work', '_body',
                 '_deadline', '_cancel', '_request_bytes', '_output_limit')

    def __init__(self, profile, frame, *, deadline, cancel=None):
        if hasattr(self, '_stack'):
            raise TypeError('guest request input cannot be reinitialized')
        object.__setattr__(self, '_stack', ExitStack())
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_deadline', deadline)
        object.__setattr__(self, '_cancel', cancel)
        try:
            guard(deadline, cancel)
            if type(profile) is not QualifiedProviderProfile or type(frame) is not bytes:
                raise store.Refused('original protected profile and guest bytes required')
            profile.check()
            object.__setattr__(self, '_profile', profile)
            # Existing typed/schema/model checks precede any new work or key I/O.
            request = ValidatedRequest(profile, frame)
            object.__setattr__(self, '_request', request)
            object.__setattr__(self, '_request_bytes', len(request.encoded))
            object.__setattr__(self, '_output_limit', strict_json(request.encoded)['max_output_tokens'])
            guard(deadline, cancel)
            work = self._stack.enter_context(self._fresh_work())
            object.__setattr__(self, '_work', work)
            maximum = InputLimits(profile.settings.model).max_request_bytes
            work.create_file('request.json', request.encoded, maximum=maximum)
            guard(deadline, cancel)
            body = self._stack.enter_context(HeldBytes(work, 'request.json', request.encoded,
                                                       maximum=maximum))
            object.__setattr__(self, '_body', body)
            self.check()
            guard(deadline, cancel)
        except (ValueError, TypeError, OSError, OverflowError):
            self.close()
            raise store.Refused('protected guest request staging refused') from None
        except BaseException:
            self.close()
            raise

    def _fresh_work(self):
        for _ in range(8):
            guard(self._deadline, self._cancel)
            self._profile.check()
            attempts = self._profile.attempts
            name = 'call-'+uuid.uuid4().hex
            relative_path(attempts.relative+'/'+name)
            try:
                os.mkdir(name, 0o700, dir_fd=attempts.fd)
            except FileExistsError:
                continue  # Never adopt, repair or delete an earlier attempt.
            return attempts.walk(name, private=True)
        raise store.Refused('fresh exclusive guest call work unavailable')

    def check(self):
        """Original metadata/bytes, usable after expiry for inspection/cleanup."""
        if self._closed:
            raise store.Refused('closed guest request input')
        self._request.check(self._profile)
        if (not self._work.still_named_by(self._profile.root)
                or self._body.work is not self._work
                or self._body.expected != self._request.encoded):
            raise store.Refused('original guest request association changed')
        self._body.check()

    def offer_frame(self, scope_id, sequence):
        """Derive private call labels under the original preparation cut/cancel.

        This encodes data only: no send, once/replay claim, Node hold or grant.
        The owning channel must later bind these labels to its original turn.
        """
        from harness_guest_call import encode_offer
        guard(self._deadline, self._cancel)
        self.check()
        frame = encode_offer(scope_id, sequence, self.work_relative, self.request_bytes,
                             self.output_limit, hashlib.sha256(self._request.encoded).hexdigest())
        self.check()
        guard(self._deadline, self._cancel)
        return frame

    @property
    def request_bytes(self):
        return self._request_bytes

    @property
    def output_limit(self):
        return self._output_limit

    @property
    def work_relative(self):
        return self._work.relative

    @property
    def request(self):
        self.check()
        return self._request

    @property
    def body(self):
        self.check()
        return self._body

    @property
    def work(self):
        self.check()
        return self._work

    def close(self):
        if not self._closed:
            object.__setattr__(self, '_closed', True)
            self._stack.close()

    def __enter__(self):
        try:
            self.check()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *args):
        self.close()

    def __setattr__(self, name, value):
        raise AttributeError('guest request input is read-only')

    def __delattr__(self, name):
        raise AttributeError('guest request input is read-only')

    def __copy__(self):
        raise TypeError('guest request input cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest request input cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest request input cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest request input cannot be extended')

    def __repr__(self):
        return '<GuestRequestInput private original canonical input>'
