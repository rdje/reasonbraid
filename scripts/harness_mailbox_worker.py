"""Unselected fixed mailbox main with original once execution and joined cleanup.

Original Node/interpreter/source selection and native runtime qualification
remain separate. No flags or arguments select a task, command or producer.
"""
import fcntl
import os
from pathlib import Path
import stat
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_source_bridge import require_fixed_stdio
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_coordinator import MailboxCoordinatorPending
import harness_private_store as store


def _require_null_stdio():
    null = os.stat(os.devnull)
    for fd in (1, 2):
        held = os.fstat(fd)
        if (not stat.S_ISCHR(held.st_mode)
                or (held.st_dev, held.st_rdev) != (null.st_dev, null.st_rdev)
                or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE not in (os.O_WRONLY, os.O_RDWR)):
            raise store.Refused('fixed mailbox null stdout/stderr required')
        os.set_inheritable(fd, False)


def run_preparation(startup):
    """Prepare/Ready, then receive original Execute or close on parent EOF.

    The fixed main owns cleanup, including failed factories whose returned
    handle never reached this stack. Only the original coordinator derives
    execution; neither matched DATA nor this return value grants Node use.
    """
    if type(startup) is not MailboxStartup:
        raise store.Refused('actual fixed mailbox startup required')
    startup.receive_input()
    sources = MailboxProfileSources.from_startup(startup)
    sources.prepare_work()
    startup.announce_readiness()
    if startup.receive_execution() is None:
        return 'parent_closed'
    coordinator = startup.run_coordinator()
    return 'completed' if coordinator.completed else 'incomplete'


def _finish_coordinator(coordinator, failures):
    """Keep the real process/root until original native cleanup is consumed.

    An attempted native start with no identity is unknown, never known unused.
    Cleanup may outlive the first cut; it cannot start work or renew that cut.
    Pending markers do not accumulate as extra failures on each observation.
    """
    while not coordinator.retired:
        try:
            coordinator.finish_cleanup()
        except MailboxCoordinatorPending as error:
            if error.startup is not coordinator._startup:
                failures.append(error)
        except BaseException as error:
            if not any(prior is error for prior in failures):
                failures.append(error)
        if not coordinator.retired:
            try:
                time.sleep(.02)  # Observe original acknowledgement; never replace a job.
            except BaseException as error:
                if not any(prior is error for prior in failures):
                    failures.append(error)


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2
    startup = None
    status = 1
    failures = []  # Keep original causes through every cleanup attempt.
    try:
        require_fixed_stdio()
        _require_null_stdio()
        startup = MailboxStartup.from_stdio()  # Before any thread or file preparation.
        startup.announce_clock()
        status = 0 if run_preparation(startup) in ('parent_closed', 'completed') else 1
    except BaseException as error:
        failures.append(error)
        if startup is None and isinstance(error, MailboxStartupCleanupPending):
            startup = error.owner
    finally:
        if startup is not None:
            coordinator = startup.retained_coordinator()
            if coordinator is not None:
                _finish_coordinator(coordinator, failures)
            else:
                try:
                    retained = startup.retained_profile_sources()
                    if retained is not None:
                        retained.close()
                except BaseException as error:
                    failures.append(error)
                try:
                    startup.finish()  # No coordinator/native job was created.
                except BaseException as error:
                    failures.append(error)
    return status if not failures else 1


if __name__ == '__main__':
    raise SystemExit(main())
