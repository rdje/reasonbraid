//! Actual original producer pair, retained before outer checks; no source grant.
use super::{refused, remaining, MailboxChannel};
use crate::node::host_admission::guest_control::{GuestSourceInputGuard, GuestSourceProducer};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Terminal physical pair only. No original Host/slot/Child backreference, DATA
/// constructor, raw descriptor getter, clone or consumer/stdio handoff.
pub(in crate::node) struct MailboxSourceEndpoint {
    producer: Mutex<Option<EndpointStdio>>,
    cut: Instant,
    stdio_attempted: AtomicBool,
}
enum EndpointStdio {
    Original(GuestSourceProducer),
    Transferred(GuestSourceInputGuard),
}
impl MailboxSourceEndpoint {
    pub(in crate::node::host_admission) fn attach_source_stdio(
        &self,
        command: &mut std::process::Command,
        cut: Instant,
    ) -> io::Result<()> {
        if self.stdio_attempted.swap(true, Ordering::AcqRel) {
            return Err(refused(
                "original source endpoint handoff already attempted",
            ));
        }
        if cut != self.cut {
            return Err(refused("same original source endpoint cut required"));
        }
        self.check()?;
        let mut held = self
            .producer
            .lock()
            .map_err(|_| refused("source stdio owner poisoned"))?;
        let Some(EndpointStdio::Original(producer)) = held.take() else {
            return Err(refused("original source stdio already transferred"));
        };
        *held = Some(EndpointStdio::Transferred(
            producer.attach_source_stdio(command)?,
        ));
        drop(held);
        self.check()
    }
    #[cfg(test)]
    pub(in crate::node) fn physical_for_control(
        cut: Instant,
    ) -> io::Result<(Arc<Self>, Arc<MailboxChannel>)> {
        // Native resource fixture only. No actual Ready/received Call, Node or
        // source permission is reconstructed from these explicit test labels.
        let channel = Arc::new(MailboxChannel::create(1, cut)?);
        let endpoint = {
            let mut state = channel
                .state
                .lock()
                .map_err(|_| refused("physical source fixture lock"))?;
            state.call_payloads.push(Some(super::CallPayload {
                bytes: b"physical source fixture only".to_vec(),
                cut,
                source: None,
            }));
            let producer = state.channels.claim_physical_source_for_test(1)?;
            retain_pair(
                state.call_payloads[0]
                    .as_mut()
                    .expect("physical fixture retained"),
                producer,
                cut,
            )
        };
        Ok((endpoint, channel))
    }
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        remaining(self.cut)?;
        let held = self
            .producer
            .lock()
            .map_err(|_| refused("source stdio owner poisoned"))?;
        match held
            .as_ref()
            .ok_or_else(|| refused("original source stdio handoff failed"))?
        {
            EndpointStdio::Original(producer) => producer.check()?,
            EndpointStdio::Transferred(input) => input.check()?,
        }
        remaining(self.cut)
    }
}
impl MailboxChannel {
    #[cfg(test)]
    pub(in crate::node) fn attach_first_publisher_for_control(
        &self,
        command: &mut std::process::Command,
    ) -> io::Result<()> {
        self.state
            .lock()
            .map_err(|_| refused("physical source fixture lock"))?
            .channels
            .attach_first_publisher_for_test(command)
    }
    /// Internal resource claim only. The actual original input factory derives
    /// every argument; its current authority checks remain separate.
    pub(in crate::node) fn claim_call_source(
        &self,
        sequence: u64,
        native_cut: Instant,
        source_cut: Instant,
    ) -> io::Result<Arc<MailboxSourceEndpoint>> {
        remaining(source_cut)?;
        if !(1..=8).contains(&sequence) || source_cut > native_cut {
            return Err(refused("bounded original mailbox source cut required"));
        }
        let mut state = self.current_state()?;
        state.check()?;
        let index = sequence as usize - 1;
        let payload = state
            .call_payloads
            .get(index)
            .and_then(Option::as_ref)
            .ok_or_else(|| refused("received original mailbox Call required"))?;
        if payload.cut != native_cut || payload.source.is_some() {
            return Err(refused(
                "one source endpoint for the original Call/cut required",
            ));
        }
        remaining(source_cut)?;
        let producer = match state.channels.take_producer(sequence) {
            Ok(producer) => producer,
            Err(error) => return Err(state.retain_error(error)),
        };
        let endpoint = retain_pair(
            state.call_payloads[index]
                .as_mut()
                .expect("checked original Call"),
            producer,
            source_cut,
        );
        Ok(endpoint)
    }
}

fn retain_pair(
    payload: &mut super::CallPayload,
    producer: GuestSourceProducer,
    cut: Instant,
) -> Arc<MailboxSourceEndpoint> {
    let endpoint = Arc::new(MailboxSourceEndpoint {
        producer: Mutex::new(Some(EndpointStdio::Original(producer))),
        cut,
        stdio_attempted: AtomicBool::new(false),
    });
    // No fallible check after the move and before actual channel retention.
    // A canceled/failed outer factory cannot discard or reissue this pair.
    payload.source = Some(endpoint.clone());
    endpoint
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::super::CallPayload;
    use super::*;
    use std::time::Duration;

    fn assert_pair(
        channels: &crate::node::host_admission::guest_control::SerialChannels,
        sequence: u64,
        endpoint: &MailboxSourceEndpoint,
    ) {
        let held = endpoint.producer.lock().unwrap();
        let Some(EndpointStdio::Original(producer)) = held.as_ref() else {
            panic!("untouched original source pair required");
        };
        channels.assert_source_pair_for_test(sequence, producer);
    }

    fn call_data_for_physical_control(channel: &MailboxChannel, cut: Instant) {
        // Physical resource fixture only. This is deliberately not an original
        // Ready/received-Call/Input owner or a source-use permission fixture.
        channel
            .state
            .lock()
            .unwrap()
            .call_payloads
            .push(Some(CallPayload {
                bytes: b"physical test labels only".to_vec(),
                cut,
                source: None,
            }));
    }

    fn retain_physical_pair(
        channel: &MailboxChannel,
        sequence: u64,
        cut: Instant,
    ) -> Arc<MailboxSourceEndpoint> {
        let mut state = channel.state.lock().unwrap();
        let producer = state
            .channels
            .claim_physical_source_for_test(sequence)
            .unwrap();
        retain_pair(
            state.call_payloads[sequence as usize - 1].as_mut().unwrap(),
            producer,
            cut,
        )
    }

    #[test]
    fn mailbox_source_endpoint_refuses_missing_foreign_cut_and_repeated_claims() {
        let cut = Instant::now() + Duration::from_secs(5);
        let channel = MailboxChannel::create(2, cut).unwrap();
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        call_data_for_physical_control(&channel, cut);
        for sequence in [0, 2, 9, u64::MAX] {
            assert!(channel.claim_call_source(sequence, cut, cut).is_err());
        }
        assert!(channel
            .claim_call_source(1, cut + Duration::from_millis(1), cut)
            .is_err());
        assert!(channel
            .claim_call_source(1, cut, cut + Duration::from_millis(1))
            .is_err());
        assert!(channel.claim_call_source(1, cut, Instant::now()).is_err());
        let endpoint = retain_physical_pair(&channel, 1, cut);
        endpoint.check().unwrap();
        assert!(channel
            .state
            .lock()
            .unwrap()
            .channels
            .claim_physical_source_for_test(1)
            .is_err());
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        assert!(Arc::ptr_eq(
            &endpoint,
            channel.state.lock().unwrap().call_payloads[0]
                .as_ref()
                .unwrap()
                .source
                .as_ref()
                .unwrap()
        ));
    }

    #[test]
    fn mailbox_source_endpoint_retains_exact_original_pairs_after_caller_alias_loss() {
        let cut = Instant::now() + Duration::from_secs(5);
        let channel = MailboxChannel::create(2, cut).unwrap();
        call_data_for_physical_control(&channel, cut);
        call_data_for_physical_control(&channel, cut);
        let first = retain_physical_pair(&channel, 1, cut);
        let second = retain_physical_pair(&channel, 2, cut);
        assert!(!Arc::ptr_eq(&first, &second));
        let channels = channel.state.lock().unwrap().channels.clone();
        assert_pair(&channels, 1, &first);
        assert_pair(&channels, 2, &second);
        let original = Arc::downgrade(&first);
        drop(first);
        let retained = original
            .upgrade()
            .expect("actual channel must retain moved source pair");
        assert_eq!(Arc::strong_count(&retained), 2);
        assert_pair(&channels, 1, &retained);
        retained.check().unwrap();
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        println!("mailbox physical endpoint witness: two exact original source/reply pairs retain native I/O after caller alias loss; no original Call/Node/lease/consumer/paid proof");
    }

    #[test]
    fn mailbox_source_endpoint_unpublished_pool_failure_keeps_first_cause_and_pair() {
        let cut = Instant::now() + Duration::from_secs(5);
        let channel = MailboxChannel::create(1, cut).unwrap();
        call_data_for_physical_control(&channel, cut);
        // Real unpublished-pool refusal, not an invented bootstrap/Node witness.
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        let cause = channel.state.lock().unwrap().first_error.clone().unwrap();
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        let mut state = channel.state.lock().unwrap();
        assert!(Arc::ptr_eq(&cause, state.first_error.as_ref().unwrap()));
        assert!(state.call_payloads[0].as_ref().unwrap().source.is_none());
        let producer = state
            .channels
            .claim_physical_source_for_test(1)
            .expect("failed pool guard must retain the unissued original pair");
        state.channels.assert_source_pair_for_test(1, &producer);
        let expired = retain_pair(
            state.call_payloads[0].as_mut().unwrap(),
            producer,
            Instant::now(),
        );
        assert!(expired.check().is_err()); // Terminal observations never renew the cut.
    }

    #[test]
    fn mailbox_source_endpoint_lock_and_channel_close_refuse_without_reissue() {
        let cut = Instant::now() + Duration::from_secs(5);
        let channel = MailboxChannel::create(1, cut).unwrap();
        call_data_for_physical_control(&channel, cut);
        let held = channel.state.lock().unwrap();
        assert!(
            matches!(channel.claim_call_source(1, cut, cut), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        );
        drop(held);
        let endpoint = retain_physical_pair(&channel, 1, cut);
        let channels = channel.state.lock().unwrap().channels.clone();
        channel.state.lock().unwrap().stop_and_wait().unwrap();
        assert!(channel.claim_call_source(1, cut, cut).is_err());
        // A terminal FD observation outlives root close; it creates no new use.
        endpoint.check().unwrap();
        assert_pair(&channels, 1, &endpoint);
    }
}
