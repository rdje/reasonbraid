//! Closed system preparation DATA, derived only through the original owner.
use super::*;
use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

impl PreparedGuestSystemSource<'_> {
    /// Re-derive remaining whole milliseconds from the same absolute cut.
    /// This encodes DATA only: no channel write, endpoint move or launch grant.
    pub fn preparation_frame(&self) -> io::Result<Vec<u8>> {
        self.check()?;
        let policy = self.input.worker.mode.system_policy().ok_or_else(refused)?;
        let config = source_config(policy, self.input.offer, self.deadline, Instant::now())?;
        let frame = source_frame(&config, self.input.offer, self.hold())?;
        self.check()?;
        Ok(frame)
    }
}

pub(super) fn check_data(
    config: &HostSystemSourceConfig,
    offer: &GuestSystemCallOffer,
    hold: &HostCallHold,
) -> io::Result<()> {
    if offer.scope_id() != hold.scope_id
        || offer.work() != config.work()
        || !(1..=i64::MAX as u64).contains(&offer.sequence())
        || offer.request_bytes() > hold.maximum.request_bytes()
        || Some(offer.output_tokens()) > hold.maximum.dimensions().output_tokens
        || Duration::from_millis(config.lifetime_ms())
            > Duration::from_secs(hold.maximum.dimensions().wall_clock_seconds.unwrap_or(0))
    {
        return Err(refused());
    }
    Ok(())
}

pub(super) fn source_frame(
    config: &HostSystemSourceConfig,
    offer: &GuestSystemCallOffer,
    hold: &HostCallHold,
) -> io::Result<Vec<u8>> {
    check_data(config, offer, hold)?;
    let payload = serde_json::to_vec(&serde_json::json!({
        "protocol":1,"kind":"prepare_system_source",
        "system":{"protocol":1,"kind":"prepare_system","scope_id":hold.scope_id,
            "call_id":hold.call_id,"profile":config.profile(),"work":config.work(),
            "lifetime_ms":config.lifetime_ms()},
        "call":{"protocol":2,"kind":"guest_call","scope_id":offer.scope_id(),
            "sequence":offer.sequence(),"work":offer.work(),"request_bytes":offer.request_bytes(),
            "output_tokens":offer.output_tokens(),"request_sha256":offer.request_sha256()},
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
