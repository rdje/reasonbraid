//! Shared pipe I/O retains reader/pool; cancellation claims only original writer.
use super::*;

const MAX_BYTES: usize = crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES + 4;

fn check_cut(cut: Instant) -> io::Result<()> {
    if Instant::now() >= cut {
        Err(io::Error::from(io::ErrorKind::TimedOut))
    } else {
        Ok(())
    }
}

fn wait_piece(cut: Instant) -> io::Result<()> {
    check_cut(cut)?;
    std::thread::sleep(
        cut.saturating_duration_since(Instant::now())
            .min(Duration::from_millis(5)),
    );
    check_cut(cut)
}

impl SerialChannels {
    pub(super) fn check_open(&self) -> io::Result<()> {
        if self.open.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(refused())
        }
    }

    pub(super) fn check_live(&self) -> io::Result<()> {
        self.check_open()?;
        if !self.bootstrap.published {
            return Err(refused());
        }
        Ok(())
    }

    pub(in crate::node::host_admission) fn read_exact_until(
        &self,
        mut bytes: &mut [u8],
        cut: Instant,
    ) -> io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES + 1 {
            return Err(refused());
        }
        while !bytes.is_empty() {
            self.check_live()?;
            check_cut(cut)?;
            self.reader.check()?;
            let result = rustix::io::read(&self.reader.fd, &mut *bytes);
            self.check_live()?;
            match result {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Ok(count) => {
                    // The fixed receiver emits control bytes only after its
                    // original slot adoption. Release redundant publisher copies
                    // once, before source work; this grants no call or usage.
                    let publishers = self
                        .bootstrap
                        .publishers
                        .lock()
                        .map_err(|_| refused())?
                        .take();
                    drop(publishers);
                    bytes = &mut bytes[count..];
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(cut)?,
                Err(error) => return Err(error.into()),
            }
        }
        check_cut(cut)
    }

    pub(in crate::node::host_admission) fn write_all_until(
        &self,
        mut bytes: &[u8],
        cut: Instant,
    ) -> io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(refused());
        }
        let cut = cut.min(Instant::now() + Duration::from_secs(5));
        while !bytes.is_empty() {
            self.check_live()?;
            check_cut(cut)?;
            let result = {
                let writer = self.writer.lock().map_err(|_| refused())?;
                self.check_live()?;
                let writer = writer.as_ref().ok_or_else(refused)?;
                writer.check()?;
                rustix::io::write(&writer.fd, bytes)
            };
            self.check_live()?;
            match result {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(cut)?,
                Err(error) => return Err(error.into()),
            }
        }
        check_cut(cut)
    }

    pub(in crate::node::host_admission) fn cancel(&self) -> io::Result<()> {
        self.open.store(false, Ordering::SeqCst);
        let stop = self.bootstrap.stop_write();
        let close = self
            .writer
            .lock()
            .map(|mut writer| writer.take())
            .map_err(|_| refused());
        match (stop, close) {
            (Err(primary), Err(cleanup)) => Err(with_cleanup(primary, Some(cleanup))),
            (Err(error), _) | (_, Err(error)) => Err(error),
            _ => Ok(()),
        }
    }
}

impl Drop for SerialChannels {
    fn drop(&mut self) {
        let _ = self.cancel(); // Exclusive Drop supplies no native close/child receipt.
    }
}
