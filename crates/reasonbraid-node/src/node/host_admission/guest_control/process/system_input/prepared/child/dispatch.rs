//! Original system marker only; no grant byte or provider operation.
use super::*;

struct MarkerAttempt<'owner> {
    worker: &'owner HostGuestWorker,
    channel: &'owner ControlChannel,
    close_error: &'owner mut Option<io::Error>,
    armed: bool,
}
impl Drop for MarkerAttempt<'_> {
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
impl GuestSystemSourceWorker<'_> {
    /// Claim once, then commit only this Ready source's actual Node marker.
    /// Borrowed cancellation retains original process/inputs and uncertain call
    /// custody; it closes both controls. No caller cut/marker/frame enters, and
    /// no grant is sent. Keep this owner through explicit cleanup/recovery.
    pub async fn record_dispatch_checked(&mut self) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.dispatch_attempted, true);
        let result = self.record_dispatch_once(prior).await;
        if result.is_err() {
            self.close();
        }
        result
    }

    async fn record_dispatch_once(&mut self, prior: bool) -> io::Result<()> {
        if prior || self.ready.is_none() || self.child.is_none() || self.wait_lost {
            return Err(refused());
        }
        self.check_live()?;
        let p = self.prepared.as_mut().ok_or_else(refused)?;
        let worker = p.input.worker;
        let program = self.program.as_ref().ok_or_else(refused)?;
        let channel = self.channel.as_ref().ok_or_else(refused)?;
        let mut attempt = MarkerAttempt {
            worker,
            channel,
            close_error: &mut self.close_error,
            armed: true,
        };
        // Retain exactly the original absolute source cut. The context guard
        // also observes the original Task context; neither wait renews time.
        tokio::time::timeout_at(
            tokio::time::Instant::from_std(p.deadline),
            worker
                .prepared()
                .control
                .guard_context_wait(p.input.custody.record_dispatch()),
        )
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "original system marker cut expired",
            )
        })??;
        launch::check_live(p, program)?;
        if p.input.dispatch_fact().is_none() {
            return Err(refused());
        }
        attempt.armed = false;
        Ok(())
    }
}
