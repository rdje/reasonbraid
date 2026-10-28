//! Original Node call/config and held local worker sources before process launch.
use std::io;

use super::{refused, source::WorkerFiles, ControlChannel, HostCallControl, HostFixtureConfig};
use crate::node::host_admission::guest_control::SourceFixtureBinding;
use crate::HostCallHold;

/// Non-clone/non-serialized launch preparation, not a process or provider permit.
/// Host source/OS administrators remain trusted. Drop retains conservative holds.
#[must_use = "retain original fixture preparation custody until resolved"]
pub struct PreparedHostFixture<'turn> {
    pub(in crate::node::host_admission) control: HostCallControl<'turn>,
    pub(in crate::node::host_admission) config: HostFixtureConfig,
    pub(in crate::node::host_admission) files: WorkerFiles,
    pub(in crate::node::host_admission) source: Option<SourceFixtureBinding<'turn>>,
}
impl std::fmt::Debug for PreparedHostFixture<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedHostFixture { private original-call sources }")
    }
}
impl PreparedHostFixture<'_> {
    pub fn hold(&self) -> &HostCallHold {
        self.control.hold()
    }
    pub fn config(&self) -> &HostFixtureConfig {
        &self.config
    }
    /// Revalidate original source/work names and descriptors. This renews no
    /// policy/admission and authenticates no process, import graph or runtime.
    pub fn check(&self) -> io::Result<()> {
        self.control.fixture_preparation_state(&self.config)?;
        self.files.check()?;
        if let Some(source) = &self.source {
            source.check_prepared(&self.control)?;
        }
        Ok(())
    }
}

/// Failed read-only setup retains the exact original controller. It supplies no
/// refund or automatic permission to retry startup/spend under stale admission.
#[derive(Debug)]
pub struct HostFixturePrepareError<'turn> {
    error: io::Error,
    control: Box<HostCallControl<'turn>>,
}
impl<'turn> HostFixturePrepareError<'turn> {
    pub fn into_parts(self) -> (io::Error, HostCallControl<'turn>) {
        (self.error, *self.control)
    }
}
impl std::fmt::Display for HostFixturePrepareError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixture source preparation refused: {}", self.error)
    }
}
impl std::error::Error for HostFixturePrepareError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
impl<'turn> HostCallControl<'turn> {
    /// Consume untouched original control into read-only fixed source/private
    /// work custody. No profile/key read, file write, child or model starts.
    pub fn prepare_fixture(
        mut self,
        config: HostFixtureConfig,
    ) -> Result<PreparedHostFixture<'turn>, HostFixturePrepareError<'turn>> {
        let result = (|| {
            self.fixture_preparation_state(&config)?;
            if self.worker.is_none()
                || !matches!(self.controller.as_ref(), Some(ControlChannel::Legacy(_)))
            {
                return Err(refused("untouched original managed fixture pair required"));
            }
            let files = WorkerFiles::open(config.work())?;
            // Neither original endpoint has been exposed or used. Only this
            // private Node creator may select pipes before managed handoff.
            // Failure retains the original pair/call; no supplied replacement.
            let pipes = ControlChannel::pipes()?;
            self.controller = Some(pipes);
            self.worker.take();
            Ok(files)
        })();
        match result {
            Ok(files) => Ok(PreparedHostFixture {
                control: self,
                config,
                files,
                source: None,
            }),
            Err(error) => Err(HostFixturePrepareError {
                error,
                control: Box::new(self),
            }),
        }
    }
    pub(super) fn fixture_preparation_state(&self, config: &HostFixtureConfig) -> io::Result<()> {
        if !self.has_worker_endpoint() || self.controller.is_none() || self.offered || self.received
        {
            return Err(refused("untouched original worker controller required"));
        }
        config.check_hold(self.hold())
    }
}
