//! Exact source-request association DATA, never original request custody.
use super::GuestMailboxRun;

pub const MAX_MAILBOX_SOURCE_REQUEST_BYTES: usize = crate::request_input::MAX_REQUEST_BYTES;

impl GuestMailboxRun {
    /// Compare the entire canonical mailbox envelope with the source request's
    /// final single user input_text. Earlier environment and later non-user
    /// history are allowed. No trimming, re-encoding or body-only comparison.
    /// Success proves no held request/Call/file binding, current policy/source
    /// admission, original producer/dispatch, completion, usage or accounting.
    pub fn matches_source_request(&self, request: &[u8]) -> bool {
        crate::request_input::matches_final_user_text(self.encoded_payload(), request)
    }
}

#[cfg(test)]
mod tests;
