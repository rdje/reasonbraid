//! Physical creator allocation and retained fixed builder; original binding is separate.
use std::io;
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;

use super::{refused, MailboxWorkerEnvironment};
use crate::node::host_admission::guest_control::SerialChannels;

pub(in crate::node) struct MailboxChannel {
    state: Mutex<ChannelState>,
}
struct ChannelState {
    channels: SerialChannels,
    command: Option<Command>,
    launch_attempted: bool,
    prepared: bool,
}
impl ChannelState {
    fn check(&self) -> io::Result<()> {
        if self.prepared {
            if self.command.is_none() || self.channels.has_stdin() {
                return Err(refused("original fixed mailbox builder missing"));
            }
            self.channels.check_preparation_resources()
        } else {
            self.channels.check_preparation()
        }
    }
}
impl MailboxChannel {
    pub(in crate::node) fn create(original_calls: u64, cut: Instant) -> io::Result<Self> {
        remaining(cut)?;
        let channels = SerialChannels::create(Some(original_calls))?;
        channels.check_preparation()?;
        let owner = Self {
            state: Mutex::new(ChannelState {
                channels,
                command: None,
                launch_attempted: false,
                prepared: false,
            }),
        };
        owner.check(cut)?;
        Ok(owner)
    }
    pub(in crate::node) fn check(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        self.state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?
            .check()?;
        remaining(cut)
    }
    pub(in crate::node) fn capacity(&self) -> io::Result<usize> {
        let state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        state.check()?;
        Ok(state.channels.capacity())
    }
    pub(in crate::node) fn prepare_launch(
        &self,
        environment: &MailboxWorkerEnvironment,
        cut: Instant,
    ) -> io::Result<()> {
        remaining(cut)?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if std::mem::replace(&mut state.launch_attempted, true) {
            return Err(refused("original mailbox launch builder already claimed"));
        }
        state.channels.check_preparation()?;
        state.command = Some(environment.fixed_command(cut)?);
        let stdin = state.channels.take_stdin()?;
        state
            .command
            .as_mut()
            .expect("fixed builder installed before stdio move")
            .stdin(stdin);
        state.prepared = true;
        state.check()?;
        remaining(cut)
    }
    pub(in crate::node) fn check_launch(&self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        let state = self
            .state
            .lock()
            .map_err(|_| refused("original mailbox channel lock poisoned"))?;
        if !state.prepared {
            return Err(refused("original mailbox launch builder incomplete"));
        }
        state.check()?;
        remaining(cut)
    }
    #[cfg(test)]
    pub(in crate::node) fn set_inheritable_for_test(&self, inheritable: bool) {
        self.state
            .lock()
            .unwrap()
            .channels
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

    #[test]
    fn fixed_mailbox_builder_retains_original_stdin_after_native_spawn_error_until_cleanup() {
        let cut = Instant::now() + Duration::from_secs(5);
        let environment = MailboxWorkerEnvironment::open(cut).unwrap();
        let channel = MailboxChannel::create(1, cut).unwrap();
        assert!(channel.check_launch(cut).is_err());
        channel.prepare_launch(&environment, cut).unwrap();
        assert!(channel.prepare_launch(&environment, cut).is_err());
        channel.check_launch(cut).unwrap();
        channel.check(cut).unwrap();
        assert_eq!(channel.capacity().unwrap(), 1);
        let mut state = channel.state.lock().unwrap();
        assert!(!state.channels.has_stdin());
        assert!(state.channels.check_preparation().is_err());
        state.channels.assert_stdin_peer_for_test(true);
        // Native ownership control only: inject an impossible cwd into this
        // private builder to exercise actual OS spawn failure, not a Node API.
        let missing = reasonbraid_core::repository_root()
            .unwrap()
            .join(environment.relative())
            .join("missing-spawn-cwd");
        assert!(!missing.exists());
        state.command.as_mut().unwrap().current_dir(missing);
        let mut child = None;
        let result =
            crate::node::host_admission::control::spawn_command(&mut state.command, &mut child);
        if result.is_ok() {
            state.channels.cancel().unwrap();
            child.as_mut().unwrap().wait().unwrap();
            panic!("injected missing cwd unexpectedly started a child");
        }
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(child.is_none());
        assert!(state.command.is_some());
        state.channels.assert_stdin_peer_for_test(true);
        state.command.take(); // Exclusive native control cleanup after failed spawn.
        state.channels.assert_stdin_peer_for_test(false);
        println!("mailbox builder witness: fixed actual builder retains original moved stdin through native missing-cwd spawn failure; no child returned, actual peer stays open until builder cleanup then EOF. Injected native ownership control only, no mailbox startup/Ready/Call or paid permission");
    }
}
