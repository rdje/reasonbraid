//! Physical protocol DATA; a native read grants no original source permission.
use super::NodePipeControl;
use crate::{MailboxStartupCallData, HOST_CONTROL_FRAME_BYTES};
use serde::Deserialize;
use std::io;
use std::time::Instant;

// Existing protocol5 source producer's exact declaration, independently checked
// against its real encoder by the native pipe controls below.
pub(super) const RESPONSE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    protocol: u8,
    kind: String,
    call: MailboxStartupCallData,
    response_bytes: u64,
}
pub(in crate::node) struct MailboxSourceReadyData {
    data: Data,
}
impl std::fmt::Debug for MailboxSourceReadyData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxSourceReadyData { physical labels; no original source or grant }")
    }
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded matching mailbox source Ready required",
    )
}
impl MailboxSourceReadyData {
    fn parse(payload: &[u8], expected_call: &serde_json::Value) -> io::Result<Self> {
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused());
        }
        let data: Data = serde_json::from_slice(payload).map_err(|_| refused())?;
        let ready = Self { data };
        ready.check_call(expected_call)?;
        Ok(ready)
    }
    pub(in crate::node) fn check_call(&self, expected: &serde_json::Value) -> io::Result<()> {
        if self.data.protocol != 5
            || self.data.kind != "mailbox_source_ready"
            || self.data.response_bytes != RESPONSE_BYTES
            || self.data.call.source_labels().map_err(|_| refused())? != *expected
        {
            return Err(refused());
        }
        Ok(())
    }
    #[cfg(test)]
    pub(in crate::node) fn response_bytes(&self) -> u64 {
        self.data.response_bytes
    }
    /// Derive fixed Dispatch DATA from this actual parsed Ready. Labels alone
    /// still supply no original source/Node binding or current use grant.
    pub(super) fn dispatch_frame(&self) -> io::Result<Vec<u8>> {
        let call = self.data.call.source_labels().map_err(|_| refused())?;
        self.check_call(&call)?;
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol":5,"kind":"mailbox_source_dispatch","call":call,
            "response_bytes":self.data.response_bytes
        }))
        .map_err(|_| refused())?;
        if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&payload.len()) {
            return Err(refused());
        }
        let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
        frame.extend(payload);
        Ok(frame)
    }
}
pub(super) fn read(
    control: &NodePipeControl,
    expected: &serde_json::Value,
    cut: Instant,
) -> io::Result<MailboxSourceReadyData> {
    let mut prefix = [0; 4];
    control.read_exact_until(&mut prefix, cut)?;
    let count = u32::from_be_bytes(prefix) as usize;
    if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&count) {
        return Err(refused());
    }
    let mut payload = vec![0; count];
    control.read_exact_until(&mut payload, cut)?;
    let ready = MailboxSourceReadyData::parse(&payload, expected)?;
    if Instant::now() >= cut {
        return Err(io::Error::from(io::ErrorKind::TimedOut));
    }
    Ok(ready)
}
