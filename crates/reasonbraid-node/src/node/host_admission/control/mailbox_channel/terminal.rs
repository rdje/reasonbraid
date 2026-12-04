//! Terminal control/input guards only; no Host/slot/native-job/child owner cycle.
use super::*;
use crate::node::host_admission::data_control::mailbox_terminal;
use crate::node::host_admission::MailboxWorkerTerminalData;
use crate::MailboxStartupCallData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub(in crate::node) struct MailboxWorkerTerminalRead {
    channels: Arc<SerialChannels>,
    inputs: Arc<MailboxWorkerInputs>,
    call: MailboxStartupCallData,
    cut: Instant,
    attempted: AtomicBool,
    prefetched: Mutex<Option<Vec<u8>>>,
    data: OnceLock<MailboxWorkerTerminalData>,
    first: Mutex<Option<Arc<io::Error>>>,
}
impl std::fmt::Debug for MailboxWorkerTerminalRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "MailboxWorkerTerminalRead { held physical reader; no original completion grant }",
        )
    }
}
impl MailboxWorkerTerminalRead {
    pub(in crate::node) fn remember(&self, error: io::Error) -> Arc<io::Error> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get_or_insert_with(|| Arc::new(error))
            .clone()
    }
    pub(in crate::node) fn first_error(&self) -> Option<Arc<io::Error>> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
    pub(in crate::node) fn failure_result(&self) -> io::Result<()> {
        self.first_error().map_or(Ok(()), |first| {
            Err(io::Error::new(first.kind(), RetainedError(first)))
        })
    }
    fn check(&self) -> io::Result<()> {
        self.failure_result()?;
        remaining(self.cut)?;
        self.inputs.check()?;
        remaining(self.cut)
    }
    /// Compare retained full Call/cut only. Labels cannot construct this reader.
    pub(in crate::node) fn check_call(
        &self,
        call: &serde_json::Value,
        cut: Instant,
    ) -> io::Result<()> {
        if self.cut != cut || self.call.source_labels().map_err(io::Error::other)? != *call {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "same original worker Call and cutoff required",
            ));
        }
        self.check()
    }
    /// Fixed native operation only. No caller frame, reader, status or new cut.
    pub(in crate::node) fn run(&self) -> io::Result<()> {
        if self.attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "worker terminal read already attempted",
            ));
        }
        let result = (|| {
            self.check()?;
            // This prefix came only from the same actual channel's claimed
            // read. Feed it once to the unchanged strict decoder, then its tail.
            let mut prefetched = std::io::Cursor::new(
                self.prefetched
                    .lock()
                    .map_err(|_| refused("terminal prefix lock poisoned"))?
                    .take()
                    .unwrap_or_default(),
            );
            let data = mailbox_terminal::read(
                |bytes| {
                    use std::io::Read;
                    let copied = prefetched.read(bytes)?;
                    if copied < bytes.len() {
                        self.channels
                            .read_exact_until(&mut bytes[copied..], self.cut)?;
                    }
                    Ok(())
                },
                self.call.scope_id(),
                self.call.sequence(),
                self.cut,
            )?;
            self.data
                .set(data)
                .map_err(|_| io::Error::other("worker terminal DATA already retained"))?;
            self.check()
        })();
        if let Err(error) = result {
            self.remember(error);
            let _ = self.stop();
        }
        self.failure_result()
    }
    /// EOF request only; never waits while holding the channel's Child mutex.
    pub(in crate::node) fn stop(&self) -> io::Result<()> {
        self.channels.cancel().map_err(|error| {
            let first = self.remember(error);
            io::Error::new(first.kind(), RetainedError(first))
        })
    }
    pub(in crate::node) fn data(&self) -> Option<&MailboxWorkerTerminalData> {
        self.data.get()
    }
}

impl MailboxChannel {
    /// Fixed native tail only: read original EOF first, then consume the same
    /// direct Child. This cleanup join may outlive the cut; no new work starts.
    /// Root cleanup may already have consumed that exact wait while paused.
    pub(in crate::node) fn wait_terminal_child(
        &self,
        read: &Arc<MailboxWorkerTerminalRead>,
    ) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("terminal child lock poisoned"))?;
        let result = (|| {
            if !state.started
                || !state
                    .terminal
                    .as_ref()
                    .is_some_and(|actual| Arc::ptr_eq(actual, read))
                || read.data().is_none()
            {
                return Err(refused("actual original worker terminal read required"));
            }
            read.failure_result()?;
            state.wait_child()?;
            if !state.status.is_some_and(|status| status.success()) {
                return Err(refused("actual original completed worker exit0 required"));
            }
            state.terminal_waited = true;
            Ok(())
        })();
        result.map_err(|error| state.retain_error(error))
    }
    pub(in crate::node) fn check_terminal_child(
        &self,
        read: &Arc<MailboxWorkerTerminalRead>,
    ) -> io::Result<()> {
        read.check()?;
        let state = self.current_state()?;
        state.check()?;
        if !state.terminal_child_joined()
            || !state
                .terminal
                .as_ref()
                .is_some_and(|actual| Arc::ptr_eq(actual, read))
        {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        }
        read.check()
    }
    #[cfg(test)]
    pub(in crate::node) fn terminal_child_joined_for_test(&self) -> bool {
        self.state
            .try_lock()
            .is_ok_and(|state| state.status.is_some() && state.child.is_none())
    }
    /// Claim the original worker direction before native I/O or caller waits.
    /// The ordered coordinator has one terminal stream. Derive its context from
    /// the last actual received Call; no supplied bytes/clock/ordinal/owner.
    pub(in crate::node) fn prepare_terminal_read(
        &self,
    ) -> io::Result<Arc<MailboxWorkerTerminalRead>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if state.terminal_attempted {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "worker terminal reader already claimed",
            ));
        }
        state.terminal_attempted = true;
        let result = (|| {
            state.check()?;
            if !state.clock_received
                || !state.execution_sent
                || state.call_payloads.is_empty()
                || state.call_payloads.len() > state.channels.capacity()
                || state.call_payloads.iter().any(Option::is_none)
            {
                return Err(io::Error::from(io::ErrorKind::WouldBlock));
            }
            let actual = state
                .call_payloads
                .last()
                .and_then(Option::as_ref)
                .ok_or_else(|| io::Error::from(io::ErrorKind::WouldBlock))?;
            remaining(actual.cut)?;
            let call: MailboxStartupCallData = serde_json::from_slice(&actual.bytes)
                .map_err(|_| refused("actual bounded worker Call required"))?;
            call.source_labels().map_err(io::Error::other)?;
            if call.sequence() != state.call_payloads.len() as u64 {
                return Err(refused("actual last worker Call required"));
            }
            let inputs = state
                .inputs
                .as_ref()
                .ok_or_else(|| refused("actual terminal worker inputs required"))?
                .clone();
            // Serial allocation must stay unique through stdio/bootstrap
            // publication. Only this post-Call factory shares its actual Arc.
            let original_cut = actual.cut;
            let prefetched = state.take_terminal_prefix()?;
            Ok(Arc::new(MailboxWorkerTerminalRead {
                channels: state.channels.clone(),
                inputs,
                call,
                cut: original_cut,
                attempted: AtomicBool::new(false),
                prefetched: Mutex::new(prefetched),
                data: OnceLock::new(),
                first: Mutex::new(None),
            }))
        })();
        match result {
            Ok(read) => {
                state.terminal = Some(read.clone());
                Ok(read)
            }
            Err(error) => Err(state.retain_error(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mailbox_worker_terminal_custody_missing_call_spends_physical_claim_without_new_reader() {
        let channel = MailboxChannel::create(1, Instant::now() + Duration::from_secs(5)).unwrap();
        assert_eq!(
            channel.prepare_terminal_read().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let first = channel.state.lock().unwrap().first_error.clone().unwrap();
        assert_eq!(
            channel.prepare_terminal_read().unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let state = channel.state.lock().unwrap();
        assert!(state.terminal_attempted && state.terminal.is_none() && state.child.is_none());
        assert!(Arc::ptr_eq(&first, state.first_error.as_ref().unwrap()));
    }
}
