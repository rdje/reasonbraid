"""Original no-argument synchronous VM bridge; no Node or source-use proof."""
import threading

from harness_mailbox_execution import MailboxVmResult
from harness_mailbox_vm import MailboxVmPreparation
import harness_private_store as store


class MailboxProducerExecutionPending(RuntimeError):
    """Keep actual startup and outer files until the invoking scope returns."""
    def __init__(self, owner):
        super().__init__('original mailbox VM invocation retains source scopes')
        self.owner = owner
        self.startup = owner._startup

    def finish_cleanup(self):
        # Cleanup only. No new execution, observer, deadline or file owner.
        self.owner.close()


def _prepared_vm(sources):
    """Check actual original preparation; return no reusable permission."""
    state, startup = sources._state, sources._startup
    with state.lock:
        sources.check_preparation()
        with startup._lock:
            startup._guard()
            if (startup._sources is not state or not startup._clock_sent
                    or not startup._ready_sent or startup.execution_data is None
                    or not state.work_prepared or type(state.vm) is not MailboxVmPreparation):
                raise store.Refused('original mailbox received execution and prepared VM required')
        return state.vm, state.offer.host_control_port


def _execute(sources):
    from harness_mailbox_sources import MailboxProfileSources
    if type(sources) is not MailboxProfileSources:
        raise store.Refused('actual original mailbox profile sources required')
    state, startup = sources._state, sources._startup
    with state.lock:
        job = state.execution_job
        if job is None and state.first_call is not None:
            raise store.Refused('original first-Call controller owns its VM invocation')
        if job is not None and (job.thread is not threading.current_thread() or not job.entered.is_set()):
            raise store.Refused('original mailbox VM job owns its fixed invocation')
        if state.execution_attempted:
            raise store.Refused('original mailbox producer execution already claimed')
        state.execution_attempted = True
        state.execution_active = threading.current_thread()  # Before checks/query/I/O.
    try:
        actual, port = _prepared_vm(sources)
        # No source/root lock spans native runtime waits. This exact VM owns
        # actual Child/pending cleanup and retains boot/work through its return.
        result = actual.execute(port)
        if type(result) is not MailboxVmResult:
            raise store.Refused('actual original mailbox VM observations required')
        with state.lock:
            state.execution_result = result  # DATA may arrive after cut/stop.
        return result
    except BaseException as error:
        with state.lock:
            if state.primary is None:
                state.primary = error
            state.stop.set()  # Publish the cause before canceling another reader.
        raise
    finally:
        with state.lock:
            state.execution_active = None
