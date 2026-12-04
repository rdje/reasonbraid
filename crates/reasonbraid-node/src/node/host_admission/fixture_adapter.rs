//! Retained original host-start custody for the compiled fixture supervisor.
use std::io;

use reasonbraid_adapter::RunRequest;
use reasonbraid_core::UtcTimestamp;

use super::{ActiveHostTurn, PreparedHostTurn};
use crate::{GuestFixtureRun, HostBudgetError, HostBudgetScope};

/// Observation of the original attachment, never an execution permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestFixturePhase {
    Prepared,
    /// Start was claimed. An interrupted future leaves this state unresolved.
    Starting,
    Active,
    StartFailed,
}

/// Original preparation remains owned outside the awaited start future.
/// No Clone/serde or constructor from a scope can fabricate this attachment.
#[must_use = "retain original attachment through start and explicit recovery"]
pub struct GuestFixtureAttachment {
    prepared: Option<PreparedHostTurn>,
    active: Option<ActiveHostTurn>,
    run: GuestFixtureRun,
    phase: GuestFixturePhase,
    started: Option<tokio::time::Instant>,
    start_error: Option<HostBudgetError>,
}

impl std::fmt::Debug for GuestFixtureAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestFixtureAttachment")
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}

/// A pre-start refusal retains the exact original prepared owner.
#[derive(Debug)]
pub struct GuestFixtureAttachError {
    error: io::Error,
    prepared: Box<PreparedHostTurn>,
}

impl GuestFixtureAttachError {
    pub fn into_parts(self) -> (io::Error, PreparedHostTurn) {
        (self.error, *self.prepared)
    }
}
impl std::fmt::Display for GuestFixtureAttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "guest fixture attachment refused: {}", self.error)
    }
}
impl std::error::Error for GuestFixtureAttachError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl GuestFixtureAttachment {
    pub(crate) fn new(
        prepared: PreparedHostTurn,
        request: &RunRequest,
        operation_id: &str,
    ) -> Result<Self, GuestFixtureAttachError> {
        let validated = (|| {
            let run = GuestFixtureRun::try_from(request)?;
            if run.deadline() != UtcTimestamp::from(prepared.scope.deadline)
                || prepared
                    .scope
                    .binding
                    .get("operation_id")
                    .and_then(|v| v.as_str())
                    != Some(operation_id)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "guest fixture request differs from original host binding",
                ));
            }
            Ok(run)
        })();
        match validated {
            Ok(run) => Ok(Self {
                prepared: Some(prepared),
                active: None,
                run,
                phase: GuestFixturePhase::Prepared,
                started: None,
                start_error: None,
            }),
            Err(error) => Err(GuestFixtureAttachError {
                error,
                prepared: Box::new(prepared),
            }),
        }
    }

    pub fn phase(&self) -> GuestFixturePhase {
        self.phase
    }
    pub fn run(&self) -> &GuestFixtureRun {
        &self.run
    }
    pub fn prepared_turn(&self) -> Option<&PreparedHostTurn> {
        self.prepared.as_ref()
    }
    pub fn active_turn(&self) -> Option<&ActiveHostTurn> {
        self.active.as_ref()
    }
    pub fn scope(&self) -> &HostBudgetScope {
        if let Some(prepared) = &self.prepared {
            prepared.scope()
        } else {
            self.active
                .as_ref()
                .expect("attachment retains its original turn")
                .scope()
        }
    }
    /// First consumed start error, including ambiguous journal commit errors.
    /// No error is manufactured for a canceled, unresolved start future.
    pub fn start_error(&self) -> Option<&HostBudgetError> {
        self.start_error.as_ref()
    }

    /// Original whole start elapsed data, including an interrupted admission.
    /// This cannot establish a known outcome or final accounting duration.
    pub fn start_elapsed(&self) -> Option<std::time::Duration> {
        self.started.map(|started| started.elapsed())
    }

    /// Claim start once before I/O, using the existing fresh bound transaction.
    /// Cancellation retains preparation in Starting; calling again does no I/O.
    /// Success transfers the same fields/clock into Active without any new hold.
    /// This launches no guest/source and proves no provider acknowledgement.
    pub async fn begin(&mut self) -> GuestFixturePhase {
        if self.phase != GuestFixturePhase::Prepared {
            return self.phase;
        }
        self.phase = GuestFixturePhase::Starting;
        self.started = Some(tokio::time::Instant::now());
        let result = self
            .prepared
            .as_ref()
            .expect("prepared attachment retains its original turn")
            .start_bound()
            .await;
        match result {
            Ok(()) => {
                let prepared = self.prepared.take().expect("original start owner retained");
                self.active = Some(
                    prepared.into_active(self.started.expect("original start clock retained")),
                );
                self.phase = GuestFixturePhase::Active;
            }
            Err(error) => {
                self.start_error = Some(error);
                self.phase = GuestFixturePhase::StartFailed;
            }
        }
        self.phase
    }

    /// Move the original active owner only after a consumed successful start.
    /// Refusal returns this entire attachment, including unresolved custody.
    pub fn into_active(mut self) -> Result<ActiveHostTurn, Box<Self>> {
        match self.active.take() {
            Some(active) => Ok(active),
            None => Err(Box::new(self)),
        }
    }
}
