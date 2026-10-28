//! Original source preparation data only; never a replacement input or grant.
use super::*;
use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

impl PreparedGuestSourceFixture<'_> {
    /// Encode bounded length-prefixed data from the retained original owner.
    /// Remaining whole life is derived again from its absolute cut, never from
    /// the earlier config snapshot. This transfers no endpoint and writes no
    /// control bytes. Copies authenticate no worker and authorize no spending.
    pub fn preparation_frame(&self) -> io::Result<Vec<u8>> {
        self.check()?;
        let policy = self.input.worker.mode.broker_policy().ok_or_else(refused)?;
        let offer = self.input.offer.ok_or_else(refused)?;
        let config = source_config(policy, offer, self.deadline, Instant::now())?;
        let frame = source_frame(&config, offer, self.hold())?;
        self.check()?;
        Ok(frame)
    }
}

pub(super) fn source_frame(
    config: &HostFixtureConfig,
    offer: &GuestCallOffer,
    hold: &HostCallHold,
) -> io::Result<Vec<u8>> {
    config.check_hold(hold)?;
    if offer.scope_id() != hold.scope_id
        || !(1..=i64::MAX as u64).contains(&offer.sequence())
        || offer.work() != config.work()
        || offer.request_bytes() > hold.maximum.request_bytes()
        || Some(offer.output_tokens()) > hold.maximum.dimensions().output_tokens
    {
        return Err(refused());
    }
    let payload = serde_json::to_vec(&serde_json::json!({
        "protocol": 2,
        "kind": "prepare_source_fixture",
        "fixture": {
            "protocol": 1, "kind": "prepare", "scope_id": hold.scope_id,
            "call_id": hold.call_id, "profile": config.profile(),
            "work": config.work(), "port": config.port(),
            "lifetime_ms": config.lifetime_ms(),
        },
        "call": {
            "protocol": 2, "kind": "guest_call", "scope_id": offer.scope_id(),
            "sequence": offer.sequence(), "work": offer.work(),
            "request_bytes": offer.request_bytes(), "output_tokens": offer.output_tokens(),
            "request_sha256": offer.request_sha256(),
        },
    }))
    .map_err(|_| refused())?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

#[cfg(test)]
mod tests;
