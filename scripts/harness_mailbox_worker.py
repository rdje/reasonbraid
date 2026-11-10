"""Unselected fixed mailbox file-preparation main; no execution route.

Original Node/interpreter/source selection and native runtime qualification
remain separate. No flags or arguments select a task, command or producer.
"""
import fcntl
import os
from pathlib import Path
import stat
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_source_bridge import require_fixed_stdio
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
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
    """Retain all sources on actual startup through the EOF-only wait.

    The fixed main owns cleanup, including failed factories whose returned
    handle never reached this stack. This starts no command, VM or provider.
    """
    if type(startup) is not MailboxStartup:
        raise store.Refused('actual fixed mailbox startup required')
    startup.receive_input()
    sources = MailboxProfileSources.from_startup(startup)
    sources.prepare_work()
    startup.announce_readiness()
    return startup.wait_preparation_end()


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
        status = 0 if run_preparation(startup) == 'parent_closed' else 1
    except BaseException as error:
        failures.append(error)
        if startup is None and isinstance(error, MailboxStartupCleanupPending):
            startup = error.owner
    finally:
        if startup is not None:
            try:
                retained = startup.retained_profile_sources()
                if retained is not None:
                    retained.close()
            except BaseException as error:
                failures.append(error)
            try:
                startup.finish()  # All synchronous read/publish scopes have returned.
            except BaseException as error:
                failures.append(error)
    return status if not failures else 1


if __name__ == '__main__':
    raise SystemExit(main())
