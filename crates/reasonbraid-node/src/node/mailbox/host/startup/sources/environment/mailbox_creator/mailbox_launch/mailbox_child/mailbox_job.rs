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
            }),
        })
    }

    pub(super) async fn wait(&self) -> Outcome {
        loop {
            let outcome = {
                let mut state = self.state.lock().map_err(|_| {
                    Arc::new(io::Error::other(
                        "original mailbox native job lock poisoned",
                    ))
                })?;
                if state.handle.as_ref().is_some_and(JoinHandle::is_finished) {
                    state.join(); // The actual thread has finished, never an awaited lock.
                }
                state.outcome.clone()
            };
            if let Some(outcome) = outcome {
                return outcome;
            }
            // No native mutex spans an await. Dropping this future leaves the
            // actual thread handle/result with the same original retained slot.
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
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
