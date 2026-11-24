//! Original fixed system producer/control with checked Node marker and grant.
use super::*;
use crate::node::host_admission::control::{receive_source_clock, WorkerProgram, MAX_WAIT};
use std::net::Shutdown;

mod completion;
pub use completion::GuestSystemSourceCompletion;
mod dispatch;
mod grant;
mod launch;
mod ready;
pub use ready::GuestSystemSourceReady;
mod resolution;
mod retirement;

/// Actual original preparation/hold and fixed child until direct cleanup. No
/// caller process/FD/command, fixture conversion, Clone or serde constructs it.
#[must_use = "finish original system source child before releasing its input"]
pub struct GuestSystemSourceWorker<'worker> {
    prepared: Option<PreparedGuestSystemSource<'worker>>,
    channel: Option<ControlChannel>,
    program: Option<WorkerProgram>,
    command: Option<Command>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    started: bool,
    launch_refused: bool,
    launch_driven: bool,
    dispatch_attempted: bool,
    grant_attempted: bool,
    grant_write_started: bool,
    grant_published: bool,
    completion_attempted: bool,
    completion: Option<GuestSystemSourceCompletion>,
    retirement_attempted: bool,
    retired: bool,
    wait_lost: bool,
    close_error: Option<io::Error>,
    ready_cut: Instant,
    ready_attempted: bool,
    ready: Option<GuestSystemSourceReady>,
}
impl std::fmt::Debug for GuestSystemSourceWorker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemSourceWorker { private original source child }")
    }
}

#[derive(Debug)]
pub struct GuestSystemSourceProcessError<'worker> {
    error: io::Error,
    owner: Box<GuestSystemSourceWorker<'worker>>,
}
impl<'worker> GuestSystemSourceProcessError<'worker> {
    pub fn source_retired(&self) -> bool {
        self.owner.retired
    }
    pub fn completion(&self) -> Option<&GuestSystemSourceCompletion> {
        self.owner.completion()
    }
    pub fn grant_write_started(&self) -> bool {
        self.owner.grant_write_started
    }
    pub fn grant_published(&self) -> bool {
        self.owner.grant_published
    }
    pub fn into_parts(self) -> (io::Error, GuestSystemSourceWorker<'worker>) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for GuestSystemSourceProcessError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original system source process refused: {}", self.error)
    }
}
impl std::error::Error for GuestSystemSourceProcessError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Joined direct-child custody; status/readiness supplies no unused/usage/refund
/// or source-consumed proof. Original call hold remains conservative.
#[must_use = "retain original stopped system source through resolution"]
pub struct StoppedGuestSystemSource<'worker> {
    owner: GuestSystemSourceWorker<'worker>,
    resolution: Option<Box<resolution::FrozenResolution>>,
    resolved: Option<HostCallFact>,
}
impl std::fmt::Debug for StoppedGuestSystemSource<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoppedGuestSystemSource { private original source custody }")
    }
}
impl<'worker> StoppedGuestSystemSource<'worker> {
    /// Actual cleanup observation only, never a source-consumed/next-call proof.
    pub fn source_retired(&self) -> bool {
        self.owner.retired
    }
    pub fn completion(&self) -> Option<&GuestSystemSourceCompletion> {
        self.owner.completion()
    }
    pub fn hold(&self) -> &HostCallHold {
        self.owner.hold()
    }
    pub fn was_started(&self) -> bool {
        self.owner.started
    }
    pub fn exit_status(&self) -> Option<ExitStatus> {
        self.owner.status
    }
    pub fn readiness(&self) -> Option<&GuestSystemSourceReady> {
        self.owner.ready.as_ref()
    }
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        self.owner.dispatch_fact()
    }
    pub fn grant_write_started(&self) -> bool {
        self.owner.grant_write_started
    }
    pub fn grant_published(&self) -> bool {
        self.owner.grant_published
    }
    /// Return exact original input/call custody after direct cleanup. Moved
    /// endpoints and spent preparation/launch/marker claims never permit retry.
    pub fn into_input(mut self) -> GuestSystemProducerInput<'worker> {
        self.owner
            .prepared
            .take()
            .expect("original preparation retained through cleanup")
            .into_input()
    }
}

impl<'worker> GuestSystemSourceWorker<'worker> {
    pub fn retirement_attempted(&self) -> bool {
        self.retirement_attempted
    }
    pub fn completion(&self) -> Option<&GuestSystemSourceCompletion> {
        self.completion.as_ref()
    }
    pub fn completion_attempted(&self) -> bool {
        self.completion_attempted
    }
    fn prepared(&self) -> &PreparedGuestSystemSource<'worker> {
        self.prepared
            .as_ref()
            .expect("original system preparation retained")
    }
    pub fn hold(&self) -> &HostCallHold {
        self.prepared().hold()
    }
    pub fn readiness(&self) -> Option<&GuestSystemSourceReady> {
        self.ready.as_ref()
    }
    pub fn dispatch_attempted(&self) -> bool {
        self.dispatch_attempted
    }
    /// DATA only; no provider grant or proof of unused work follows.
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        self.prepared().input.dispatch_fact()
    }
    pub fn grant_attempted(&self) -> bool {
        self.grant_attempted
    }
    pub fn grant_write_started(&self) -> bool {
        self.grant_write_started
    }
    pub fn grant_published(&self) -> bool {
        self.grant_published
    }

    fn check_live(&self) -> io::Result<()> {
        launch::check_live(self.prepared(), self.program.as_ref().ok_or_else(refused)?)
    }

    fn close_source(&mut self) {
        if let Some(channel) = self.channel.as_ref() {
            if let Err(error) = channel.shutdown(Shutdown::Both) {
                self.close_error = Some(match self.close_error.take() {
                    Some(primary) => crate::node::host_admission::data_control::with_cleanup(
                        primary,
                        Some(error),
                    ),
                    None => error,
                });
            }
        }
    }

    fn close(&mut self) {
        self.close_source();
        if let Some(p) = self.prepared.as_ref() {
            p.input.worker.close_channel();
        }
    }

    pub fn finish(
        mut self,
    ) -> Result<StoppedGuestSystemSource<'worker>, GuestSystemSourceProcessError<'worker>> {
        match self.stop_and_wait() {
            Ok(()) => Ok(StoppedGuestSystemSource {
                owner: self,
                resolution: None,
                resolved: None,
            }),
            Err(error) => Err(GuestSystemSourceProcessError {
                error,
                owner: Box::new(self),
            }),
        }
    }

    fn stop_and_wait(&mut self) -> io::Result<()> {
        self.close();
        self.wait_for_source()
    }

    // Shared exact wait/resource cleanup. Caller first closes the intended
    // original control(s); this helper never chooses guest continuation.
    fn wait_for_source(&mut self) -> io::Result<()> {
        if self.wait_lost {
            return Err(refused());
        }
        if let Some(child) = self.child.as_mut() {
            loop {
                match child.wait() {
                    Ok(status) => {
                        self.status = Some(status);
                        self.child = None;
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        self.wait_lost = true;
                        return Err(crate::node::host_admission::data_control::with_cleanup(
                            error,
                            self.close_error.take(),
                        ));
                    }
                }
            }
        }
        self.command.take();
        self.channel.take();
        self.close_error.take().map_or(Ok(()), Err)
    }
}
impl Drop for GuestSystemSourceWorker<'_> {
    fn drop(&mut self) {
        if !self.retired {
            let _ = self.stop_and_wait();
        }
    }
}

// Retain original owners elsewhere while their disjoint controls are borrowed
// across an await. Marker and grant paths share this exact cancellation guard.
struct SourceControlAttempt<'owner> {
    worker: &'owner HostGuestWorker,
    channel: &'owner ControlChannel,
    close_error: &'owner mut Option<io::Error>,
    armed: bool,
}
impl Drop for SourceControlAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            if let Err(error) = self.channel.shutdown(Shutdown::Both) {
                *self.close_error = Some(match self.close_error.take() {
                    Some(primary) => crate::node::host_admission::data_control::with_cleanup(
                        primary,
                        Some(error),
                    ),
                    None => error,
                });
            }
            self.worker.close_channel();
        }
    }
}
