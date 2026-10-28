//! One original terminal data send; no peer acknowledgement or accounting fact.
use super::*;
#[cfg(test)]
use crate::node::host_admission::control::MAX_WAIT;
#[cfg(test)]
use std::os::unix::net::UnixStream;

pub(super) fn publish_frame(
    stream: &impl ControlIo,
    frame: &[u8],
    work_cut: Instant,
) -> io::Result<()> {
    stream.write_shared(frame, work_cut)
}

impl HostGuestWorker {
    /// Send refused/unknown metadata once from the original received call.
    /// No caller-supplied call/labels/channel are accepted. Neither disposition
    /// declares producer cleanup, unused/known usage, outcome or budget release.
    /// Retain original provider and child custody through their actual cleanup.
    pub fn send_broker_notice(&self, disposition: GuestCallNoticeKind) -> io::Result<()> {
        let result = (|| {
            let state = self.current_call_state()?;
            let prior = state.notice_attempted.swap(true, Ordering::SeqCst);
            if prior
                || self.mode.broker_policy().is_none()
                || self.ready.get().is_none()
                || self.child.is_none()
                || self.wait_lost
            {
                return Err(refused());
            }
            self.check_call_sources()?;
            let offer = state.offer.get().ok_or_else(refused)?;
            let frame = if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
                super::super::serial_wire::notice_frame(
                    offer.scope_id(),
                    state.sequence,
                    disposition,
                )?
            } else {
                offer.notice_frame(disposition)?
            };
            self.check_call_sources()?;
            let cut = self.check_call_time()?;
            publish_frame(self.channel()?, &frame, cut)?;
            self.check_call_sources()?;
            state.notice.set(disposition).map_err(|_| refused())
        })();
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                self.close_channel();
                Err(error)
            }
        }
    }

    /// Local full-send diagnostic only, not proof the peer consumed the frame.
    /// Absence after error does not prove that no bytes reached the peer.
    pub fn published_broker_notice(&self) -> Option<GuestCallNoticeKind> {
        if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            self.serial_calls
                .as_ref()
                .and_then(SerialCallStates::last_notice)
        } else {
            self.call_state.notice.get().copied()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn guest_broker_notice_publication_keeps_exact_bytes_and_original_cut() {
        let frame = b"\0\0\0\x02{}";
        let (original, peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let writer = ControlChannel::legacy(original.try_clone().unwrap());
        let reader = ControlChannel::legacy(peer.try_clone().unwrap());
        publish_frame(&writer, frame, Instant::now() + MAX_WAIT).unwrap();
        let mut delivered = [0; 6];
        read_control_piece(&reader, &mut delivered, Instant::now() + MAX_WAIT).unwrap();
        assert_eq!(&delivered, frame);
        assert!(original.peer_addr().unwrap().as_pathname().is_none());

        let (original, mut peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let writer = ControlChannel::legacy(original.try_clone().unwrap());
        assert_eq!(
            publish_frame(&writer, frame, Instant::now())
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(
            peer.read(&mut [0; 1]).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );

        let (mut original, peer) = UnixStream::pair().unwrap();
        original.set_nonblocking(true).unwrap();
        let padding = [0x55; 16384];
        let mut filled = 0;
        loop {
            match original.write(&padding) {
                Ok(count) if count > 0 => filled += count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                other => panic!("unexpected buffer fill result: {other:?}"),
            }
            assert!(
                filled < 8 * 1024 * 1024,
                "bounded socket control did not reach backpressure"
            );
        }
        assert!(filled > 0);
        let started = Instant::now();
        let writer = ControlChannel::legacy(original.try_clone().unwrap());
        let error = publish_frame(&writer, frame, started + Duration::from_millis(30)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(original.peer_addr().unwrap().as_pathname().is_none());
        assert!(peer.peer_addr().unwrap().as_pathname().is_none());
    }
}
