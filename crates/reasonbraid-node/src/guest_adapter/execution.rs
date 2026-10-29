//! Private owning execution scope; no SDK event is an owner.
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Intent only, never confirmed stop or cleanup.
#[derive(Clone)]
pub(super) struct Stop(Arc<AtomicBool>);
impl Stop {
    pub(super) fn requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Clone)]
pub(super) struct Control {
    start: mpsc::SyncSender<()>,
    claimed: Arc<AtomicBool>,
    stop: Stop,
}
impl Control {
    pub(super) fn start(&self) -> io::Result<()> {
        if self.claimed.swap(true, Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "start already claimed",
            ));
        }
        if self.stop.requested() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "execution stopped",
            ));
        }
        self.start.try_send(()).map_err(|error| {
            let kind = match error {
                mpsc::TrySendError::Full(_) => io::ErrorKind::WouldBlock,
                mpsc::TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe,
            };
            io::Error::new(kind, "execution start unavailable")
        })
    }

    pub(super) fn request_stop(&self) {
        self.stop.0.store(true, Ordering::SeqCst);
    }
}

/// A returned value, not a known goal, cleanup receipt or settlement permit.
#[derive(Debug)]
pub(super) enum Returned<T, R> {
    NotStarted(T),
    Value(R),
}

pub(super) struct SpawnError<T> {
    pub(super) error: io::Error,
    pub(super) owner: T,
}

type Entry<T, R> = Box<dyn FnOnce() -> Returned<T, R> + Send + 'static>;

/// Original input and result never belong to a cancelable observation future.
/// An unresolved worker keeps Drop/join pending; there is no detached fallback.
pub(super) struct Execution<T: Send + 'static, R: Send + 'static> {
    control: Control,
    thread: Option<JoinHandle<Returned<T, R>>>,
    joined: Option<thread::Result<Returned<T, R>>>,
}
impl<T: Send + 'static, R: Send + 'static> Execution<T, R> {
    pub(super) fn spawn(owner: T, run: fn(T, Stop) -> R) -> Result<Self, SpawnError<T>> {
        Self::spawn_with(owner, run, |entry| {
            thread::Builder::new()
                .name("rb-guest-fixture".into())
                .spawn(entry)
        })
    }

    fn spawn_with(
        owner: T,
        run: fn(T, Stop) -> R,
        spawn: impl FnOnce(Entry<T, R>) -> io::Result<JoinHandle<Returned<T, R>>>,
    ) -> Result<Self, SpawnError<T>> {
        let (start, receiver) = mpsc::sync_channel(1);
        let stop = Stop(Arc::new(AtomicBool::new(false)));
        let control = Control {
            start,
            claimed: Arc::new(AtomicBool::new(false)),
            stop: stop.clone(),
        };
        // std spawn consumes and drops its closure on failure. Keep the owner
        // in an independent handoff until the actual thread takes it.
        let handoff = Arc::new(Mutex::new(Some(owner)));
        let input = Arc::clone(&handoff);
        let entry = Box::new(move || {
            let owner = input
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take()
                .expect("original execution input retained");
            loop {
                if stop.requested() {
                    return Returned::NotStarted(owner);
                }
                match receiver.recv_timeout(Duration::from_millis(10)) {
                    Ok(()) if !stop.requested() => return Returned::Value(run(owner, stop)),
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Returned::NotStarted(owner);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                }
            }
        });
        match spawn(entry) {
            Ok(thread) => Ok(Self {
                control,
                thread: Some(thread),
                joined: None,
            }),
            Err(error) => {
                let owner = handoff
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .take()
                    .expect("failed spawn did not consume original input");
                Err(SpawnError { error, owner })
            }
        }
    }

    pub(super) fn control(&self) -> Control {
        self.control.clone()
    }

    /// Body-finished hint only. Native TLS destruction may still be running.
    pub(super) fn body_finished(&self) -> bool {
        self.joined.is_some() || self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }

    /// Blocking join keeps its actual result in this owner. Native panic stays
    /// a join error; it is not replaced by a successful result or cleanup fact.
    fn join(&mut self) -> &thread::Result<Returned<T, R>> {
        if self.joined.is_none() {
            let thread = self.thread.take().expect("original join handle retained");
            self.joined = Some(thread.join());
        }
        self.joined.as_ref().expect("actual join consumed")
    }

    pub(super) fn into_result(mut self) -> thread::Result<Returned<T, R>> {
        self.join();
        self.joined.take().expect("actual joined result retained")
    }
}
impl<T: Send + 'static, R: Send + 'static> Drop for Execution<T, R> {
    fn drop(&mut self) {
        self.control.request_stop();
        if self.thread.is_some() {
            self.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct TlsTail {
        entered: mpsc::SyncSender<()>,
        release: mpsc::Receiver<()>,
    }
    impl Drop for TlsTail {
        fn drop(&mut self) {
            self.entered.send(()).unwrap();
            self.release.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }
    thread_local! {
        static TAIL: RefCell<Option<TlsTail>> = const { RefCell::new(None) };
    }
    fn hold_thread_local_tail(tail: TlsTail, _stop: Stop) {
        TAIL.with(|held| *held.borrow_mut() = Some(tail));
    }

    #[test]
    fn body_finished_does_not_consume_join_or_thread_local_cleanup() {
        let (entered, observed) = mpsc::sync_channel(1);
        let (release, wait) = mpsc::sync_channel(1);
        let execution = Execution::spawn(
            TlsTail {
                entered,
                release: wait,
            },
            hold_thread_local_tail,
        )
        .unwrap_or_else(|_| panic!("spawn"));
        execution.control().start().unwrap();
        observed.recv_timeout(Duration::from_secs(5)).unwrap();
        let hinted = execution.body_finished();
        let no_join = execution.joined.is_none();
        let premature = thread::scope(|scope| {
            let (finished, done) = mpsc::sync_channel(1);
            let joiner = scope.spawn(move || {
                let result = execution.into_result();
                finished.send(result.is_ok()).unwrap();
            });
            let premature = done.recv_timeout(Duration::from_millis(20));
            let released = release.send(());
            let joined = done.recv_timeout(Duration::from_secs(5));
            let finished = joiner.join();
            released.unwrap();
            assert!(joined.unwrap());
            finished.unwrap();
            premature
        });
        assert!(
            hinted,
            "native body-finished flag precedes the blocked TLS tail"
        );
        assert!(no_join, "observing the hint must not consume native join");
        assert!(matches!(premature, Err(mpsc::RecvTimeoutError::Timeout)));
    }

    // Nonclone original input with observable ownership, not a fabricated Node.
    struct Original {
        dropped: Arc<AtomicBool>,
        entered: mpsc::SyncSender<()>,
        release: mpsc::Receiver<()>,
    }
    impl Drop for Original {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }
    fn run(owner: Original, stop: Stop) -> Original {
        owner.entered.send(()).unwrap();
        owner.release.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(stop.requested());
        owner
    }
    fn original() -> (
        Original,
        Arc<AtomicBool>,
        mpsc::Receiver<()>,
        mpsc::SyncSender<()>,
    ) {
        let dropped = Arc::new(AtomicBool::new(false));
        let (entered, receive) = mpsc::sync_channel(1);
        let (release, wait) = mpsc::sync_channel(1);
        (
            Original {
                dropped: dropped.clone(),
                entered,
                release: wait,
            },
            dropped,
            receive,
            release,
        )
    }

    #[test]
    fn joined_execution_retains_original_and_start_is_once_only() {
        let (owner, dropped, entered, release) = original();
        let mut execution = Execution::spawn(owner, run).unwrap_or_else(|_| panic!("spawn"));
        let control = execution.control();
        control.start().unwrap();
        entered.recv_timeout(Duration::from_secs(5)).unwrap();
        let duplicate = control.start().unwrap_err().kind();
        control.request_stop();
        let retained_before_release = !dropped.load(Ordering::SeqCst);
        release.send(()).unwrap();
        assert!(matches!(execution.join(), Ok(Returned::Value(_))));
        assert!(matches!(execution.join(), Ok(Returned::Value(_))));
        assert!(!dropped.load(Ordering::SeqCst));
        let actual = execution.into_result().unwrap();
        assert_eq!(duplicate, io::ErrorKind::AlreadyExists);
        assert!(retained_before_release);
        assert!(!dropped.load(Ordering::SeqCst));
        drop(actual);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn stopped_queued_execution_returns_untouched_original() {
        let (owner, dropped, entered, _release) = original();
        let execution = Execution::spawn(owner, run).unwrap_or_else(|_| panic!("spawn"));
        let control = execution.control();
        control.request_stop();
        assert_eq!(
            control.start().unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
        let actual = execution.into_result().unwrap();
        assert!(matches!(actual, Returned::NotStarted(_)));
        assert!(entered.try_recv().is_err());
        assert!(!dropped.load(Ordering::SeqCst));
        drop(actual);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn drop_waits_for_actual_thread_before_original_release() {
        let (owner, dropped, entered, release) = original();
        let execution = Execution::spawn(owner, run).unwrap_or_else(|_| panic!("spawn"));
        execution.control().start().unwrap();
        entered.recv_timeout(Duration::from_secs(5)).unwrap();
        let stop = execution.control().stop;
        let (premature, retained) = thread::scope(|scope| {
            let (dropping, observed) = mpsc::sync_channel(1);
            let (finished, done) = mpsc::sync_channel(1);
            let dropper = scope.spawn(move || {
                dropping.send(()).unwrap();
                drop(execution);
                finished.send(()).unwrap();
            });
            observed.recv_timeout(Duration::from_secs(5)).unwrap();
            let cut = std::time::Instant::now() + Duration::from_secs(5);
            while !stop.requested() && std::time::Instant::now() < cut {
                thread::yield_now();
            }
            let premature = done.recv_timeout(Duration::from_millis(20));
            let retained = !dropped.load(Ordering::SeqCst);
            let sent = release.send(());
            let finished = done.recv_timeout(Duration::from_secs(5));
            let joined = dropper.join();
            sent.unwrap();
            finished.unwrap();
            joined.unwrap();
            (premature, retained)
        });
        assert!(matches!(premature, Err(mpsc::RecvTimeoutError::Timeout)));
        assert!(retained);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn labeled_spawn_refusal_drops_closure_without_losing_original() {
        let (owner, dropped, entered, _release) = original();
        let refused = Execution::spawn_with(owner, run, |entry| {
            drop(entry); // The real spawn API consumes its closure on refusal.
            Err(io::Error::other("labeled spawn refusal"))
        });
        let error = match refused {
            Err(error) => error,
            Ok(_) => panic!("expected refusal"),
        };
        assert_eq!(error.error.to_string(), "labeled spawn refusal");
        assert!(entered.try_recv().is_err());
        assert!(!dropped.load(Ordering::SeqCst));
        drop(error.owner);
        assert!(dropped.load(Ordering::SeqCst));
    }
}
