//! Exact original system grant under fresh locked Node/journal boundaries.
use super::*;

mod frame;

fn check_source(
    p: &PreparedGuestSystemSource<'_>,
    program: &WorkerProgram,
    ready: &GuestSystemSourceReady,
    cut: Instant,
) -> io::Result<()> {
    launch::check_live(p, program)?;
    ready.check(p.input.offer, p.hold())?;
    p.input.worker.prepared().control.check_context()?;
    remaining_ms(cut, Instant::now()).map(|_| ())
}
fn expired() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "original system grant cut expired")
}

impl GuestSystemSourceWorker<'_> {
    /// Publish this original source's exact system grant once. Accepts no caller
    /// frame/Ready/marker/cut. Fresh Node/Task/marker/hold/root-budget locks stay
    /// held through the bounded write. Any error or canceled await closes both
    /// controls with actual process/marker and publication flags retained.
    pub async fn grant_checked(&mut self) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.grant_attempted, true);
        let result = self.grant_once(prior).await;
        if result.is_err() {
            self.close();
        }
        result
    }

    async fn grant_once(&mut self, prior: bool) -> io::Result<()> {
        if prior || self.child.is_none() || self.wait_lost {
            return Err(refused());
        }
        let p = self.prepared.as_ref().ok_or_else(refused)?;
        let ready = self.ready.as_ref().ok_or_else(refused)?;
        let program = self.program.as_ref().ok_or_else(refused)?;
        let channel = self.channel.as_ref().ok_or_else(refused)?;
        let worker = p.input.worker;
        let call = p.input.custody.dispatched()?;
        let cut = p.deadline.min(Instant::now() + MAX_WAIT);
        check_source(p, program, ready, cut)?;
        let frame = frame::dispatch_frame(ready, p.input.offer, p.hold())?;
        let mut attempt = SourceControlAttempt {
            worker,
            channel,
            close_error: &mut self.close_error,
            armed: true,
        };
        let boundary = tokio::time::timeout_at(
            tokio::time::Instant::from_std(cut),
            worker
                .prepared()
                .control
                .guard_context_budget_wait(call.current_boundary()),
        )
        .await
        .map_err(|_| expired())?
        .map_err(io::Error::other)?;
        check_source(p, program, ready, cut)?;
        self.grant_write_started = true;
        channel.write_startup(&frame, cut)?;
        self.grant_published = true;
        check_source(p, program, ready, cut)?;
        // No database state can change between validation and the original
        // write. After publication, commit/postcheck failures are conservative;
        // flags and actual marker survive, never proving unused or retryable.
        tokio::time::timeout_at(
            tokio::time::Instant::from_std(cut),
            worker
                .prepared()
                .control
                .guard_context_wait(async { boundary.finish().await.map_err(io::Error::other) }),
        )
        .await
        .map_err(|_| expired())??;
        tokio::time::timeout_at(
            tokio::time::Instant::from_std(cut),
            worker
                .prepared()
                .control
                .guard_context_wait(async { call.check_current().await.map_err(io::Error::other) }),
        )
        .await
        .map_err(|_| expired())??;
        check_source(p, program, ready, cut)?;
        attempt.armed = false;
        Ok(())
    }
}
