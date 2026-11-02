"""Actual once-claimed mailbox diagnostic VM execution; no Node/spend proof."""
import hashlib
import re
import threading
import time
from types import MappingProxyType

import harness_guest_vm as vm
from harness_mailbox_firmware_wire import MAX_PARTS
from harness_mailbox_answer import MAX_CAPTURE_BYTES, project_answer
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import PublicCommandCleanupPending, QEMU_VERSION


class _Signal:
    def __init__(self, original_input, stop):
        self.input, self.stop = original_input, stop

    def is_set(self):
        return self.stop.is_set() or self.input.is_set()


class MailboxVmResult:
    """Immutable original capture/observations DATA; no public constructor.

    Physical producer/outer source joins and accounting remain the actual host's
    responsibility. This object cannot grant current permission or usage credit.
    """
    __slots__ = ('_stdout', '_stderr', '_child', '_data', '_causes')

    def __init__(self, *_args, **_kwargs):
        raise TypeError('mailbox observations require the actual original execution')

    @classmethod
    def _observed(cls, owner, *, verified):
        stdout, stderr, child = owner._capture
        if (not owner._running or owner._execution_thread is not threading.current_thread()
                or type(stdout) is not bytes or type(stderr) is not bytes
                or len(stdout)+len(stderr) > MAX_CAPTURE_BYTES
                or child.get('direct_child_reaped') is not True
                or type(child.get('child_exit')) is not int
                or type(child.get('outcome')) is not str
                or re.fullmatch(r'[a-z_]{1,64}',child['outcome']) is None):
            raise store.Refused('original bounded mailbox capture required')
        result = object.__new__(cls)
        for name, value in (
                ('_stdout', stdout), ('_stderr', stderr), ('_child', MappingProxyType(dict(child))),
                ('_causes', tuple(owner._execution_errors)),
                ('_data', MappingProxyType({
                    'scope':'original-mailbox-vm-observed-data', 'work':owner.work.relative,
                    'stdout_bytes':len(stdout), 'stderr_bytes':len(stderr),
                    'input_bytes':len(owner.input.data),
                    'input_sha256':hashlib.sha256(owner.input.data).hexdigest(),
                    'input_and_boot_reverified':verified, 'original_deadline_applied':True,
                    'provider_usage':None, 'outer_outcome':None, 'launch_qualified':False,
                }))):
            object.__setattr__(result, name, value)
        return result

    @property
    def stdout(self): return self._stdout
    @property
    def stderr(self): return self._stderr
    @property
    def private_causes(self): return self._causes

    def data(self):
        return {**self._data, 'child':dict(self._child)}

    def answer_data(self):
        """Project complete successful DATA only; no outer outcome/usage proof."""
        if (self._causes or not self._data['input_and_boot_reverified']
                or self._child.get('outcome') != 'completed' or self._child.get('child_exit') != 0
                or not all(self._child.get(name) is True for name in (
                    'direct_child_reaped','group_signals_confirmed','output_complete','final_cpu_observed'))):
            raise store.Refused('complete original mailbox capture required')
        return project_answer(self._stdout, self._stderr)

    def __setattr__(self, *_): raise AttributeError('mailbox observations are read-only')
    def __delattr__(self, *_): raise AttributeError('mailbox observations are read-only')
    def __copy__(self): raise TypeError('mailbox observations cannot be copied')
    def __deepcopy__(self, _): raise TypeError('mailbox observations cannot be copied')
    def __reduce_ex__(self, _): raise TypeError('mailbox observations cannot be serialized')
    def __init_subclass__(cls, **_): raise TypeError('mailbox observations cannot be extended')
    def __repr__(self): return '<MailboxVmResult bounded original untrusted capture/observations>'


def _consume_pending(owner, error):
    if isinstance(error, monitor.CleanupPending):
        pending = PublicCommandCleanupPending(error.child, owner.work, errors=error.errors)
    elif isinstance(error, PublicCommandCleanupPending):
        pending = error
    else:
        return
    try:
        pending.finish_before_unwind()
    finally:
        for cause in pending.errors:
            owner._remember_error(cause)


def _execute_actual(owner, port, *, start_paused):
    """Internal execution body; the preparation has already claimed this turn."""
    with owner._execution_lock:
        if (not owner._running or owner._execution_thread is not threading.current_thread()
                or owner._body_started):
            raise store.Refused('actual original mailbox execution invocation required')
        object.__setattr__(owner,'_body_started',True)
    started = time.monotonic()
    cut = min(owner.deadline, started+vm.WALL_SECONDS)
    signal = _Signal(owner.input, owner._stop)
    args = owner.arguments(port, start_paused=start_paused)
    try:
        version = owner._qemu.query(['-no-user-config','--version'], owner.work,
                                    deadline=min(cut,started+5), cancel=signal)
        if version.split(b'\n',1)[0] != b'QEMU emulator version '+QEMU_VERSION.encode():
            raise store.Refused('fixed qualified mailbox QEMU version required')
        owner.check_preparation()
        # Freeze only actual original argv; values alone are never authority.
        args = owner.arguments(port, start_paused=start_paused)
        pass_fds = owner.pass_fds

        def admission(arguments, limits, strength, accounting_scope, cancel):
            if (arguments != args or type(arguments) is not list
                    or not 1 <= len(arguments) <= 52+2*(1+MAX_PARTS)+1
                    or any(type(arg) is not str or not arg or '\0' in arg or len(arg)>2048 for arg in arguments)
                    or sum(len(arg) for arg in arguments)>32768 or type(limits) is not monitor.Limits
                    or strength != 'monitored' or accounting_scope != 'trusted-direct-process'
                    or cancel is not signal or limits.cpu_seconds != vm.CPU_SECONDS
                    or type(limits.cpu_seconds) not in (int,float)
                    or limits.footprint_bytes != vm.FOOTPRINT_BYTES or type(limits.footprint_bytes) is not int
                    or limits.output_bytes != MAX_CAPTURE_BYTES or type(limits.output_bytes) is not int
                    or limits.interval != .02 or limits.deadline != cut
                    or not monitor.finite(cut,0,float('inf'))
                    or not 0 < cut-time.monotonic() <= vm.WALL_SECONDS
                    or not monitor.supported_host()):
                raise store.Refused('fixed finite original mailbox VM guards required')
            owner.check_preparation()
            if signal.is_set(): raise store.Refused('original mailbox VM cancelled')
            monitor.owned.available()

        def before_spawn():
            # This runs after metric/work preflight waits, immediately before
            # actual spawn. Possible-start state is fixed before Popen can fail.
            owner.check_preparation()
            if signal.is_set() or time.monotonic() >= cut:
                raise store.Refused('original mailbox spawn cut refused')
            object.__setattr__(owner, '_vm_possible', True)

        captured = []
        try:
            stdout, stderr, child = monitor._run(args, owner.work,
                monitor.Limits(vm.CPU_SECONDS,vm.FOOTPRINT_BYTES,cut,output_bytes=MAX_CAPTURE_BYTES),
                strength='monitored',accounting_scope='trusted-direct-process',cancel=signal,
                _admission=admission,_pass_fds=pass_fds,_errors=owner._execution_errors,
                _before_spawn=before_spawn,_capture=captured)
        finally:
            if captured:
                object.__setattr__(owner, '_capture', captured[0])
        verified = False
        try:
            owner.check()
            # Finite post-cleanup inspection may outlive work expiry. It permits
            # no new command/source, and never changes the original work cut.
            inspection_cut = time.monotonic()+15
            for name, source in owner.boot_sources._sources.items():
                vm.verify_fd(owner.boot_sources.artifact_directory, source.fd,
                             owner.boot_sources.pins[name],deadline=inspection_cut,cancel=lambda:False)
            owner.input.check()
            owner.check()
            verified = True
        except (store.Refused,OSError) as error:
            owner._remember_error(error)
        result = MailboxVmResult._observed(owner,verified=verified)
        object.__setattr__(owner,'_result',result)
        return result
    except BaseException as error:
        _consume_pending(owner,error)  # never unwind any input scope while unreaped
        raise
