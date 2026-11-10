"""Actual child/FD custody for harness_provider_fixture.py pending runtime queries.

The query result is controlled; disposable children are real, without descendants.
This is no provider-runtime/native-monitor/TLS qualification.
"""
import copy
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
import harness_provider_fixture as fixture
import harness_monitored_worker as monitor
import harness_runtime_dependencies as dependencies
import harness_owned_child as owned
import harness_private_store as store


def leaves(error):
    if isinstance(error,BaseExceptionGroup):
        return [leaf for part in error.exceptions for leaf in leaves(part)]
    return [error]


def finish_test_child(child, work, holders):
    """Emergency cleanup before a reproducer's actual work scope unwinds."""
    try:
        if child.returncode is None:
            dependencies.PublicCommandCleanupPending(child,work).finish_before_unwind()
    finally:
        child.stdout.close();child.stderr.close()
        for holder in holders: holder.close()


def observe(case):
    owned.available()
    with tempfile.TemporaryDirectory(prefix='runtime-query-pending-',dir=ROOT/'target') as name, \
            store.Directory.root() as root, root.walk(Path(name).relative_to(ROOT).as_posix(),private=True) as work:
        child = subprocess.Popen([sys.executable,'-I','-B','-S','-c','import time; time.sleep(30)'],
            stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True,
            cwd=ROOT/work.relative,env={'PATH':os.defpath,'HOME':str(ROOT/work.relative),'TMPDIR':str(ROOT/work.relative)})
        actual_reap = dependencies.kill_and_reap
        first = store.Refused('controlled first query cleanup refusal')
        later = store.Refused('controlled recovery uncertainty')
        row = {'outcome':'cleanup_unknown','direct_child_reaped':False,
               'group_signals_confirmed':False,'child_exit':None}
        pending = monitor.CleanupPending(child,row,errors=(first,) if case == 'first-error' else ())
        original = copy.deepcopy(row)
        holders, closes, recoveries, queries = [], [], [], []
        error = None

        class HeldTool:
            """Actual descriptor holder for this controlled query, no native tool claim."""
            def __init__(self, name):
                assert name == 'provider-curl'
                self.path, self.fd = ROOT/work.relative, os.dup(work.fd)
                self.pin = os.fstat(self.fd)
                holders.append(self)
            def check(self):
                assert self.fd >= 0 and os.path.samestat(os.fstat(self.fd),self.pin)
                work.check()
            def close(self):
                if self.fd >= 0:
                    closes.append({'reaped':child.returncode is not None,'pipes_closed':child.stdout.closed and child.stderr.closed})
                    fd,self.fd = self.fd,-1;os.close(fd)

        def query(*args,**kwargs):
            holders[0].check();work.check()
            assert child.returncode is None and not owned.exited_unreaped(child)
            queries.append(True)
            raise pending

        def recover(actual):
            assert actual is child
            holders[0].check();work.check()
            recoveries.append({'same_child':actual is pending.child,'tool_held':holders[0].fd >= 0,
                               'unreaped':child.returncode is None,'row_unchanged':row == original})
            if case == 'transient' and len(recoveries) == 1: raise later
            actual_reap(actual)
            if case == 'reaped-uncertainty': raise later

        try:
            with patch.object(fixture,'Executable',HeldTool), \
                    patch.object(monitor,'monitored_command',side_effect=query), \
                    patch.object(dependencies,'kill_and_reap',side_effect=recover):
                try: fixture.FixtureRuntime(work)
                except BaseException as failure: error = failure
        finally:
            # Keep actual work and pipe owners even when the old constructor
            # closes its tool early or an assertion exposes another failure.
            finish_test_child(child,work,holders)
        assert child.returncode is not None and child.stdout.closed and child.stderr.closed
        assert row == original and len(queries) == 1
        result = {'case':case,'actual_children':1,'all_children_reaped':True,'all_pipes_closed':True,
                  'queries':len(queries),'recoveries':recoveries,'tool_closes':closes,'original_row_unchanged':row == original}
        print(result,flush=True)
        assert closes == [{'reaped':True,'pipes_closed':True}], 'executable retired before actual query child/pipes joined'
        assert len(recoveries) == (2 if case == 'transient' else 1)
        assert all(all(item.values()) for item in recoveries)
        if case == 'plain':
            assert isinstance(error,store.Refused) and error.__cause__ is pending
        else:
            assert isinstance(error,BaseExceptionGroup)
            actual = leaves(error)
            assert any(value is pending for value in actual)
            assert any(value is (first if case == 'first-error' else later) for value in actual)
        assert len(holders) == 1 and holders[0].fd == -1
        return result


class FixtureRuntimePendingControls(unittest.TestCase):
    def test_actual_child_and_tool_held_until_plain_pending_query_recovery(self): observe('plain')
    def test_original_first_cause_retained_after_actual_recovery(self): observe('first-error')
    def test_transient_recovery_never_retries_query_or_retires_tool_early(self): observe('transient')
    def test_reaped_uncertainty_refuses_without_signaling_again(self): observe('reaped-uncertainty')

    def test_emergency_cleanup_keeps_work_and_holder_through_unconfirmed_reap(self):
        with tempfile.TemporaryDirectory(prefix='runtime-query-rescue-',dir=ROOT/'target') as name, \
                store.Directory.root() as root, root.walk(Path(name).relative_to(ROOT).as_posix(),private=True) as work:
            child = subprocess.Popen([sys.executable,'-I','-B','-S','-c','import time; time.sleep(30)'],
                stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True,
                cwd=ROOT/work.relative,env={'PATH':os.defpath,'HOME':str(ROOT/work.relative),'TMPDIR':str(ROOT/work.relative)})
            actual_reap = dependencies.kill_and_reap
            first, attempts, closes = store.Refused('controlled first emergency reap refusal'), [], []
            class Holder:
                def __init__(self): self.fd = os.dup(work.fd)
                def close(self):
                    if self.fd >= 0:
                        closes.append({'reaped':child.returncode is not None,
                                       'pipes_closed':child.stdout.closed and child.stderr.closed})
                        fd,self.fd = self.fd,-1;os.close(fd)
            holder = Holder()
            def reap(actual):
                assert actual is child and child.returncode is None
                work.check();os.fstat(holder.fd)
                attempts.append(actual)
                if len(attempts) == 1: raise first
                actual_reap(actual)
            error = None
            try:
                with patch.object(dependencies,'kill_and_reap',side_effect=reap):
                    try: finish_test_child(child,work,[holder])
                    except BaseException as failure: error = failure
            finally:
                # The outer guard keeps this deliberate red repro safe even
                # while testing an unsafe inner emergency-cleanup sequence.
                try:
                    if child.returncode is None:
                        dependencies.PublicCommandCleanupPending(child,work).finish_before_unwind()
                finally:
                    child.stdout.close();child.stderr.close();holder.close()
            print({'case':'emergency-rescue','attempts':len(attempts),'tool_closes':closes,
                   'actual_child_reaped':child.returncode is not None,'pipes_closed':child.stdout.closed and child.stderr.closed},flush=True)
            self.assertEqual(closes,[{'reaped':True,'pipes_closed':True}])
            self.assertEqual(len(attempts),2)
            self.assertIs(error,first)


if __name__ == '__main__': unittest.main()
