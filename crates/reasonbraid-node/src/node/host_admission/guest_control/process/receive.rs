//! Original channel consumption only; received labels grant no spending.
use super::*;
use crate::node::host_admission::control::MAX_WAIT;
#[cfg(test)]
use std::os::unix::net::UnixStream;

pub(super) fn read_frame(stream: &impl ControlIo, work_cut: Instant) -> io::Result<Vec<u8>> {
    stream.set_nonblocking(true)?;
    let mut prefix = [0; 4];
    // Waiting for a call uses original work time; a partial frame gets one
    // contained cut beginning with its first byte, never a refreshed root.
    read_control_piece(stream, &mut prefix[..1], work_cut)?;
    let frame_cut = work_cut.min(Instant::now() + MAX_WAIT);
    read_control_piece(stream, &mut prefix[1..], frame_cut)?;
    let size = u32::from_be_bytes(prefix) as usize;
    if size == 0 || size > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut data = vec![0; size];
    read_control_piece(stream, &mut data, frame_cut)?;
    Ok(data)
}

impl HostGuestWorker {
    pub(super) fn check_call_time(&self) -> io::Result<Instant> {
        self.channel()?;
        let cut = self.clock.work_deadline()?;
        let maximum = Duration::from_secs(
            self.turn()
                .scope()
                .limits
                .dimensions()
                .wall_clock_seconds
                .unwrap_or(0),
        );
        if Instant::now() >= cut || self.turn().elapsed() >= maximum {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        Ok(cut)
    }

    pub(super) fn check_call_sources(&self) -> io::Result<()> {
        self.prepared().control.check_context()?;
        self.check_call_time()?;
        // The full requested preparation duration is a pre-launch predicate;
        // live inspection uses original remaining time, never another lifetime.
        self.check_source_custody()?;
        self.check_call_time()?;
        self.prepared().control.check_context()?;
        Ok(())
    }

    // Late receipts inspect the same original files/namespace without renewing
    // time or requiring live control. This is never a work/admission predicate.
    pub(super) fn check_source_custody(&self) -> io::Result<()> {
        self.prepared().sources.check()?;
        self.prepared().program.check()?;
        self.check_work()
    }

    /// Receive one Call offer only from this original selected broker,
    /// after this owner's own execution grant was fully published.
    /// Exact scope/sequence/policy comparisons produce data, not authenticated
    /// body custody, a Node hold, Dispatch, provider permission or cleanup proof.
    /// Failure closes control while retaining this original child/root owner.
    /// For serial work that can finish early, prefer receive_serial_event();
    /// receiving its final observation here retains the data and refuses.
    pub fn receive_broker_call(&self) -> io::Result<&GuestCallOffer> {
        if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            return match self.receive_serial_event()? {
                GuestSerialEvent::Call(offer) => Ok(offer),
                GuestSerialEvent::ExecutionObserved(_) => {
                    self.close_channel();
                    Err(refused())
                }
            };
        }
        let selected = self.current_call_state();
        let result = (|| {
            let state = selected?;
            let prior = state.receive_attempted.swap(true, Ordering::SeqCst);
            if prior
                || self.mode.broker_policy().is_none()
                || self.ready.get().is_none()
                || !self.execution_grant_published()
                || self.child.is_none()
                || self.wait_lost
            {
                return Err(refused());
            }
            self.check_call_sources()?;
            let cut = self.check_call_time()?;
            let data = read_frame(self.channel()?, cut)?;
            self.check_call_sources()?;
            let policy = self.mode.broker_policy().ok_or_else(refused)?;
            let offer =
                policy.parse_call_offer(&self.turn().scope().scope_id, state.sequence, &data)?;
            self.check_call_sources()?;
            state.offer.set(offer).map_err(|_| refused())?;
            Ok(state.offer.get().expect("original call stored once"))
        })();
        match result {
            Ok(offer) => Ok(offer),
            Err(error) => {
                self.close_channel();
                Err(error)
            }
        }
    }

    /// Receive one bounded observation after this original worker's Call(s).
    /// Waiting uses the original work cut; late/missing data stays unknown. This
    /// neither waits for a remote producer nor resolves its actual per-call fact.
    /// Blocking receipt belongs on the same owning turn thread as call receipt.
    pub fn receive_execution_observation(&self) -> io::Result<&GuestExecutionObservation> {
        if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            return match self.receive_serial_event()? {
                GuestSerialEvent::ExecutionObserved(observation) => Ok(observation),
                GuestSerialEvent::Call(_) => {
                    self.close_channel();
                    Err(refused())
                }
            };
        }
        let prior = self.observation_attempted.swap(true, Ordering::SeqCst);
        let result = (|| {
            if prior
                || !matches!(&self.mode, GuestLaunch::SourceBroker { .. })
                || self.received_broker_call().is_none()
                || !self.execution_grant_published()
                || self.child.is_none()
                || self.wait_lost
            {
                return Err(refused());
            }
            self.check_call_sources()?;
            let data = read_frame(self.channel()?, self.check_call_time()?)?;
            self.check_call_sources()?;
            GuestExecutionObservation::parse(&self.turn().scope().scope_id, &data)
        })();
        match result {
            Ok(value) => self
                .observation
                .set(value)
                .map_err(|_| {
                    self.close_channel();
                    refused()
                })
                .map(|()| {
                    self.observation
                        .get()
                        .expect("original observation stored once")
                }),
            Err(error) => {
                self.close_channel();
                Err(error)
            }
        }
    }

    /// Retained data is inspectable after expiry/cleanup, never a fresh permit.
    pub fn received_execution_observation(&self) -> Option<&GuestExecutionObservation> {
        self.observation.get()
    }

    /// Latest retained data remains inspectable for diagnosis after expiry
    /// or channel failure; this grants no live work or producer/accounting fact.
    pub fn received_broker_call(&self) -> Option<&GuestCallOffer> {
        if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            self.serial_calls
                .as_ref()
                .and_then(SerialCallStates::last_offer)
        } else {
            self.call_state.offer.get()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn guest_broker_call_frame_keeps_exact_bytes_bounds_and_original_cut() {
        let (original, mut peer) = UnixStream::pair().unwrap();
        let original = ControlChannel::legacy(original);
        let payload = b"original private labels";
        peer.write_all(&(payload.len() as u32).to_be_bytes())
            .unwrap();
        peer.write_all(payload).unwrap();
        peer.write_all(b"next frame remains unread").unwrap();
        assert_eq!(
            read_frame(&original, Instant::now() + MAX_WAIT).unwrap(),
            payload
        );
        let mut next = [0; 4];
        read_control_piece(&original, &mut next, Instant::now() + MAX_WAIT).unwrap();
        assert_eq!(&next, b"next");

        for size in [0_u32, (HOST_CONTROL_FRAME_BYTES + 1) as u32] {
            let (original, mut peer) = UnixStream::pair().unwrap();
            let original = ControlChannel::legacy(original);
            peer.write_all(&size.to_be_bytes()).unwrap();
            assert!(read_frame(&original, Instant::now() + MAX_WAIT).is_err());
        }
        for partial in [vec![0], vec![0, 0], vec![0, 0, 0, 5, b'x']] {
            let (original, mut peer) = UnixStream::pair().unwrap();
            let original = ControlChannel::legacy(original);
            peer.write_all(&partial).unwrap();
            let started = Instant::now();
            let error = read_frame(&original, started + Duration::from_millis(30)).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::TimedOut);
            assert!(started.elapsed() < Duration::from_secs(1));
            peer.write_all(b"retained original peer").unwrap();
        }
        let (original, mut peer) = UnixStream::pair().unwrap();
        let original = ControlChannel::legacy(original);
        peer.write_all(&[0, 0]).unwrap();
        drop(peer);
        assert_eq!(
            read_frame(&original, Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
