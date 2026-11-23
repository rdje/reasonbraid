//! One original grant, only after a fresh durable Node call marker.
use std::io;
use std::time::{Duration, Instant};

use super::super::{offer::write_until, refused, HOST_CONTROL_FRAME_BYTES, MAX_WAIT};
use super::HostFixtureWorker;
use crate::HostCallFact;

impl HostFixtureWorker<'_> {
    /// Time data for the retained controller, never grant/dispatch authority.
    pub(in crate::node::host_admission) fn original_grant_deadline(&self) -> io::Result<Instant> {
        let cut = grant_cut(
            self.launched_at,
            Duration::from_millis(self.config.lifetime_ms()),
            self.source.as_ref().map(|source| source.deadline()),
        )?;
        let now = Instant::now();
        let deadline = cut.min(
            now.checked_add(MAX_WAIT)
                .ok_or_else(|| refused("finite grant wait required"))?,
        );
        if deadline <= now {
            return Err(refused("original grant time expired"));
        }
        Ok(deadline)
    }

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
        let lifetime = Duration::from_millis(self.config.lifetime_ms());
        check_grant_clock(
            self.launched_at,
            lifetime,
            self.source.as_ref().map(|source| source.deadline()),
            deadline,
            Instant::now,
        )?;
        if self.ready.is_none()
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
        if let Some(source) = &self.source {
            source
                .guard_context_wait(self.control.record_dispatch())
                .await?;
        } else {
            self.control.record_dispatch().await?;
        }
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

// The private clock seam reproduces sampling latency without sleeping or
// manufacturing any Node/worker/readiness capability.
fn check_grant_clock(
    launched: Instant,
    lifetime: Duration,
    source_cut: Option<Instant>,
    deadline: Instant,
    mut now: impl FnMut() -> Instant,
) -> io::Result<()> {
    let cut = grant_cut(launched, lifetime, source_cut)?;
    let observed = now();
    let remaining = deadline.saturating_duration_since(observed);
    if deadline <= observed || remaining > MAX_WAIT || deadline > cut {
        return Err(refused("finite original grant clock required"));
    }
    Ok(())
}

fn grant_cut(
    launched: Instant,
    lifetime: Duration,
    source_cut: Option<Instant>,
) -> io::Result<Instant> {
    match source_cut {
        Some(cut) => Ok(cut), // remaining payload data has a later origin
        None => launched
            .checked_add(lifetime)
            .ok_or_else(|| refused("finite original grant cut required")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_grant_clock_accepts_exact_contained_cut_despite_sampling_latency() {
        let launched = Instant::now();
        let lifetime = Duration::from_secs(3);
        let deadline = launched + lifetime;
        let mut sample = launched + Duration::from_millis(100);
        let result = check_grant_clock(launched, lifetime, None, deadline, || {
            let observed = sample;
            sample += Duration::from_millis(1);
            observed
        });
        assert!(
            result.is_ok(),
            "an exact contained cut must not gain a sampling penalty: {result:?}"
        );
    }

    #[test]
    fn original_grant_source_cut_does_not_reanchor_remaining_payload_to_launch() {
        let launched = Instant::now();
        let source_cut = launched + Duration::from_secs(3);
        // Source payload now contains remaining time from a later send. It is
        // not a new lifetime measured from the earlier launch timestamp.
        let remaining_payload = Duration::from_secs(1);
        let cut = grant_cut(launched, remaining_payload, Some(source_cut)).unwrap();
        assert_eq!(
            cut, source_cut,
            "source mode must keep its original absolute cut"
        );
    }

    #[test]
    fn original_grant_clock_keeps_expiry_source_and_five_second_bounds() {
        let launched = Instant::now();
        let cut = launched + Duration::from_secs(3);
        let cases = [
            (Duration::from_secs(3), None, cut, launched, true),
            (Duration::from_secs(3), None, cut, cut, false),
            (
                Duration::from_secs(3),
                None,
                cut + Duration::from_nanos(1),
                launched,
                false,
            ),
            (
                Duration::from_secs(30),
                None,
                launched + MAX_WAIT + Duration::from_nanos(1),
                launched,
                false,
            ),
            (
                Duration::from_secs(1),
                Some(cut),
                cut,
                cut - Duration::from_millis(1),
                true,
            ),
            (
                Duration::from_secs(30),
                Some(cut),
                cut + Duration::from_nanos(1),
                launched,
                false,
            ),
            (Duration::from_secs(1), Some(cut), cut, cut, false),
        ];
        for (life, source, deadline, observed, allowed) in cases {
            let mut reads = 0;
            let result = check_grant_clock(launched, life, source, deadline, || {
                reads += 1;
                observed
            });
            assert_eq!(result.is_ok(), allowed);
            assert_eq!(reads, 1, "all comparisons use the same observed instant");
        }
    }
}
