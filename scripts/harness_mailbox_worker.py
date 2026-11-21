"""Unselected fixed mailbox main with original once execution and joined cleanup.

Original Node/interpreter/source selection and native runtime qualification
remain separate. No flags or arguments select a task, command or producer.
"""
import fcntl
import json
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


def _retain_failure(startup, failures, coordinator):
    """Bounded private diagnostic DATA after cleanup; never completion authority.

    Keep only types/locations, never exception messages, values or source text.
    A failed capture cannot replace the original causes or change their status.
    """
    if type(startup) is not MailboxStartup:
        return
    relative = Path.cwd().relative_to(store.ROOT)
    if (len(relative.parts) != 3 or relative.parts[:2] != ('target', 'mailbox-workers')
            or not relative.name.startswith('worker-')):
        return
    pending = list(failures[:8])
    if coordinator is not None:
        pending.extend(coordinator.private_causes[:8])
    errors, seen = [], set()
    while pending and len(errors) < 8:
        error = pending.pop(0)
        if not isinstance(error, BaseException) or id(error) in seen:
            continue
        seen.add(id(error))
        if isinstance(error, BaseExceptionGroup):
            pending[:0] = list(error.exceptions[:8])
        cause = error.__cause__
        if cause is None and not error.__suppress_context__:
            cause = error.__context__
        if cause is not None:
            pending.insert(0, cause)
        frames, trace = [], error.__traceback__
        for _ in range(64):
            if trace is None:
                break
            code = trace.tb_frame.f_code
            frames.append({'file': Path(code.co_filename).name[:64],
                           'function': code.co_name[:64], 'line': trace.tb_lineno})
            trace = trace.tb_next
        errors.append({'module': type(error).__module__[:64],
                       'type': type(error).__qualname__[:64], 'frames': frames[-8:]})
    watch = startup.retained_parent_watch()
    reason = watch.reason if watch is not None else None
    if reason not in ('stopped', 'deadline', 'unexpected_input', 'parent_closed', 'reader_error'):
        reason = None
    record = {'scope': 'fixed-mailbox-failure-data-only', 'errors': errors,
              'parent_reason': reason,
              'elapsed_ms': int((time.monotonic() - startup.startup_started) * 1000),
              'remaining_ms': int((startup.deadline - time.monotonic()) * 1000)}
    raw = json.dumps(record, sort_keys=True).encode()
    with store.Directory.root() as root, root.walk(relative.as_posix(), private=True) as work:
        actual, named = os.stat('.'), os.fstat(work.fd)
        if (actual.st_dev, actual.st_ino) != (named.st_dev, named.st_ino):
            raise store.Refused('actual private mailbox working directory required')
        work.create_file('mailbox-failure.json', raw, maximum=16384)


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2
    startup = None
    coordinator = None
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
        if status != 0 or failures:
            try:
                _retain_failure(startup, failures, coordinator)
            except BaseException:
                pass  # Diagnostics cannot replace the retained original failure.
    return status if not failures else 1


if __name__ == '__main__':
    raise SystemExit(main())
