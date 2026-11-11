#!/usr/bin/env python3
"""Fixed diagnostic cleanup fault around actual main(); no wire selectors."""
from contextlib import ExitStack
import copy
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import harness_mailbox_source_worker as worker
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as dependencies
from harness_mailbox_source_startup import MailboxSourceStartup, MailboxSourceCleanupPending


class _PendingPost:
    """Observe actual objects; inject only the first POST cleanup refusal."""
    def __init__(self):
        self.root = self.post = self.pending = self.work_pin = None
        self.roots, self.children, self.errors = [], [], []
        self.refusals = self.recoveries = 0
        self.observed = {}
        self.first = store.Refused('controlled first main POST cleanup refusal')
        self.original_from_stdio = MailboxSourceStartup.from_stdio
        self.original_popen = monitor.subprocess.Popen
        self.owned_reap = monitor.owned.kill_and_reap
        self.public_reap = dependencies.kill_and_reap
        self.launch_material_absent = True

    def from_stdio(self):
        root = self.original_from_stdio()
        self.roots.append(root)  # Retain the actual factory result immediately.
        self.root = root
        return root

    def popen(self, arguments, **options):
        if self.root is not None and self.root._credential_state is not None:
            value = self.root._credential_state._value
            if value and value.decode('ascii') in str(arguments)+str(options.get('env')):
                self.launch_material_absent = False
                raise store.Refused('main diagnostic launch material refused')
        child = self.original_popen(arguments, **options)
        self.children.append(child)  # Before any inspection or wait.
        try:
            if '--data-binary' in arguments:
                self.post = child
                work = self.root._credential_state._inputs[2]
                pin = os.fstat(work.fd)
                self.work_pin = (pin.st_dev, pin.st_ino, pin.st_mode, pin.st_uid)
        except BaseException as error:
            self.errors.append(error)  # Never hide a spawned child from its owner.
        return child

    def refuse(self, child):
        if child is not self.post:
            return self.owned_reap(child)  # Real runtime query is unchanged.
        self.refusals += 1
        if self.refusals == 1:
            raise self.first
        return self.owned_reap(child)

    def inspect_pending(self, child):
        root = self.root
        with root._lock:
            pending = root._native_pending
            self.pending = pending
            active = root._native_active
            state = root._credential_state
            capsule, profile, work, body, ca, _request = state._inputs
            self.observed.update(
                actual_pending_child=(type(pending) is monitor.CleanupPending
                    and pending.child is child is self.post
                    and any(child is made for made in self.children)),
                first_failure_is_pending=root._failure is pending,
                native_scope_retained=active is not None and active[1] is root._stdin_state,
                child_unreaped_before_recovery=child.returncode is None,
                first_cause_retained=(type(pending) is monitor.CleanupPending
                    and len(pending.errors) == 1 and pending.errors[0] is self.first),
                material_and_inputs_held=(state._value is not None and all(os.fstat(fd)
                    for fd in (root._header, root._stdin_state._fd, root._control.fileno(),
                        work.fd, body.fd, ca.fd, profile.fd, *capsule._fds))),
                parent_reader_retained=(root._parent_state is not None
                    and not root._parent_state._reader.closed
                    and root._parent_state._reader.thread is not None),
                finish_retains_actual_pending=False)
            self.observed['original_pending_process'] = copy.deepcopy(pending.receipt)
            try:
                root.finish()
            except MailboxSourceCleanupPending as owner:
                self.observed['finish_retains_actual_pending'] = (owner.owner is root
                    and any(cause is pending for cause in owner.causes) and not root._finished
                    and root._credential_state._value is not None
                    and os.fstat(root._header) is not None)

    def recover(self, child):
        if child is not self.post:
            return self.public_reap(child)
        self.recoveries += 1
        try:
            self.inspect_pending(child)
        except BaseException as error:
            self.errors.append(error)
        finally:
            # Failed diagnostic inspection cannot bypass actual public recovery.
            self.public_reap(child)
        self.observed.update(child_reaped_after_recovery=child.returncode is not None,
            child_pipes_closed_after_recovery=child.stdout.closed and child.stderr.closed,
            recovered_child_exit=child.returncode)

    def report(self, status):
        root = self.root
        state = root._source_call_state
        return {**self.observed,
            'scope':'actual-main-pending-post-cleanup-observation',
            'main_status':status, 'original_roots':len(self.roots),
            'injected_refusals':self.refusals, 'native_recoveries':self.recoveries,
            'native_children':len(self.children), 'inspection_errors':len(self.errors),
            'launch_material_absent':self.launch_material_absent,
            'native_children_reaped':all(child.returncode is not None for child in self.children),
            'native_pipes_closed':all(pipe is None or pipe.closed for child in self.children
                for pipe in (child.stdout, child.stderr)),
            'runtime_query_joined':len(self.children) == 2 and self.children[0].returncode == 0,
            'root_finished':root._finished,
            'parent_reader_joined':root._parent_state._reader.closed,
            'native_scope_joined':root._native_active is None,
            'header_retired':root._header == -1 and root._credential_state._value is None,
            'stdin_retired':root._stdin_state._fd == -1,
            'pending_cause_retained':root._native_pending is self.pending is root._failure,
            'first_failure_group_retained':any(self.accepts(error) for error in state._errors),
            'original_pending_process_unchanged':self.pending.receipt == self.observed['original_pending_process'],
            'retained_process':copy.deepcopy(state._process)}

    def accepts(self, error):
        def leaves(value):
            if isinstance(value, BaseExceptionGroup):
                return [leaf for nested in value.exceptions for leaf in leaves(nested)]
            return [value]
        actual = leaves(error)
        return (isinstance(error, BaseExceptionGroup) and len(actual) == 2
            and any(value is self.pending for value in actual)
            and any(value is self.first for value in actual))


def run():
    probe = _PendingPost()
    with ExitStack() as patches:
        patches.enter_context(patch.object(MailboxSourceStartup, 'from_stdio', side_effect=probe.from_stdio))
        patches.enter_context(patch.object(monitor.subprocess, 'Popen', side_effect=probe.popen))
        patches.enter_context(patch.object(monitor.owned, 'kill_and_reap', side_effect=probe.refuse))
        patches.enter_context(patch.object(dependencies, 'kill_and_reap', side_effect=probe.recover))
        status = worker.main()  # Actual unchanged main, original scopes/guards/cuts.
    report = json.dumps(probe.report(status), sort_keys=True, allow_nan=False).encode()
    # Main has finished its work scope. Reopen the same pinned private directory
    # solely for bounded diagnostic DATA; never add a frame to the source reply.
    with store.Directory.root() as root, root.walk(probe.root.preparation_data.call.work, private=True) as work:
        pin = os.fstat(work.fd)
        if (pin.st_dev, pin.st_ino, pin.st_mode, pin.st_uid) != probe.work_pin:
            raise store.Refused('original main diagnostic directory required')
        work.create_file('source-pending-probe.json', report, maximum=64*1024)
    return status


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed main pending-cleanup child accepts no selectors')
    os.umask(0o077)
    raise SystemExit(run())
