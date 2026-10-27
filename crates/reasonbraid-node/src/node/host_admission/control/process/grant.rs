//! One original grant, only after a fresh durable Node call marker.
use std::io;
use std::time::{Duration, Instant};

use super::super::{offer::write_until, refused, HOST_CONTROL_FRAME_BYTES, MAX_WAIT};
use super::HostFixtureWorker;
use crate::HostCallFact;

impl HostFixtureWorker<'_> {
    /// Whether this owner claimed its one grant attempt, including failures or
    /// a canceled marker future. This is neither usage nor unused-work proof.
    pub fn grant_attempted(&self) -> bool {
        self.grant_attempted
    }
    /// Original committed marker data; absence does not resolve an uncertain
    /// canceled/failed marker. No provider completion or receipt is inferred.
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        self.control.custody.fact()
    }

    /// Commit fresh original admission/Dispatch, then write one exact grant.
    /// Only this fixed worker's owned readiness selects extents. Claim before
    /// checks/await; any failure closes transport with holds/custody retained.
    /// Cancellation during the marker wait leaves the attempt claimed and its
    /// held snapshot unresolved. Caller must finish the retained child. Blocking
    /// writes/cleanup belong on the same blocking turn thread as this owner.
    pub async fn grant(&mut self, deadline: Instant) -> io::Result<()> {
        let prior = self.grant_attempted;
        self.grant_attempted = true;
        let result = self.grant_once(deadline, prior).await;
        if result.is_err() {
            self.control.close_channel();
        }
        result
    }

    fn check_grant(&self, deadline: Instant) -> io::Result<()> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let lifetime = Duration::from_millis(self.config.lifetime_ms());
        if remaining.is_zero()
            || remaining > MAX_WAIT
            || self.launched_at.elapsed().saturating_add(remaining) > lifetime
            || self.ready.is_none()
            || self.child.is_none()
            || self.wait_lost
            || self.control.controller.is_none()
        {
            return Err(refused(
                "original ready worker and finite grant deadline required",
            ));
        }
        self.files.check()?;
        self.program
            .as_ref()
            .ok_or_else(|| refused("held interpreter missing"))?
            .check()?;
        if let Some(source) = &self.source {
            if deadline > source.deadline() {
                return Err(refused("grant exceeds original source cut"));
            }
            source.check_live(&self.control)?;
            source.check_ready(
                self.ready
                    .as_ref()
                    .ok_or_else(|| refused("owned readiness missing"))?,
            )?;
        }
        Ok(())
    }

    async fn grant_once(&mut self, deadline: Instant, prior: bool) -> io::Result<()> {
        if prior {
            return Err(refused("original worker grant already attempted"));
        }
        self.check_grant(deadline)?;
        self.control.record_dispatch().await?;
        // No grant byte can precede the marker. Time/source failure afterward
        // retains the committed marker and cannot infer unused work or retry.
        self.check_grant(deadline)?;
        let ready = self
            .ready
            .as_ref()
            .ok_or_else(|| refused("owned readiness missing"))?;
        let hold = self.hold();
        let encoded = serde_json::to_vec(&serde_json::json!({
            "protocol": 1, "kind": "dispatch", "scope_id": hold.scope_id,
            "call_id": hold.call_id, "request_bytes": ready.request_bytes(),
            "output_tokens": ready.output_tokens(), "response_bytes": ready.response_bytes(),
        }))
        .map_err(|_| refused("invalid original dispatch frame"))?;
        if encoded.is_empty() || encoded.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused("bounded original dispatch frame required"));
        }
        let stream = self
            .control
            .controller
            .as_mut()
            .ok_or_else(|| refused("closed original control"))?;
        self.grant_write_started = true;
        write_until(stream, &(encoded.len() as u32).to_be_bytes(), deadline)?;
        write_until(stream, &encoded, deadline)
    }
}
