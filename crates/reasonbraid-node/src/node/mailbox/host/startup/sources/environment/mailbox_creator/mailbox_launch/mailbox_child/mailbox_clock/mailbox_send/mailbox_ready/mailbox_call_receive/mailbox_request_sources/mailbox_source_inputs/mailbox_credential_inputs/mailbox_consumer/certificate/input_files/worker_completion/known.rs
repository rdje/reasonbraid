//! Known ordered result from all original accepted sources, then root joins.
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
    /// unknown is replayed unchanged. Before a first known choice this entry
    /// requires exactly one retained Call; use record_mailbox_host_known_calls
    /// for the complete ordered registry. Local accounting commits with the
    /// report; no server settlement, reply or input ACK follows.
    pub async fn record_mailbox_host_known(
        &self,
        consumer: &PreparedMailboxHostConsumer,
    ) -> Result<MailboxSavedReport, MailboxHostError> {
        self.record_mailbox_host_known_calls(&[consumer]).await
    }
    /// Aggregate one to eight actual original consumers in received order.
    /// Every accepted source and allocation must be present exactly once. The
    /// last consumer supplies current worker/root authority; earlier accepted
    /// work supplies no renewed source-use permission after its original cut.
    /// No supplied usage, outcome, IDs, count, source or replacement cut is used.
    /// First terminal choice, native root joins and atomic accounting retain the
    /// single-consumer entry's retry semantics, including a prior unknown.
    pub async fn record_mailbox_host_known_calls(
        &self,
        consumers: &[&PreparedMailboxHostConsumer],
    ) -> Result<MailboxSavedReport, MailboxHostError> {
        if !(1..=8).contains(&consumers.len()) {
            return Err(MailboxHostError::CallConflict);
        }
        let consumer = consumers.last().expect("bounded nonempty actual consumers");
        let received = &consumer.credential.inputs.request.received;
        let child = &received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let host = startup.attachment();
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        for actual in consumers {
            let prior = &actual.credential.inputs.request.received;
            let prior_child = &prior.ready.input.clock.child;
            let prior_startup = &prior_child.launch.channel.environment.sources.startup;
            if !prior.ready.is_same_ready(&received.ready)
                || !prior.ready.input.is_same_input(&received.ready.input)
                || !Arc::ptr_eq(
                    &prior.ready.input.clock.slot,
                    &received.ready.input.clock.slot,
                )
                || !Arc::ptr_eq(&prior_child.slot, &child.slot)
                || !Arc::ptr_eq(&prior_startup.startup, &startup.startup)
                || !Arc::ptr_eq(&prior_startup.host, &startup.host)
            {
                return Err(MailboxHostError::ForeignOriginal);
            }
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
            if calls.len() != consumers.len()
                || read_calls.len() != consumers.len()
                || calls.values().any(|call| {
                    consumers
                        .iter()
                        .filter(|actual| actual.credential.inputs.slot.budget.is_same_call(call))
                        .count()
                        != 1
                })
                || consumers.iter().enumerate().any(|(index, actual)| {
                    let call = &actual.credential.inputs.request.received;
                    call.sequence != index as u64 + 1
                        || !Arc::ptr_eq(&read_calls[index], &call.slot)
                })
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
            let mut usage = UsageTotals::default();
            for actual in consumers {
                usage.add(actual.accepted_source_completion()?.usage())?;
            }
            let usage = usage.finish()?;
            // Historical source checks may acquire their original mutexes.
            // Recheck the actual final/current boundary after the whole fold;
            // earlier accepted work grants no extension of the last/root cut.
            consumer.check_worker_resources(inputs, worker)?;
            consumer.check_worker_report()?;
            startup.startup.check_source_and_cut(c)?;
            super::super::super::super::super::super::super::super::open(&child.slot)?;
            state.host_terminal = Some(terminal::Intent::known(MailboxReport {
                command_id: c.hold.command_id,
                attempt_id: c.hold.attempt_id,
                outcome,
                usage: Some(usage),
            }));
            // The actual startup retains every evidence slot/job; the intent
            // adds no Host/Node strong backreference or replacement owner.
            c.closing.store(true, Ordering::Release);
            *phase = MailboxHostLocalPhase::TerminalClaimed;
        }
        terminal::persist(self, &host, &mut state).await
    }
}

// Arithmetic only. It cannot supply the private source/worker/root proof above.
#[derive(Default)]
struct UsageTotals {
    calls: u64,
    input: u64,
    output: u64,
    input_unknown: bool,
    output_unknown: bool,
}
impl UsageTotals {
    fn add(
        &mut self,
        (calls, input, output): (u64, Option<u64>, Option<u64>),
    ) -> Result<(), MailboxHostError> {
        let overflow = || MailboxHostError::SourceCompletionRefused;
        self.calls = self.calls.checked_add(calls).ok_or_else(overflow)?;
        if let Some(value) = input {
            self.input = self.input.checked_add(value).ok_or_else(overflow)?;
        } else {
            self.input_unknown = true;
        }
        if let Some(value) = output {
            self.output = self.output.checked_add(value).ok_or_else(overflow)?;
        } else {
            self.output_unknown = true;
        }
        Ok(())
    }
    fn finish(self) -> Result<MailboxUsage, MailboxHostError> {
        if self.calls == 0 {
            return Err(MailboxHostError::SourceCompletionRefused);
        }
        Ok(MailboxUsage {
            calls: Some(self.calls),
            input_tokens: (!self.input_unknown).then_some(self.input),
            output_tokens: (!self.output_unknown).then_some(self.output),
            wall_clock_seconds: None,
        })
    }
}

#[test]
fn mailbox_ordered_usage_preserves_unknowns_and_checks_every_subtotal() {
    for (rows, expected) in [
        (
            vec![(1, Some(2), Some(3)), (1, Some(5), Some(7))],
            (2, Some(7), Some(10)),
        ),
        (
            vec![(1, None, Some(0)), (1, Some(10), None)],
            (2, None, None),
        ),
        (vec![(1, Some(0), Some(0))], (1, Some(0), Some(0))),
    ] {
        let mut total = UsageTotals::default();
        for row in rows {
            total.add(row).unwrap();
        }
        let usage = total.finish().unwrap();
        assert_eq!(
            (
                usage.calls.unwrap(),
                usage.input_tokens,
                usage.output_tokens
            ),
            expected
        );
        assert_eq!(usage.wall_clock_seconds, None);
    }
    for rows in [
        [
            (1, None, None),
            (1, Some(u64::MAX), None),
            (1, Some(1), None),
        ],
        [
            (1, None, None),
            (1, None, Some(u64::MAX)),
            (1, None, Some(1)),
        ],
        [(1, None, None), (u64::MAX, None, None), (1, None, None)],
    ] {
        let mut total = UsageTotals::default();
        assert!(rows.into_iter().try_for_each(|row| total.add(row)).is_err());
    }
    assert!(UsageTotals::default().finish().is_err());
}
