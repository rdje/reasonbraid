//! Original raw endpoint and exclusive isolated-read custody. No socket reads.
use std::io::{self, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::super::{raw_read::RawReadAttempt, MAX_WAIT};
use super::{check_cut, refused, ControlIo};

pub(in crate::node::host_admission) struct RawControl {
    stream: UnixStream,
    attempt: Mutex<Option<RawReadAttempt>>,
    open: AtomicBool,
}

impl RawControl {
    pub(super) fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            attempt: Mutex::new(None),
            open: AtomicBool::new(true),
        }
    }

    fn check_open(&self) -> io::Result<()> {
        if self.open.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(refused("original raw control stopped"))
        }
    }

    pub(super) fn has_pending_read(&self) -> bool {
        self.attempt
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_some()
    }

    pub(super) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        self.open.store(false, Ordering::SeqCst);
        // An active reader observes stop, consumes its exact helper and then
        // releases the lock. Physical endpoint close never competes with it.
        let (mut guard, poisoned) = match self.attempt.lock() {
            Ok(guard) => (guard, false),
            Err(error) => (error.into_inner(), true),
        };
        if let Some(attempt) = guard.as_mut() {
            attempt.finish_cleanup()?; // On failure keep the original owner.
            guard.take();
        }
        let result = self.stream.shutdown(how);
        if poisoned {
            return Err(super::super::super::data_control::with_cleanup(
                refused("original raw read owner poisoned"),
                result.err(),
            ));
        }
        result
    }

    fn read_exact(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        self.check_open()?;
        check_cut(cut, "original raw read deadline")?;
        let mut guard = self
            .attempt
            .lock()
            .map_err(|_| refused("original raw read owner poisoned"))?;
        self.check_open()?;
        if guard.is_some() {
            return Err(refused("finish original raw read cleanup before reuse"));
        }
        *guard = Some(RawReadAttempt::new(&self.stream, bytes.len(), cut)?);
        let attempt = guard
            .as_mut()
            .expect("original attempt installed before launch");
        let result = attempt.run_while(|| self.check_open());
        if attempt.is_cleaned() {
            guard.take();
        }
        let data = result?;
        self.check_open()?;
        check_cut(cut, "original raw read deadline")?;
        if data.len() != bytes.len() {
            return Err(refused("exact original raw read data required"));
        }
        bytes.copy_from_slice(&data);
        check_cut(cut, "original raw read deadline")
    }

    fn with_socket<T>(&self, action: impl FnOnce(&UnixStream) -> io::Result<T>) -> io::Result<T> {
        self.check_open()?;
        let guard = self
            .attempt
            .lock()
            .map_err(|_| refused("original raw read owner poisoned"))?;
        self.check_open()?;
        if guard.is_some() {
            return Err(refused("original raw read cleanup remains pending"));
        }
        // Writers may alter shared status flags. Keep the same exclusive lease
        // through their I/O so a read's eventual restoration cannot race them.
        action(&self.stream)
    }
}

impl ControlIo for RawControl {
    fn set_nonblocking(&self, value: bool) -> io::Result<()> {
        self.with_socket(|stream| stream.set_nonblocking(value))
    }
    fn read_startup(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        self.read_exact(bytes, cut)
    }
    fn read_shared(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        self.read_exact(bytes, cut)
    }
    fn write_startup(&self, mut bytes: &[u8], cut: Instant) -> io::Result<()> {
        self.with_socket(|mut stream| {
            while !bytes.is_empty() {
                self.check_open()?;
                let remaining = cut.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "host prepare deadline",
                    ));
                }
                stream.set_write_timeout(Some(remaining))?;
                match stream.write(bytes) {
                    Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                    Ok(count) => bytes = &bytes[count..],
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => return Err(error),
                }
            }
            self.check_open()?;
            check_cut(cut, "host prepare deadline")
        })
    }
    fn write_shared(&self, mut bytes: &[u8], cut: Instant) -> io::Result<()> {
        self.with_socket(|mut stream| {
            stream.set_nonblocking(true)?;
            let cut = cut.min(Instant::now() + MAX_WAIT);
            while !bytes.is_empty() {
                self.check_open()?;
                let remaining = cut.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(io::Error::from(io::ErrorKind::TimedOut));
                }
                match stream.write(bytes) {
                    Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                    Ok(count) => bytes = &bytes[count..],
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        std::thread::sleep(remaining.min(Duration::from_millis(5)));
                    }
                    Err(error) => return Err(error),
                }
            }
            self.check_open()?;
            check_cut(cut, "host control deadline")
        })
    }
}

impl Drop for RawControl {
    fn drop(&mut self) {
        // No cleanup receipt from Drop. A caller must retain a failed explicit
        // cleanup owner. Its lost wait can never trigger another native wait.
        let _ = self.shutdown(Shutdown::Both);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::fs::{fcntl_getfl, fcntl_setfl, fstat, OFlags};

    #[test]
    fn raw_controller_keeps_pending_original_attempt_until_mode_recovery() {
        let (stream, _peer) = UnixStream::pair().unwrap();
        let control = RawControl::new(stream);
        let initial = fcntl_getfl(&control.stream).unwrap();
        let mut attempt =
            RawReadAttempt::new(&control.stream, 1, Instant::now() + MAX_WAIT).unwrap();
        // Test-owned actual shared-mode change, before any native helper is
        // launched. Refusal must retain the same owner, not close or replay it.
        fcntl_setfl(&control.stream, initial | OFlags::APPEND).unwrap();
        assert!(attempt.run().is_err());
        assert!(!attempt.is_cleaned());
        *control.attempt.lock().unwrap() = Some(attempt);
        let original = {
            let guard = control.attempt.lock().unwrap();
            std::ptr::from_ref(guard.as_ref().unwrap())
        };
        assert!(control.shutdown(Shutdown::Both).is_err());
        assert!(control.has_pending_read());
        {
            let guard = control.attempt.lock().unwrap();
            assert_eq!(std::ptr::from_ref(guard.as_ref().unwrap()), original);
        }
        fcntl_setfl(&control.stream, initial).unwrap(); // Exact test-owned recovery.
        control.shutdown(Shutdown::Both).unwrap();
        assert!(!control.has_pending_read());
        assert!(control
            .read_startup(&mut [0; 1], Instant::now() + MAX_WAIT)
            .is_err());
    }

    #[test]
    fn raw_controller_cancel_joins_reader_without_releasing_original_endpoint() {
        let (stream, _peer) = UnixStream::pair().unwrap();
        let control = RawControl::new(stream);
        let pin = fstat(&control.stream).unwrap();
        let flags = fcntl_getfl(&control.stream).unwrap();
        std::thread::scope(|scope| {
            let reader =
                scope.spawn(|| control.read_shared(&mut [0; 1], Instant::now() + MAX_WAIT));
            std::thread::sleep(Duration::from_millis(50));
            control.shutdown(Shutdown::Both).unwrap();
            assert_eq!(
                reader.join().unwrap().unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        });
        assert!(!control.has_pending_read());
        let held = fstat(&control.stream).unwrap();
        assert_eq!((held.st_dev, held.st_ino), (pin.st_dev, pin.st_ino));
        assert_eq!(fcntl_getfl(&control.stream).unwrap(), flags);
    }
}
