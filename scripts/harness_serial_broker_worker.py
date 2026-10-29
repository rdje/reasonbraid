"""Unselected fixed serial main; original parent receipt gates VM execution.

Original Node execution selection and native qualification remain separate.
Only quiescent fixed startup receives rights; later I/O uses typed data pipes.
"""
import fcntl
import os
from pathlib import Path
import selectors
import stat
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_control_reader import finish_flow, finish_before_exit
from harness_fixture_worker import _read
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_broker_execution import GuestBrokerExecution
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_source_bridge import require_fixed_stdio
from harness_guest_source_broker_worker import _announce_clock, GUEST_CLOCK_STARTED
import harness_private_store as store
from harness_provider_credentials import guard
from harness_runtime_profile import _preparation_guard
from harness_serial_broker import parse_offer, ready_frame
import harness_guest_task_wire as task_wire
from harness_serial_startup import SerialStartup
from harness_serial_parent import SerialGuestParent
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS, write_channel_fd


def _require_null_stdio():
    """Fixed OS null roles only; this authenticates no launcher or grant."""
    null = os.stat(os.devnull)
    for fd in (1, 2):
        held = os.fstat(fd)
        if (not stat.S_ISCHR(held.st_mode)
                or (held.st_dev, held.st_rdev) != (null.st_dev, null.st_rdev)
                or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE not in (os.O_WRONLY, os.O_RDWR)):
            raise store.Refused('fixed serial null stdout/stderr required')
        os.set_inheritable(fd, False)


def _offer(startup, *, task=False):
    cut = startup.startup_started+MAX_WAIT_SECONDS
    startup.check()
    size = int.from_bytes(_read(startup.control, 4, cut), 'big')
    if not 0 < size <= MAX_FRAME_BYTES:
        raise store.Refused('bounded serial preparation frame required')
    payload = _read(startup.control, size, cut)
    offer = task_wire.parse_offer(payload) if task else parse_offer(payload)
    guard(cut, None)
    return payload, offer


def _announce(startup, inputs, *, task=False):
    cut = min(inputs._deadline, startup.startup_started+MAX_WAIT_SECONDS)
    data = memoryview(task_wire.ready_frame(inputs.offer.guest.scope_id) if task
                      else ready_frame(inputs.offer.guest.scope_id))
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(startup.control), selectors.EVENT_WRITE)
        while data:
            inputs.check_preparation()
            _preparation_guard(cut, inputs._cancel)
            if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                continue
            inputs.check_preparation()
            _preparation_guard(cut, inputs._cancel)
            try:
                count = startup.control.send(data)
            except (BlockingIOError, InterruptedError):
                continue
            if count <= 0:
                raise store.Refused('serial readiness channel closed')
            data = data[count:]
    inputs.check_preparation()
    _preparation_guard(cut, inputs._cancel)


def run_preparation(startup):
    """Own protected inputs and one unarmed cancellation reader, never execute.

    Any post-prepare input refuses. This remains a preparation-only library
    control; the fixed main selects run_execution with its actual serial parent.
    The outer fixed main retains startup through pending/joined reader cleanup.
    """
    if type(startup) is not SerialStartup:
        raise store.Refused('actual fixed serial startup required')
    watcher = None
    try:
        payload, offer = _offer(startup)
        deadline = startup.startup_started+offer.guest.lifetime_ms/1000
        watcher = GuestNoticeParent(startup.control, deadline=deadline)
        try:
            with GuestBrokerInputs.from_serial_startup(payload, startup,
                    deadline=deadline, cancel=watcher.cancel.is_set) as inputs:
                _announce(startup, inputs)
                while time.monotonic() < deadline:
                    if watcher.cancel.wait(min(.05, max(0, deadline-time.monotonic()))):
                        return watcher.reason or 'cancelled'
                    inputs.check_preparation()
                return 'deadline'
        except store.Refused:
            if watcher.cancel.is_set():
                return watcher.reason or 'cancelled'
            raise
    finally:
        finish_flow(watcher, startup.control, sys.exception())


def run_execution(startup, *, require_serial_actions=False, require_task_input=False):
    """Keep original root/VM/turn and all slots through joined local cleanup.

    Readiness arms the actual sole serial reader before publication. Only its
    matching once-received grant enters the original execution coordinator.
    Protocol3 observation is bounded lifecycle data, never usage/goal authority.
    """
    if type(startup) is not SerialStartup:
        raise store.Refused('actual fixed serial startup required')
    if require_task_input and require_serial_actions:
        raise store.Refused('exclusive fixed task/action execution required')
    watcher = execution = None
    try:
        payload, offer = _offer(startup,task=True) if require_task_input else _offer(startup)
        deadline = startup.startup_started+offer.guest.lifetime_ms/1000
        _preparation_guard(deadline, None)
        if require_task_input:
            task_wire.receive_task_input(startup,offer.guest.scope_id,deadline=deadline,cancel=lambda:False)
        watcher = SerialGuestParent(startup, deadline=deadline)
        if require_task_input:
            prepared = GuestBrokerInputs.from_task_startup(payload,startup,deadline=deadline,
                                                           cancel=watcher.cancel.is_set)
        else:
            prepared = GuestBrokerInputs.from_serial_startup(payload, startup,
                deadline=deadline, cancel=watcher.cancel.is_set, require_serial_actions=require_serial_actions)
        with prepared as inputs:
            watcher.arm_execution(inputs)
            execution = GuestBrokerExecution(inputs, watcher)
            try:
                try:
                    if require_task_input:
                        _announce(startup,inputs,task=True)
                    else:
                        _announce(startup,inputs)
                    while not watcher.execution_available.is_set():
                        if watcher.cancel.is_set():
                            return watcher.reason or 'cancelled'
                        inputs.check_preparation()
                        watcher.execution_available.wait(min(.05, max(
                            0, deadline-time.monotonic())))
                except store.Refused:
                    if watcher.cancel.is_set():
                        return watcher.reason or 'cancelled'
                    raise
                if watcher.cancel.is_set():
                    return watcher.reason or 'cancelled'
                execution.run()
            finally:
                execution.close()
        execution.publish_observation()
        return 'guest_execution_observed'
    finally:
        finish_flow(watcher, startup.control, sys.exception())


def main(*, require_serial_actions=False, require_task_input=False):
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode
            or require_serial_actions and require_task_input):
        return 2
    startup = None
    status = 1
    failures = []  # Retain original and cleanup causes while pending joins live.
    try:
        require_fixed_stdio()
        _require_null_stdio()
        startup = SerialStartup.from_stdio()
        _announce_clock(startup.control)
        if require_task_input:
            result = run_execution(startup,require_task_input=True)
        else:
            result = run_execution(startup, require_serial_actions=True) if require_serial_actions else run_execution(startup)
        status = 0 if result in ('parent_closed', 'guest_execution_observed') else 1
    except BaseException as error:
        # Pending reader custody stays on this main stack. This consumes cleanup
        # only, never repeats work or renews a cut. Unknown joins may stay held.
        failures.append(error)
        while True:
            try:
                finish_before_exit(error)
                break
            except BaseException as cleanup:
                failures.append(cleanup)
    finally:
        if startup is not None:
            try:
                startup.finish()  # Flow/exception cleanup has ended reader borrows.
            except BaseException as cleanup:
                failures.append(cleanup)
                status = 1  # No release/readiness receipt follows an uncertain close.
    return status


if __name__ == '__main__':
    raise SystemExit(main())
