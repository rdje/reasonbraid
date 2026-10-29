"""Original guest custody and fixed candidate execution; no spending authority."""
from contextlib import ExitStack
import json
import os
import threading
import uuid

import harness_guest_vm as vm
from harness_guest_task_input import TaskInput, validate_task
import harness_private_store as store
import harness_runtime_profile as policy
from harness_guest_result import GuestExecutionResult
from harness_runtime_dependencies import Executable


class _OriginalCancellation:
    def __init__(self, callback):
        self._callback = callback

    def is_set(self):
        return bool(self._callback())


class GuestSession:
    """Own fixed operator inputs and a fresh private attempt until cleanup.

    Preparation starts no command, VM, broker or provider. Configuration and
    receipts are data, never Node admission or accounting authority. The trusted
    host retains this original owner; it cannot be copied or reconstructed from
    a receipt. No sandbox against adversarial code in this host process is claimed.
    """

    def __init__(self, profile_relative, artifact_relative, *, deadline, cancel, require_serial_actions=False,
                 task_data=None):
        if hasattr(self, '_stack'):
            raise TypeError('guest session cannot be reinitialized')
        self._stack, self._closed = ExitStack(), False
        self._inference_lock = threading.RLock()
        self._inference_claimed = False
        self._inference_channel = None
        self._used = False
        self._task_input = None
        self._deadline, self._cancel = deadline, cancel
        try:
            if deadline is None or not callable(cancel):
                raise store.Refused('original bounded preparation deadline/cancel required')
            self._guard()
            if task_data is not None:
                if require_serial_actions:
                    raise store.Refused('exclusive task/action preparation required')
                validate_task(task_data)
            policy.relative_path(profile_relative)
            policy.relative_path(artifact_relative)
            self._profile = self._stack.enter_context(policy.QualifiedProfile(
                profile_relative, deadline=deadline, cancel=cancel))
            attempts = self._profile.attempts.relative
            if (attempts == artifact_relative or attempts.startswith(artifact_relative+'/')
                    or artifact_relative.startswith(attempts+'/')):
                raise store.Refused('separate immutable artifacts and private attempts required')
            self._artifacts = self._stack.enter_context(
                self._profile.root.walk(artifact_relative, private=True))
            self._profile.check()
            self._work = self._stack.enter_context(self._fresh_attempt())
            self._guard()
            self._owner = {'version': 1, 'scope': 'reasonbraid-private-guest-preparation',
                           'profile': profile_relative, 'artifacts': artifact_relative,
                           'attempt': self._work.relative}
            self._work.create_file('owner.json', json.dumps(self._owner, sort_keys=True).encode(), maximum=4096)
            self._fifos = {}
            for name in ('inference.in', 'inference.out'):
                self._guard()
                os.mkfifo(name, 0o600, dir_fd=self._work.fd)
                fd = os.open(name, os.O_RDWR | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC,
                             dir_fd=self._work.fd)
                self._stack.callback(os.close, fd)
                self._fifos[name] = fd
            vm.check_channel(self._work)
            if task_data is not None:
                self._task_input = self._stack.enter_context(TaskInput(
                    self._work, task_data, deadline=deadline, cancel=cancel))
            self._qemu = self._stack.enter_context(Executable('qemu-system-aarch64'))
            self._guard()
            # Enter last: pending cleanup is handled while qemu/channel/work/
            # profile scopes are still held. No VM or public query starts here.
            image_options = {'require_task_input':True} if self._task_input is not None else {}
            self._images = self._stack.enter_context(vm.Images(
                self._artifacts, self._work, deadline=deadline, cancel=cancel,
                require_serial_actions=require_serial_actions, **image_options))
            self.check()
            self._guard()
        except BaseException:
            self.close()
            raise

    def _guard(self):
        policy._preparation_guard(self._deadline, self._cancel)

    def _fresh_attempt(self):
        for _ in range(8):
            self._guard()
            self._profile.check()
            name = 'guest-'+uuid.uuid4().hex
            policy.relative_path(self._profile.attempts.relative+'/'+name)
            try:
                os.mkdir(name, 0o700, dir_fd=self._profile.attempts.fd)
            except FileExistsError:
                continue  # Never adopt, chmod, delete or repair a collided name.
            return self._profile.attempts.walk(name, private=True)
        raise store.Refused('fresh exclusive private guest attempt unavailable')

    def check(self):
        """Metadata/ownership inspection, usable after work expiry for cleanup."""
        self._check(consumed=False)

    def check_inference_inputs(self):
        """Inspect original live inputs without pinning mutable guest disk time.

        Before original execution consumption the initial disk pin still applies.
        This grants no VM execution, FIFO origin, Node admission or inference.
        """
        self._check(consumed=self._used, live_disk=self._used)

    def _check(self, *, consumed, live_disk=False):
        if self._closed:
            raise store.Refused('closed guest preparation')
        self._profile.check()
        for directory in (self._artifacts, self._work):
            if not directory.still_named_by(self._profile.root):
                raise store.Refused('original guest directory name changed')
        vm.check_channel(self._work)
        for name, fd in self._fifos.items():
            held = os.fstat(fd)
            named = os.stat(name, dir_fd=self._work.fd, follow_symlinks=False)
            if (held.st_dev, held.st_ino) != (named.st_dev, named.st_ino):
                raise store.Refused('original guest FIFO changed')
        self._qemu.check()
        if self._task_input is not None:
            self._task_input.check()
        if live_disk:
            self._images.check_live()
        else:
            self._images.check(consumed=consumed)

    def execute(self, host_control_port):
        """Consume this owner once for the fixed candidate VM, then close it.

        No broker/provider route is created. The original time/cancel and fixed
        producer remain mandatory; child/console observations grant no usage,
        task completion or Node permission. Native qualification is separate.
        """
        self._claim_execution()  # duplicate calls must not close a live first run
        try:
            return self._execute_body(host_control_port)
        except BaseException as error:
            # Even a call made outside `with session` retains original pending
            # cleanup before any held input/channel/runtime scope can close.
            self.__exit__(type(error), error, error.__traceback__)
            raise
        finally:
            self.close()

    def _claim_execution(self):
        with self._inference_lock:
            if self._used or self._closed:
                raise store.Refused('original guest execution already consumed or closed')
            self._used = True

    def _execute_body(self, host_control_port):
        self.check()
        self._guard()
        signal = self._task_input if self._task_input is not None else _OriginalCancellation(self._cancel)
        task_options = {'task_input':self._task_input} if self._task_input is not None else {}
        stdout, stderr, report = vm.run(
            self._qemu, self._images, self._work, host_control_port,
            cancel=signal, deadline=self._deadline, **task_options)
        self._check(consumed=True)
        return GuestExecutionResult._observed(self, stdout, stderr, report)

    def _execute_for_broker(self, execution):
        """Borrow custody only to the exact running coordinator; no new permit."""
        from harness_guest_broker_execution import GuestBrokerExecution
        if (type(execution) is not GuestBrokerExecution
                or execution._inputs._guest is not self
                or execution._turn._inputs is not execution._inputs
                or execution._running_thread != threading.get_ident()
                or not execution._parent._execution_taken
                or execution._parent._execution_inputs is not execution._inputs):
            raise store.Refused('exact original running broker coordinator required')
        execution._parent._check_execution_inputs(execution._inputs)
        self._claim_execution()
        # The coordinator joins its original broker before exception-aware VM
        # cleanup and Session close. The legacy execute() still closes itself.
        return self._execute_body(execution._inputs.offer.guest.port)

    def receipt(self):
        self.check()
        return {**self._owner, 'state': 'protected-guest-prepared',
                'launch_qualified': False, 'runtime_dependencies_qualified': False,
                'vm_starts': 0, 'provider_requests': 0}

    def prepare_inference_channel(self, max_request_bytes):
        """Claim one original inference-channel owner before execution; no grant."""
        from harness_guest_channel import GuestInferenceChannel
        return GuestInferenceChannel(self, max_request_bytes)

    def close(self):
        with self._inference_lock:
            if self._closed:
                return
            self._closed = True
            channel = self._inference_channel
        try:
            self._stack.close()
        finally:
            if channel is not None:
                channel.close()

    def __enter__(self):
        try:
            self.check()
            return self
        except BaseException:
            # A failed __enter__ never receives __exit__ from Python. No child
            # exists during preparation, so release all original descriptors.
            self.close()
            raise

    def __exit__(self, kind, error, traceback):
        with self._inference_lock:
            if self._closed:
                return False
            self._closed = True
            channel = self._inference_channel
        try:
            # Preserve the active exception: stack.close() would erase pending
            # child cleanup before Images could consume its original owner.
            return self._stack.__exit__(kind, error, traceback)
        finally:
            # Do not put a new close callback above Images on the stack: an
            # interruption there could mask the original pending VM exception.
            if channel is not None:
                channel.close()

    def __copy__(self):
        raise TypeError('guest session cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest session cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest session cannot be serialized')

    def __repr__(self):
        return '<GuestSession private original preparation>'
