//! Retained native thread: cancellation loses neither its handle nor result.
use std::any::Any;
use std::io;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

type Outcome = Result<(), Arc<io::Error>>;

pub(super) struct NativeJob {
    state: Mutex<State>,
}
struct State {
    handle: Option<JoinHandle<io::Result<()>>>,
    outcome: Option<Outcome>,
    // Preserve an actual unexpected thread failure, not just its summary.
    panic: Option<Box<dyn Any + Send>>,
    poisoned: bool,
}

#[derive(Debug)]
struct PoisonedJob(Option<Arc<io::Error>>);
impl std::fmt::Display for PoisonedJob {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "original mailbox native job lock poisoned")?;
        if let Some(native) = &self.0 {
            write!(formatter, "; native job also failed: {native}")?;
        }
        Ok(())
    }
}
impl std::error::Error for PoisonedJob {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.as_ref().map(|native| native.as_ref() as _)
    }
}
impl State {
    fn join(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.outcome = Some(match handle.join() {
                Ok(result) => result.map_err(Arc::new),
                Err(payload) => {
                    self.panic = Some(payload);
                    Err(Arc::new(io::Error::other(
                        "original mailbox native job panicked",
                    )))
                }
            });
        }
    }
}
impl NativeJob {
    // Private callers supply only the fixed physical start or EOF/wait operation.
    // The closure retains no original Host/Startup/task-slot backreference.
    pub(super) fn spawn(
        name: &'static str,
        work: impl FnOnce() -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let handle = thread::Builder::new().name(name.into()).spawn(work)?;
        Ok(Self {
            state: Mutex::new(State {
                handle: Some(handle),
                outcome: None,
                panic: None,
                poisoned: false,
            }),
        })
    }

    pub(super) async fn wait(&self) -> Outcome {
        loop {
            let outcome = {
                let mut state = match self.state.lock() {
                    Ok(state) => state,
                    Err(error) => {
                        let mut state = error.into_inner();
                        state.poisoned = true;
                        state
                    }
                };
                if state.handle.as_ref().is_some_and(JoinHandle::is_finished) {
                    state.join(); // The actual thread has finished, never an awaited lock.
                }
                state.outcome.as_ref().map(|outcome| {
                    if state.poisoned {
                        Err(Arc::new(io::Error::other(PoisonedJob(
                            outcome.as_ref().err().cloned(),
                        ))))
                    } else {
                        outcome.clone()
                    }
                })
            };
            if let Some(outcome) = outcome {
                return outcome;
            }
            // No native mutex spans an await. Dropping this future leaves the
            // actual thread handle/result with the same original retained slot.
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
    pub(super) fn is_joined(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.handle.is_none() && state.outcome.is_some()
    }
}
impl Drop for NativeJob {
    fn drop(&mut self) {
        // Final exclusive Drop must also consume the actual thread; it cannot
        // detach a running native consumer or discard an unjoined handle.
        self.state
            .get_mut()
            .unwrap_or_else(|error| error.into_inner())
            .join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn poisoned_job_wait_still_consumes_actual_native_thread_before_returning_failure() {
        let (release, input) = std::sync::mpsc::channel();
        let job = NativeJob::spawn("rb-mailbox-poison-control", move || {
            input.recv().unwrap();
            Ok(())
        })
        .unwrap();
        std::thread::scope(|scope| {
            let fault = scope.spawn(|| {
                let _held = job.state.lock().unwrap();
                panic!("controlled native job bookkeeping poison");
            });
            assert!(fault.join().is_err());
        });
        let mut waiting = Box::pin(job.wait());
        let first = tokio::time::timeout(Duration::from_millis(10), &mut waiting).await;
        // Release before asserting so the original native job is always joined
        // by this test's exclusive Drop even when reproducing the old failure.
        release.send(()).unwrap();
        assert!(
            first.is_err(),
            "poison returned before the actual native thread ended"
        );
        let error = waiting.await.unwrap_err();
        assert!(error.to_string().contains("poison"));
        let state = job.state.lock().unwrap_or_else(|error| error.into_inner());
        assert!(state.handle.is_none());
        assert!(state.outcome.is_some());
        println!("mailbox poisoned-job witness: actual native thread remains held while paused despite poisoned bookkeeping; after release exact join consumed before conservative failure, no detached native consumer or successful cleanup inference");
    }
}
