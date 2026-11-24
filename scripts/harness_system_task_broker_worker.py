"""Fixed isolated system Task broker; original parent receipt gates execution.

No arguments, caller selectors, fixture conversion or diagnostic stdio output.
The actual Node/SDK/CLI selector and external provider qualification are separate.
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
from harness_guest_source_bridge import require_fixed_stdio
from harness_guest_task_wire import receive_task_input
from harness_serial_startup import SerialStartup
from harness_system_broker_execution import SystemBrokerExecution
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_broker_wire import parse_offer, ready_frame
from harness_system_serial_parent import SystemSerialParent
from harness_runtime_profile import _preparation_guard
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS, write_channel_fd
import harness_private_store as store

GUEST_CLOCK_STARTED = b'RB-GUEST-CLOCK-1\n'


def _require_null_stdio():
    """Require the fixed OS null outputs; shape authenticates no launcher."""
    null = os.stat(os.devnull)
    for fd in (1, 2):
        held = os.fstat(fd)
        mode = fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE
        if (not stat.S_ISCHR(held.st_mode)
                or (held.st_dev, held.st_rdev) != (null.st_dev, null.st_rdev)
                or mode not in (os.O_WRONLY, os.O_RDWR)):
            raise store.Refused('fixed system Task null stdout/stderr required')
        os.set_inheritable(fd, False)


def _write(startup, data, deadline, check):
    """Bounded DATA on the original write pipe; never adopts another endpoint."""
    remaining = memoryview(data)
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(startup.control), selectors.EVENT_WRITE)
        while remaining:
            check()
            _preparation_guard(deadline, None)
            if not selector.select(min(.05, max(0, deadline-time.monotonic()))):
                continue
            check()
            _preparation_guard(deadline, None)
            try:
                count = startup.control.send(remaining)
            except (BlockingIOError, InterruptedError):
                continue
            if count <= 0:
                raise store.Refused('original system Task control write closed')
            remaining = remaining[count:]
    check()
    _preparation_guard(deadline, None)


def _announce_clock(startup):
    if type(startup) is not SerialStartup:
        raise store.Refused('actual original system Task startup required')
    _write(startup, GUEST_CLOCK_STARTED, startup.startup_started+MAX_WAIT_SECONDS,
           startup.check)


def _offer(startup):
    cut = startup.startup_started+MAX_WAIT_SECONDS
    startup.check()
    size = int.from_bytes(_read(startup.control, 4, cut), 'big')
    if not 0 < size <= MAX_FRAME_BYTES:
        raise store.Refused('bounded system Task preparation frame required')
    payload = _read(startup.control, size, cut)
    offer = parse_offer(payload)
    startup.check()
    _preparation_guard(cut, None)
    return payload, offer


def _announce(startup, inputs):
    if (type(startup) is not SerialStartup or type(inputs) is not SystemBrokerInputs
            or inputs._serial_startup is not startup):
        raise store.Refused('actual original system Task readiness required')
    cut = min(inputs._deadline, startup.startup_started+MAX_WAIT_SECONDS)
    _write(startup, ready_frame(inputs.offer.guest.scope_id), cut, inputs.check_preparation)


def _run_owned(execution, startup, inputs, parent):
    """Close under original input custody, preserving use and close failures."""
    failure = None
    outcome = None
    try:
        try:
            _announce(startup, inputs)
            while not parent.execution_available.is_set():
                if parent.cancel.is_set():
                    return parent.reason or 'cancelled'
                inputs.check_preparation()
                parent.execution_available.wait(min(.05, max(
                    0, inputs._deadline-time.monotonic())))
        except store.Refused:
            if parent.cancel.is_set():
                return parent.reason or 'cancelled'
            raise
        if parent.cancel.is_set():
            return parent.reason or 'cancelled'
        execution.run()
        outcome = 'guest_execution_observed'
    except BaseException as error:
        failure = error
        raise
    finally:
        try:
            execution.close()
        except BaseException as cleanup:
            if failure is not None:
                raise BaseExceptionGroup('system Task execution and close failed',
                                         [failure, cleanup]) from None
            raise
    return outcome


def run_execution(startup):
    """Retain original startup/Task/input/parent through joined local cleanup.

    Task4 is received before the sole parent reader starts. Preparation5 and its
    ready5 family cannot select a fixture producer. Only the actual once-received
    parent execution receipt enters the existing exact system coordinator.
    """
    if type(startup) is not SerialStartup:
        raise store.Refused('actual fixed system Task startup required')
    parent = execution = None
    try:
        payload, offer = _offer(startup)
        deadline = startup.startup_started+offer.guest.lifetime_ms/1000
        _preparation_guard(deadline, None)
        receive_task_input(startup, offer.guest.scope_id, deadline=deadline,
                           cancel=lambda: False)
        parent = SystemSerialParent(startup, deadline=deadline)
        with SystemBrokerInputs.from_task_startup(payload, startup, deadline=deadline,
                                                  cancel=parent.cancel.is_set) as inputs:
            parent.arm_execution(inputs)
            execution = SystemBrokerExecution(inputs, parent)
            outcome = _run_owned(execution, startup, inputs, parent)
        if outcome == 'guest_execution_observed':
            execution.publish_observation()
        return outcome
    finally:
        finish_flow(parent, startup.control, sys.exception())


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2
    startup = None
    status = 1
    failures = []
    try:
        require_fixed_stdio()
        _require_null_stdio()
        startup = SerialStartup.from_stdio()
        _announce_clock(startup)
        outcome = run_execution(startup)
        status = 0 if outcome in ('parent_closed', 'guest_execution_observed') else 1
    except BaseException as error:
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
                startup.finish()
            except BaseException as cleanup:
                failures.append(cleanup)
    return 1 if failures else status


if __name__ == '__main__':
    raise SystemExit(main())
