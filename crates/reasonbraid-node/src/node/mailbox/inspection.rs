//! Body-free observation DATA, separate from actual original/producer custody.
use super::{preparation::Binding, Node};
use crate::{MailboxAttemptSnapshot, MailboxBudgetError, MailboxJournalError};
use reasonbraid_core::{MailboxCommandId, ProviderAttemptState, RequestId};

/// As-of facts from the existing live slot. None of these is current eligibility,
/// a producer owner or authority to release resources. Closing is unconfirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxLiveStage {
    Retained,
    AttemptChosen,
    AttemptRecorded,
    Closing,
    ClosedLocally,
    HostAttached,
    HostTerminalPending,
    HostOutcomeUnknown,
    HostCompleted,
    HostClosedBeforeDispatch,
}

/// Checked body-free historical DATA, including expiry and possible dispatch.
/// A Prepared row in a reopened Node supplies no live stage or replacement owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxOriginalHistory {
    Unrecorded,
    Command {
        request_id: RequestId,
        attempt: Option<Box<MailboxAttemptSnapshot>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxOriginalObservation {
    pub live: Option<MailboxLiveStage>,
    pub history: MailboxOriginalHistory,
}

pub enum MailboxInspectionError {
    History,
    Journal(Box<MailboxJournalError>),
    Budget(Box<MailboxBudgetError>),
}
impl From<MailboxJournalError> for MailboxInspectionError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxBudgetError> for MailboxInspectionError {
    fn from(error: MailboxBudgetError) -> Self {
        Self::Budget(Box::new(error))
    }
}
impl std::fmt::Display for MailboxInspectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::History => "mailbox live original and checked history conflict",
            Self::Journal(_) => "mailbox original inspection history did not verify",
            Self::Budget(_) => "mailbox original inspection hold did not verify",
        })
    }
}
impl std::fmt::Debug for MailboxInspectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxInspectionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(&**error),
            Self::Budget(error) => Some(&**error),
            _ => None,
        }
    }
}

impl Node {
    /// Read-only local observation; never registers an original, classifies a
    /// recovery transition, sends transport or starts/retries a producer. Waits
    /// for any consumer of the same live preparation/closing slot to yield it.
    pub async fn inspect_mailbox_original(
        &self,
        command: MailboxCommandId,
    ) -> Result<MailboxOriginalObservation, MailboxInspectionError> {
        let retained = self.pending_mailbox_original(command);
        let state = match &retained {
            Some(original) => Some(original.original.preparation.lock().await),
            None => None,
        };
        let read = self.journal.read_mailbox_recovery(command).await?;
        if let (Some(original), Some(row)) = (&retained, &read) {
            if row.request_id != original.request_id() || row.command != *original.data().command()
            {
                return Err(MailboxInspectionError::History);
            }
        }
        let live = if let Some(state) = state {
            let attempt = read.as_ref().and_then(|row| row.attempt.as_ref());
            let stage = match state.binding {
                Binding::Unchosen => MailboxLiveStage::Retained,
                Binding::Chosen(id) | Binding::Recorded(id) => {
                    if attempt.is_some_and(|attempt| attempt.attempt_id != id)
                        || (matches!(state.binding, Binding::Recorded(_)) && attempt.is_none())
                    {
                        return Err(MailboxInspectionError::History);
                    }
                    if matches!(state.binding, Binding::Recorded(_)) {
                        MailboxLiveStage::AttemptRecorded
                    } else {
                        MailboxLiveStage::AttemptChosen
                    }
                }
            };
            if let Some(expected) = &state.hold {
                let hold = self
                    .journal
                    .mailbox_local_hold(command)
                    .await?
                    .ok_or(MailboxInspectionError::History)?;
                if hold != *expected {
                    return Err(MailboxInspectionError::History);
                }
            }
            Some(if let Some(intent) = &state.closure {
                if intent.is_recorded() {
                    let saved = read
                        .as_ref()
                        .and_then(|row| row.report.as_ref())
                        .ok_or(MailboxInspectionError::History)?;
                    if !intent.matches_saved(saved)
                        || !attempt.is_some_and(|attempt| {
                            attempt.status == ProviderAttemptState::FailedBeforeDispatch
                        })
                    {
                        return Err(MailboxInspectionError::History);
                    }
                    MailboxLiveStage::ClosedLocally
                } else {
                    // Even a committed terminal row cannot promote the private
                    // closing intent before the original writer confirms it.
                    MailboxLiveStage::Closing
                }
            } else if let Some(intent) = &state.host_terminal {
                if intent.is_recorded() {
                    let saved = read
                        .as_ref()
                        .and_then(|row| row.report.as_ref())
                        .ok_or(MailboxInspectionError::History)?;
                    if !intent.matches_saved(saved)
                        || !attempt.is_some_and(|attempt| {
                            attempt.status
                                == if intent.is_unknown() {
                                    ProviderAttemptState::OutcomeUnknown
                                } else if intent.is_unused() {
                                    ProviderAttemptState::FailedBeforeDispatch
                                } else {
                                    ProviderAttemptState::Completed
                                }
                        })
                    {
                        return Err(MailboxInspectionError::History);
                    }
                    if intent.is_unknown() {
                        MailboxLiveStage::HostOutcomeUnknown
                    } else if intent.is_unused() {
                        MailboxLiveStage::HostClosedBeforeDispatch
                    } else {
                        MailboxLiveStage::HostCompleted
                    }
                } else {
                    MailboxLiveStage::HostTerminalPending
                }
            } else if state.host.is_some() {
                MailboxLiveStage::HostAttached
            } else {
                stage
            })
        } else {
            None
        };
        let history = match read {
            None => MailboxOriginalHistory::Unrecorded,
            Some(row) => MailboxOriginalHistory::Command {
                request_id: row.request_id,
                attempt: row.attempt.map(Box::new),
            },
        };
        Ok(MailboxOriginalObservation { live, history })
    }
}
