//! Original completion collection without renewing spending permission.
use std::io;
use std::time::Instant;

use super::super::{completion::read_completion, refused, HostFixtureCompletion};
use super::HostFixtureWorker;

impl HostFixtureWorker<'_> {
    /// Collect one completion from this original fixed worker after its own
    /// marker/grant. Source/work/interpreter are checked before and after.
    /// Receipt collection may outlive admission; it starts no new work. Failure
    /// or duplicate closes transport and retains conservative original custody.
    /// This blocking read belongs on the same blocking turn thread as the owner.
    pub fn receive_completion(&mut self, deadline: Instant) -> io::Result<&HostFixtureCompletion> {
        let prior = self.completion_attempted;
        self.completion_attempted = true;
        let result = (|| {
            if prior
                || !self.grant_attempted
                || self.dispatch_fact().is_none()
                || self.child.is_none()
                || self.wait_lost
                || self.ready.is_none()
            {
                return Err(refused("original granted worker completion required"));
            }
            self.files.check()?;
            if let Some(source) = &self.source {
                source.check_custody(&self.control)?;
            }
            let program = self
                .program
                .as_ref()
                .ok_or_else(|| refused("held interpreter missing"))?;
            program.check()?;
            let scope = self.hold().scope_id.clone();
            let call = self.hold().call_id.clone();
            let stream = self
                .control
                .controller
                .as_mut()
                .ok_or_else(|| refused("closed original control"))?;
            let completion = read_completion(stream, &scope, &call, deadline)?;
            self.files.check()?;
            program.check()?;
            if let Some(source) = &self.source {
                source.check_custody(&self.control)?;
            }
            Ok(completion)
        })();
        match result {
            Ok(completion) => Ok(self.completion.insert(completion)),
            Err(error) => {
                self.control.close_channel();
                Err(error)
            }
        }
    }
}
