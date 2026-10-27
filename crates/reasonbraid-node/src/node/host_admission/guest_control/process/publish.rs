//! One original terminal data send; no peer acknowledgement or accounting fact.
use super::*;
use crate::node::host_admission::control::MAX_WAIT;
use std::io::Write;
use std::os::unix::net::UnixStream;

fn publish_frame(stream: &mut UnixStream, mut frame: &[u8], work_cut: Instant) -> io::Result<()> {
    stream.set_nonblocking(true)?;
    let send_cut = work_cut.min(Instant::now() + MAX_WAIT);
    while !frame.is_empty() {
        let remaining = send_cut.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        match stream.write(frame) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
            Ok(count) => frame = &frame[count..],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(remaining.min(Duration::from_millis(5)));
            }
            Err(error) => return Err(error),
        }
    }
    if Instant::now() >= send_cut {
        return Err(io::Error::from(io::ErrorKind::TimedOut));
    }
    Ok(())
}

impl HostGuestWorker {
    /// Send refused/unknown metadata once from the original received call.
    /// No caller-supplied call/labels/channel are accepted. Neither disposition
    /// declares producer cleanup, unused/known usage, outcome or budget release.
    /// Retain original provider and child custody through their actual cleanup.
    pub fn send_broker_notice(&mut self, disposition: GuestCallNoticeKind) -> io::Result<()> {
        let prior = self.notice_attempted;
        self.notice_attempted = true;
        let result = (|| {
            if prior
                || !matches!(&self.mode, GuestLaunch::Broker { .. })
                || self.ready.is_none()
                || self.child.is_none()
                || self.wait_lost
            {
                return Err(refused());
            }
            self.check_call_sources()?;
            let frame = self
                .call
                .as_ref()
                .ok_or_else(refused)?
                .notice_frame(disposition)?;
            self.check_call_sources()?;
            let cut = self.check_call_time()?;
            {
                let stream = self
                    .prepared
                    .as_mut()
                    .ok_or_else(refused)?
                    .control
                    .controller
                    .as_mut()
                    .ok_or_else(refused)?;
                publish_frame(stream, &frame, cut)?;
            }
            self.check_call_sources()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.notice = Some(disposition);
                Ok(())
            }
            Err(error) => {
                self.close_channel();
                Err(error)
            }
        }
    }

    /// Local full-send diagnostic only, not proof the peer consumed the frame.
    /// Absence after error does not prove that no bytes reached the peer.
    pub fn published_broker_notice(&self) -> Option<GuestCallNoticeKind> {
        self.notice
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn guest_broker_notice_publication_keeps_exact_bytes_and_original_cut() {
        let frame = b"\0\0\0\x02{}";
        let (mut original, mut peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        publish_frame(&mut original, frame, Instant::now() + MAX_WAIT).unwrap();
        let mut delivered = [0; 6];
        read_control_piece(&mut peer, &mut delivered, Instant::now() + MAX_WAIT).unwrap();
        assert_eq!(&delivered, frame);
        assert!(original.peer_addr().unwrap().as_pathname().is_none());

        let (mut original, mut peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        assert_eq!(
            publish_frame(&mut original, frame, Instant::now())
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
        let error =
            publish_frame(&mut original, frame, started + Duration::from_millis(30)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(original.peer_addr().unwrap().as_pathname().is_none());
        assert!(peer.peer_addr().unwrap().as_pathname().is_none());
    }
}
