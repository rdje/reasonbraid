//! Verified original joined execution into frozen host finishing, no SDK proof.
use super::*;

/// Refusal keeps actual original recovery custody and bounded answer data.
/// Neither variant constructs a successful task completion or another root.
#[derive(Debug)]
pub enum GuestSystemTaskFinishError {
    Unverified(Box<GuestSystemTaskSerialResult>),
    Finisher {
        error: crate::HostTurnFinishError,
        run: Box<crate::GuestTaskRun>,
        answer: crate::GuestTaskAnswer,
    },
}
impl std::fmt::Display for GuestSystemTaskFinishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unverified(_) => f.write_str("original joined system task completion unverified"),
            Self::Finisher { error, .. } => error.fmt(f),
        }
    }
}
impl std::error::Error for GuestSystemTaskFinishError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unverified(_) => None,
            Self::Finisher { error, .. } => Some(error),
        }
    }
}

impl GuestSystemTaskSerialResult {
    // Borrow only the privately produced joined result; no public scalar permit.
    // SDK completion and host finishing consume the same original predicates.
    pub(crate) fn completed_original_task(&self) -> bool {
        self.errors.is_empty()
            && self.known_sources > 0
            && self.answer.is_some()
            && matches!(&self.custody, GuestSystemTaskSerialCustody::Stopped(stopped)
                if stopped.was_started()
                && stopped.task_run() == Some(&self.run)
                && stopped.task_answer() == self.answer.as_ref()
                && stopped.execution_grant_published()
                && stopped.exit_status().is_some_and(|status| status.success())
                && stopped.readiness().is_some_and(|ready| ready.scope_id() == stopped.scope().scope_id)
                && stopped.execution_observation().is_some_and(|observed|
                    observed.scope_id() == stopped.scope().scope_id
                    && observed.sequence() == self.known_sources as u64
                    && observed.child_outcome() == "completed"
                    && observed.child_exit() == 0
                    && observed.direct_child_reaped()
                    && observed.group_signals_confirmed()
                    && observed.output_complete()
                    && observed.input_reverified()
                    && observed.original_deadline_applied()
                    && observed.broker_response_delivered()))
    }

    /// Consume actual original joined custody to select a known execution result.
    /// Private result constructors and the owning execution's consumed native
    /// join provide provenance; copied answer/lifecycle/SDK data cannot call this
    /// path without that owner. First errors and uncertainty always refuse.
    ///
    /// The goal is execution of the original work returning bounded opaque
    /// content, not semantic truth. No deadline/admission is renewed. This only
    /// freezes the original finisher; terminal SQL and local settlement remain
    /// explicit and retain their own original task/recovery checks.
    pub fn prepare_finish(self) -> Result<crate::FinishingHostTurn, GuestSystemTaskFinishError> {
        if !self.completed_original_task() {
            return Err(GuestSystemTaskFinishError::Unverified(Box::new(self)));
        }
        let Self {
            custody,
            run,
            answer,
            ..
        } = self;
        let GuestSystemTaskSerialCustody::Stopped(stopped) = custody else {
            unreachable!("actual original stopped custody checked without await")
        };
        let answer = answer.expect("complete original task answer checked");
        let content = std::str::from_utf8(answer.bytes())
            .expect("complete task answer UTF-8")
            .to_owned();
        (*stopped)
            .into_turn()
            .prepare_finish(crate::HostTurnOutcome::Completed { content })
            .map_err(|error| GuestSystemTaskFinishError::Finisher {
                error,
                run: Box::new(run),
                answer,
            })
    }
}
