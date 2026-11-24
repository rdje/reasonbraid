//! Pure closed system grant DATA; original source/Node permission is separate.
use super::*;
use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

pub(super) fn dispatch_frame(
    ready: &GuestSystemSourceReady,
    offer: &GuestSystemCallOffer,
    hold: &HostCallHold,
) -> io::Result<Vec<u8>> {
    ready.check(offer, hold)?;
    let bytes = serde_json::to_vec(&serde_json::json!({
        "protocol":2,"kind":"system_dispatch","scope_id":hold.scope_id,
        "call_id":hold.call_id,"request_bytes":ready.request_bytes(),
        "output_tokens":ready.output_tokens(),"response_bytes":ready.response_bytes(),
    }))
    .map_err(|_| refused())?;
    if bytes.is_empty() || bytes.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut frame = (bytes.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(&bytes);
    Ok(frame)
}

#[cfg(test)]
mod tests;
