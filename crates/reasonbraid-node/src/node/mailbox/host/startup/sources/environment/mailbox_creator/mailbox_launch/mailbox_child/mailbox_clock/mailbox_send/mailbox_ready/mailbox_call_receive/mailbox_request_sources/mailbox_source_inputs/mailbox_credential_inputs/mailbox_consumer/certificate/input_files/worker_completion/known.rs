//! Known single-Call result from actual original completion, then root joins.
use super::*;
use crate::node::mailbox::host::{terminal, MailboxHostLocalPhase};
use crate::{GuestMailboxAnswer, MailboxSavedReport};
use reasonbraid_core::{MailboxOutcome, MailboxReport, MailboxUsage};

impl crate::Node {
    /// Freeze this Node's actual accepted single-Call completion and join all
    /// original root work before saving its report. No caller outcome, usage,
    /// receipt or copied DATA can supply completion authority. Counts retain
    /// independent unknowns; after native joins, known dimensions are charged
    /// once and unknown dimensions retain their original amounts. Wall time
    /// remains unmeasured; the completed local concurrency slot is released.
    ///
    /// The first terminal choice survives cancellation and may be persisted on
    /// retry after cleanup/Offline without renewing a grant or cutoff. An earlier
    /// unknown is replayed unchanged. Multiple retained Calls refuse until their
    /// ordered aggregation is implemented. Local accounting commits with the
    /// report; no server settlement, reply or input ACK follows.
    pub async fn record_mailbox_host_known(
        &self,
        consumer: &PreparedMailboxHostConsumer,
    ) -> Result<MailboxSavedReport, MailboxHostError> {
        let received = &consumer.credential.inputs.request.received;
        let child = &received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let host = startup.attachment();
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let c = &startup.host.context;
        let original = c.original.upgrade().ok_or(MailboxHostError::RuntimeGone)?;
        let mut state = original.preparation.lock().await;
        terminal::check_original(&host, &original, &state)?;
        if state.host_terminal.is_none() {
            let mut phase = startup.host.phase.lock().await;
            if *phase != MailboxHostLocalPhase::IntentRecorded {
                return Err(MailboxHostError::History);
            }
            consumer.check_worker_completion().await?;
            // Serialize the final original-local allocation check with closing.
            // This lock follows all checks that themselves read the registry.
            let calls = startup.host.calls.lock().await;
            let node_state = self.state.read().await;
            if *node_state != crate::NodeState::Schedulable {
                return Err(MailboxHostError::NotSchedulable);
            }
            c.check_open()?;
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::WorkerCompletionIncomplete)?;
            let read_calls = received
                .ready
                .slot
                .calls
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            if calls.len() != 1
                || !calls
                    .values()
                    .all(|call| consumer.credential.inputs.slot.budget.is_same_call(call))
                || received.sequence != 1
                || read_calls.len() != 1
                || !Arc::ptr_eq(&read_calls[0], &received.slot)
            {
                return Err(MailboxHostError::CallConflict);
            }
            let inputs = consumer.dispatch_inputs()?;
            let worker = inputs
                .worker
                .get()
                .ok_or(MailboxHostError::WorkerCompletionIncomplete)?;
            // Actual source/Dispatch/key/pin/input guards and native joins are
            // checked again after the last async registry wait. These are the
            // original private slots, never historical answer/usage getters.
            consumer.check_worker_resources(inputs, worker)?;
            consumer.check_worker_report()?;
            startup.startup.check_source_and_cut(c)?;
            super::super::super::super::super::super::super::super::open(&child.slot)?;
            let data = received.check_worker_terminal()?;
            let outcome = match data
                .answer()
                .ok_or(MailboxHostError::WorkerCompletionIncomplete)?
            {
                GuestMailboxAnswer::Answer(body) => MailboxOutcome::Answer { body: body.clone() },
                GuestMailboxAnswer::Nonpublishable(reason) => {
                    MailboxOutcome::Nonpublishable { reason: *reason }
                }
            };
            let usage = consumer
                .jobs
                .process()
                .completed_data()
                .ok_or(MailboxHostError::SourceCompletionIncomplete)?;
            state.host_terminal = Some(terminal::Intent::known(MailboxReport {
                command_id: c.hold.command_id,
                attempt_id: c.hold.attempt_id,
                outcome,
                usage: Some(MailboxUsage {
                    calls: Some(usage.calls()),
                    input_tokens: usage.input_tokens(),
                    output_tokens: usage.output_tokens(),
                    wall_clock_seconds: None,
                }),
            }));
            // The actual startup retains every evidence slot/job; the intent
            // adds no Host/Node strong backreference or replacement owner.
            c.closing.store(true, Ordering::Release);
            *phase = MailboxHostLocalPhase::TerminalClaimed;
        }
        terminal::persist(self, &host, &mut state).await
    }
}
