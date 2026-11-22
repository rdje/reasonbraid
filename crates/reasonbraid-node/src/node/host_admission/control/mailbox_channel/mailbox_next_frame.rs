//! Bounded first-frame DATA, kept only by the actual channel before handoff.
use super::*;

/// Family routing DATA only; neither variant proves a Call or completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::node) enum Family {
    Call,
    Terminal,
}
struct Frame {
    prefix: [u8; 4],
    payload: Vec<u8>,
    header_at: Instant,
    root_cut: Instant,
    payload_cut: Instant,
    lifetime: Duration,
    family: Family,
}
pub(super) struct NextRead {
    after_calls: usize,
    frame: Option<Frame>,
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded mailbox next frame required",
    )
}

// Transport DATA only. Callers of this helper cannot construct original channel
// custody. The actual factory below supplies its own fixed SerialChannels read.
fn read(
    mut exact: impl FnMut(&mut [u8], Instant) -> io::Result<()>,
    cut: Instant,
    lifetime: Duration,
) -> io::Result<Frame> {
    remaining(cut)?;
    let mut prefix = [0; 4];
    exact(&mut prefix, cut)?;
    let header_at = Instant::now();
    remaining(cut)?;
    let length = u32::from_be_bytes(prefix) as usize;
    if !(1..=crate::HOST_CONTROL_FRAME_BYTES).contains(&length) {
        return Err(invalid());
    }
    let mut payload = vec![0; length];
    let payload_cut = header_at
        .checked_add(lifetime)
        .ok_or_else(invalid)?
        .min(cut);
    exact(&mut payload, payload_cut)?;
    remaining(payload_cut)?;
    let routing: serde_json::Value = serde_json::from_slice(&payload).map_err(|_| invalid())?;
    let family = match routing.get("kind").and_then(serde_json::Value::as_str) {
        Some("guest_mailbox_call") => Family::Call,
        Some(
            "guest_mailbox_answer" | "guest_mailbox_nonpublishable" | "guest_mailbox_lifecycle",
        ) => Family::Terminal,
        _ => return Err(invalid()),
    };
    Ok(Frame {
        prefix,
        payload,
        header_at,
        root_cut: cut,
        payload_cut,
        lifetime,
        family,
    })
}
impl MailboxChannel {
    // Same actual pending frame only; historical kind DATA supplies no owner.
    pub(in crate::node) fn next_frame_family(&self) -> io::Result<Family> {
        let state = self.current_state()?;
        state.check()?;
        state
            .next
            .as_ref()
            .filter(|read| read.after_calls == state.call_payloads.len())
            .and_then(|read| read.frame.as_ref())
            .map(|frame| frame.family)
            .ok_or_else(invalid)
    }
    /// One original read after the currently received Calls. No supplied frame,
    /// ordinal or I/O callback. Its stored bytes must be consumed by an existing
    /// strict Call/terminal path; this return value grants no semantic acceptance.
    pub(in crate::node) fn receive_next_frame(
        &self,
        cut: Instant,
        lifetime: Duration,
    ) -> io::Result<Family> {
        let (channels, after_calls) = {
            let mut state = self.state.lock().map_err(|_| invalid())?;
            if state.terminal_attempted
                || state.call_payloads.last().is_some_and(Option::is_none)
                || state
                    .next
                    .as_ref()
                    .is_some_and(|read| read.after_calls == state.call_payloads.len())
            {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "original next-frame read already claimed",
                ));
            }
            let after_calls = state.call_payloads.len();
            state.next = Some(NextRead {
                after_calls,
                frame: None,
            }); // Claim before checks/I/O.
            let checked = (|| {
                remaining(cut)?;
                if state.ready_payload.is_none()
                    || !state
                        .inputs
                        .as_ref()
                        .is_some_and(|inputs| inputs.matches_cut(cut))
                {
                    return Err(invalid());
                }
                state.check()
            })();
            if let Err(error) = checked {
                return Err(state.retain_error(error));
            }
            (state.channels.clone(), after_calls)
        };
        let result = read(
            |bytes, deadline| channels.read_exact_until(bytes, deadline),
            cut,
            lifetime,
        );
        let mut state = self.state.lock().map_err(|_| invalid())?;
        let result = result.and_then(|frame| {
            let family = frame.family;
            let retained = state
                .next
                .as_mut()
                .filter(|read| read.after_calls == after_calls && read.frame.is_none())
                .ok_or_else(invalid)?;
            retained.frame = Some(frame); // Keep original bytes before postchecks.
            state.check()?;
            remaining(cut)?;
            Ok(family)
        });
        result.map_err(|error| state.retain_error(error))
    }

    pub(super) fn receive_call_frame(
        &self,
        sequence: u64,
        cut: Instant,
        lifetime: Duration,
    ) -> io::Result<()> {
        let buffered = {
            let state = self.state.lock().map_err(|_| invalid())?;
            if state.terminal_attempted
                || sequence != state.call_payloads.len() as u64 + 1
                || sequence > state.channels.capacity() as u64
                || state.call_payloads.last().is_some_and(Option::is_none)
            {
                return Err(invalid());
            }
            state.next.as_ref().is_some_and(|read| {
                read.after_calls == state.call_payloads.len() && read.frame.is_some()
            })
        };
        if !buffered {
            self.receive_next_frame(cut, lifetime)?;
        }
        let mut state = self.state.lock().map_err(|_| invalid())?;
        let result = (|| {
            state.check()?;
            if state.terminal_attempted || sequence != state.call_payloads.len() as u64 + 1 {
                return Err(invalid());
            }
            let after_calls = state.call_payloads.len();
            let frame = state
                .next
                .as_mut()
                .filter(|read| read.after_calls == after_calls)
                .and_then(|read| read.frame.take())
                .ok_or_else(invalid)?;
            if frame.family != Family::Call {
                return Err(invalid());
            }
            if frame.root_cut != cut
                || frame.lifetime != lifetime
                || frame
                    .header_at
                    .checked_add(lifetime)
                    .map(|deadline| deadline.min(cut))
                    != Some(frame.payload_cut)
            {
                return Err(invalid());
            }
            let call_cut = frame.payload_cut;
            state.call_payloads.push(Some(CallPayload {
                bytes: frame.payload,
                cut: call_cut,
                source: None,
            }));
            remaining(call_cut)
        })();
        result.map_err(|error| state.retain_error(error))
    }
}

// Called only by the actual terminal factory under the channel mutex. An
// unfinished read or buffered Call cannot be repurposed as terminal custody.
impl ChannelState {
    pub(super) fn take_terminal_prefix(&mut self) -> io::Result<Option<Vec<u8>>> {
        let count = self.call_payloads.len();
        let Some(read) = self.next.as_mut().filter(|read| read.after_calls == count) else {
            return Ok(None);
        };
        let frame = read
            .frame
            .as_ref()
            .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?;
        if frame.family != Family::Terminal {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        let frame = read.frame.take().ok_or_else(invalid)?;
        let mut bytes = frame.prefix.to_vec();
        bytes.extend(frame.payload);
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests;
