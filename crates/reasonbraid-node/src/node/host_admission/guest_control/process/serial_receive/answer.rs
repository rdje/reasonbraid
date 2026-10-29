//! Bounded stream primitive; only the original worker claims/contextualizes it.
use super::*;
use crate::GuestTaskAnswer;

pub(super) fn read_answer(
    channel: &impl ControlIo,
    scope: &str,
    source: u64,
    cut: Instant,
    first: &[u8],
) -> io::Result<GuestTaskAnswer> {
    let mut data = Vec::new();
    let mut total = None;
    let mut payload = first.to_vec();
    for sequence in 1..=22 {
        if Instant::now() >= cut {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        let (chunk, size) =
            GuestTaskAnswer::parse_chunk(scope, source, sequence, data.len(), total, &payload)?;
        data.extend(chunk);
        total = Some(size);
        if data.len() == size {
            let answer = GuestTaskAnswer::from_bytes(&data)?;
            if Instant::now() >= cut {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            return Ok(answer);
        }
        payload = super::super::receive::read_frame(channel, cut)?;
    }
    Err(refused())
}

#[cfg(test)]
mod tests;
