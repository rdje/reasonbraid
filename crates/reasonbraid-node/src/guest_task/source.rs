//! Pure task/request association data; no file access or execution authority.
use super::GuestTaskRun;
#[cfg(test)]
use crate::request_input::MAX_REQUEST_BYTES;

impl GuestTaskRun {
    /// Compare the final user input with the entire canonical task JSON text.
    /// Earlier environment messages and subsequent tool history are data only.
    /// This accepts the pinned CLI's single input_text part, not alternate or
    /// concatenated content forms. It does not validate provider policy, original
    /// request custody, freshness, admission, dispatch or completion authority.
    pub fn matches_source_request(&self, request: &[u8]) -> bool {
        crate::request_input::matches_final_user_text(self.encoded_payload(), request)
    }
}

#[cfg(test)]
mod tests;
