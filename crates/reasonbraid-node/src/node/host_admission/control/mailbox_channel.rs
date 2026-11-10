//! Physical creator allocation only; original mailbox/environment binding is separate.
use std::io;
use std::sync::Mutex;
use std::time::Instant;

use super::refused;
use crate::node::host_admission::guest_control::SerialChannels;

pub(in crate::node) struct MailboxChannel {
    channels: Mutex<SerialChannels>,
}
impl MailboxChannel {
    pub(in crate::node) fn create(original_calls: u64, cut: Instant) -> io::Result<Self> {
        remaining(cut)?;
        let channels = SerialChannels::create(Some(original_calls))?;
        channels.check_preparation()?;
        let owner = Self {
            channels: Mutex::new(channels),
        };
        owner.check(cut)?;
        Ok(owner)
    }
    pub(in crate::node) fn check(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        self.channels
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?
            .check_preparation()?;
        remaining(cut)
    }
    pub(in crate::node) fn capacity(&self) -> io::Result<usize> {
        let channels = self
            .channels
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        channels.check_preparation()?;
        Ok(channels.capacity())
    }
    #[cfg(test)]
    pub(in crate::node) fn set_inheritable_for_test(&self, inheritable: bool) {
        self.channels
            .lock()
            .unwrap()
            .set_preparation_inheritable_for_test(inheritable);
    }
}
fn remaining(cut: Instant) -> io::Result<()> {
    if Instant::now() >= cut {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "original mailbox channel cut expired",
        ));
    }
    Ok(())
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn mailbox_creator_channels_hold_bounded_untouched_original_resources_and_cut() {
        let cut = Instant::now() + Duration::from_secs(5);
        for (calls, expected) in [(1, 1), (8, 8), (u64::MAX, 8)] {
            let channel = MailboxChannel::create(calls, cut).unwrap();
            assert_eq!(channel.capacity().unwrap(), expected);
            channel.check(cut).unwrap();
            channel.set_inheritable_for_test(true);
            assert!(channel.check(cut).is_err());
            assert!(channel.capacity().is_err());
            channel.set_inheritable_for_test(false);
            channel.check(cut).unwrap();
            assert!(channel.check(Instant::now()).is_err());
        }
        assert!(MailboxChannel::create(0, cut).is_err());
        assert!(MailboxChannel::create(1, Instant::now()).is_err());
    }
}
