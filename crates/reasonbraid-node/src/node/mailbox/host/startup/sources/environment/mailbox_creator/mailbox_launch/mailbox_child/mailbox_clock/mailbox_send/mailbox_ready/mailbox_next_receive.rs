//! Actual Ready-registered next read; root cleanup retains every native job.
use super::*;
use crate::{node::host_admission::MailboxNextFrameFamily, MailboxHostNextKind};
use std::io;

pub(super) struct NextSlot {
    after_calls: usize,
    received: AtomicBool,
    native: Job,
    kind: OnceLock<MailboxHostNextKind>,
}
#[cfg(test)]
pub(super) struct NativePause {
    arrived: tokio::sync::oneshot::Sender<()>,
    release: std::sync::mpsc::Receiver<()>,
}
impl PreparedMailboxHostReady {
    #[cfg(test)]
    pub(in crate::node::mailbox::host) fn pause_next_after_read_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        std::sync::mpsc::Sender<()>,
    ) {
        let (arrived, observed) = tokio::sync::oneshot::channel();
        let (release, waiting) = std::sync::mpsc::channel();
        let mut pause = self.slot.next_pause.lock().unwrap();
        assert!(pause.is_none());
        *pause = Some(NativePause {
            arrived,
            release: waiting,
        });
        (observed, release)
    }
    pub(in crate::node::mailbox::host) async fn receive_next_step(
        &self,
    ) -> Result<MailboxHostNextKind, MailboxHostError> {
        let child = &self.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::NextStepIncomplete)?;
            open(&child.slot)?;
            startup.startup.lifecycle.check_open()?;
            let after_calls = self.next_call_extent()?;
            let mut next = self
                .slot
                .next
                .lock()
                .map_err(|_| MailboxHostError::NextStepIncomplete)?;
            if next.iter().any(|slot| slot.after_calls == after_calls) {
                return Err(MailboxHostError::NextStepClaimed);
            }
            if after_calls > startup.host.context.hold.held.calls.min(8) as usize {
                return Err(MailboxHostError::CallCapacity);
            }
            let slot = Arc::new(NextSlot {
                after_calls,
                received: AtomicBool::new(false),
                native: OnceLock::new(),
                kind: OnceLock::new(),
            });
            next.push(slot.clone());
            slot
        };
        self.check_local().await?;
        let physical = child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        let cut = self.monotonic_deadline();
        let lifetime = startup.profile().call_lifetime();
        {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::NextStepIncomplete)?;
            open(&child.slot)?;
            startup.startup.lifecycle.check_open()?;
            let actual = physical.clone();
            #[cfg(test)]
            let pause = self.slot.next_pause.lock().unwrap().take();
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-next-frame", move || {
                    actual.receive_next_frame(cut, lifetime)?;
                    #[cfg(test)]
                    if let Some(pause) = pause {
                        let _ = pause.arrived.send(());
                        pause
                            .release
                            .recv_timeout(std::time::Duration::from_secs(5))
                            .map_err(io::Error::other)?;
                    }
                    Ok(())
                })
                .map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        let kind = match physical
            .next_frame_family()
            .map_err(MailboxHostError::Source)?
        {
            MailboxNextFrameFamily::Call => MailboxHostNextKind::Call,
            MailboxNextFrameFamily::Terminal => MailboxHostNextKind::Terminal,
        };
        slot.kind
            .set(kind)
            .map_err(|_| MailboxHostError::NextStepIncomplete)?;
        self.check_local().await?;
        {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::NextStepIncomplete)?;
            open(&child.slot)?;
            startup.startup.lifecycle.check_open()?;
            let next = self
                .slot
                .next
                .lock()
                .map_err(|_| MailboxHostError::NextStepIncomplete)?;
            if !next.iter().any(|actual| Arc::ptr_eq(actual, &slot)) {
                return Err(MailboxHostError::NextStepIncomplete);
            }
            if physical
                .next_frame_family()
                .map_err(MailboxHostError::Source)?
                != match kind {
                    MailboxHostNextKind::Call => MailboxNextFrameFamily::Call,
                    MailboxHostNextKind::Terminal => MailboxNextFrameFamily::Terminal,
                }
            {
                return Err(MailboxHostError::NextStepIncomplete);
            }
            slot.received.store(true, Ordering::Release);
        }
        Ok(kind)
    }
}
impl ReadySlot {
    pub(super) fn next_blocks_call(&self, after_calls: usize) -> Result<bool, MailboxHostError> {
        let next = self
            .next
            .lock()
            .map_err(|_| MailboxHostError::NextStepIncomplete)?;
        Ok(next
            .iter()
            .find(|slot| slot.after_calls == after_calls)
            .is_some_and(|slot| {
                !slot.received.load(Ordering::Acquire)
                    || slot.kind.get() != Some(&MailboxHostNextKind::Call)
            }))
    }
    pub(super) fn next_blocks_terminal(
        &self,
        after_calls: usize,
    ) -> Result<bool, MailboxHostError> {
        let next = self
            .next
            .lock()
            .map_err(|_| MailboxHostError::NextStepIncomplete)?;
        Ok(next
            .iter()
            .find(|slot| slot.after_calls == after_calls)
            .is_some_and(|slot| {
                !slot.received.load(Ordering::Acquire)
                    || slot.kind.get() != Some(&MailboxHostNextKind::Terminal)
            }))
    }
    fn next_snapshot(&self) -> (Vec<Arc<NextSlot>>, Option<Arc<io::Error>>) {
        match self.next.lock() {
            Ok(next) => (next.clone(), None),
            Err(poison) => (
                poison.into_inner().clone(),
                Some(Arc::new(io::Error::other(
                    "original mailbox next-read bookkeeping poisoned",
                ))),
            ),
        }
    }
    pub(super) async fn join_next_jobs(&self) -> Result<(), Arc<io::Error>> {
        let (next, poison) = self.next_snapshot();
        let mut result = poison.map_or(Ok(()), Err);
        for slot in next {
            if slot.native.get().is_some() {
                let joined = wait(&slot.native).await;
                result = result.and(joined);
            }
        }
        result
    }
    pub(super) fn next_jobs_joined(&self) -> bool {
        self.next_snapshot()
            .0
            .iter()
            .all(|slot| super::super::super::super::joined(&slot.native))
    }
}
