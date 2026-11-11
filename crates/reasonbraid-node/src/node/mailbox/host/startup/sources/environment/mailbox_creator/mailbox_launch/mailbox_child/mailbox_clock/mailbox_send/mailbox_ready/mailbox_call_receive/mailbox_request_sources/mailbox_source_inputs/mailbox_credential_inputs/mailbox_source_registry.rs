//! Original credential-owned registry. Native jobs retain only terminal guards.
use super::mailbox_source_jobs::MailboxSourceJobs;
use super::{CredentialCell, WorkerSources};
use crate::node::host_admission::{MailboxSourceBuilder, MailboxSourceEndpoint};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard};

type Outcome<T> = Result<T, Arc<io::Error>>;
pub(super) struct SourceRegistry {
    state: Mutex<State>,
    key: Arc<CredentialCell>,
}
struct State {
    attempted: bool,
    closing: bool,
    jobs: Option<Outcome<Arc<MailboxSourceJobs>>>,
    first: Option<Arc<io::Error>>,
}
/// Unreissuable original claim across preparation waits. No Clone/serde/data
/// constructor; neither this claim nor its registry travels to a native thread.
pub(super) struct SourceClaim {
    registry: Arc<SourceRegistry>,
}
impl SourceRegistry {
    pub(super) fn new(key: Arc<CredentialCell>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                attempted: false,
                closing: false,
                jobs: None,
                first: None,
            }),
            key,
        })
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(state) => state,
            Err(poison) => {
                let mut state = poison.into_inner();
                state.closing = true;
                if state.first.is_none() {
                    state.first = state.jobs.as_ref().and_then(|entry| match entry {
                        Ok(jobs) => jobs.process().first_error(),
                        Err(error) => Some(error.clone()),
                    });
                }
                state.first.get_or_insert_with(|| {
                    Arc::new(io::Error::other("original source registry poisoned"))
                });
                state
            }
        }
    }
    pub(super) fn claim(self: &Arc<Self>) -> Outcome<SourceClaim> {
        let mut state = self.lock();
        if let Some(error) = &state.first {
            return Err(error.clone());
        }
        if state.closing {
            return Err(Arc::new(io::Error::other(
                "original source registry closed",
            )));
        }
        if state.attempted {
            return Err(Arc::new(io::Error::other(
                "original source registry already claimed",
            )));
        }
        state.attempted = true; // Before any caller wait; never reset on claim Drop.
        Ok(SourceClaim {
            registry: self.clone(),
        })
    }
    pub(super) fn check_key(&self, key: &Arc<CredentialCell>) -> Outcome<()> {
        if !Arc::ptr_eq(&self.key, key) {
            return Err(Arc::new(io::Error::new(
                io::ErrorKind::InvalidData,
                "original registry key cell required",
            )));
        }
        Ok(())
    }
    pub(super) fn check_actual(
        &self,
        key: &Arc<CredentialCell>,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Outcome<()> {
        self.check_key(key)?;
        let state = self.lock();
        if let Some(error) = &state.first {
            return Err(error.clone());
        }
        if state.closing {
            return Err(Arc::new(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        match &state.jobs {
            Some(Ok(actual)) if Arc::ptr_eq(actual, jobs) => Ok(()),
            _ => Err(Arc::new(io::Error::new(
                io::ErrorKind::InvalidData,
                "same original retained source job required",
            ))),
        }
    }
    pub(super) fn retained(&self) -> Option<Arc<MailboxSourceJobs>> {
        self.lock()
            .jobs
            .as_ref()
            .and_then(|entry| entry.as_ref().ok().cloned())
    }
    /// Stop all original admission/EOF synchronously. Does not assert a join,
    /// retire key storage or turn an incomplete claim into unused permission.
    pub(super) fn request_stop(&self) -> Outcome<()> {
        let mut state = self.lock();
        state.closing = true;
        self.key.stop();
        if let Some(Ok(jobs)) = &state.jobs {
            let stopped = jobs.request_stop();
            if let Err(error) = stopped {
                state.first.get_or_insert(error);
            }
        }
        state
            .first
            .as_ref()
            .map_or(Ok(()), |error| Err(error.clone()))
    }
    pub(super) async fn cleanup(&self) -> Outcome<()> {
        let _ = self.request_stop();
        let entry = self.lock().jobs.clone(); // No registry mutex across await.
        let result = match entry {
            Some(Ok(jobs)) => jobs.cleanup().await,
            Some(Err(error)) => Err(error),
            None => Ok(()), // Confirmed no job constructed, not an unused grant.
        };
        let mut state = self.lock();
        if let Err(error) = result {
            state.first.get_or_insert(error);
        }
        state
            .first
            .as_ref()
            .map_or(Ok(()), |error| Err(error.clone()))
    }
    pub(super) fn cleanup_joined(&self) -> bool {
        let state = self.lock();
        state.closing
            && match &state.jobs {
                Some(Ok(jobs)) => jobs.cleanup_joined(),
                Some(Err(_)) | None => true, // No source job was constructed.
            }
    }
    #[cfg(test)]
    pub(super) fn retained_for_control(&self) -> Option<Arc<MailboxSourceJobs>> {
        self.retained()
    }
}
impl SourceClaim {
    /// Only this original opaque claim can build the fixed jobs. Caller cannot
    /// store a supplied job/Child or select a key cell. Retain before returning
    /// to any caller start/wait, including failed physical construction.
    pub(super) fn prepare(
        self,
        builder: MailboxSourceBuilder,
        endpoint: Arc<MailboxSourceEndpoint>,
        files: Arc<WorkerSources>,
    ) -> Outcome<Arc<MailboxSourceJobs>> {
        let mut state = self.registry.lock();
        if let Some(error) = &state.first {
            return Err(error.clone());
        }
        if state.closing {
            return Err(Arc::new(io::Error::other(
                "original source registry closed",
            )));
        }
        if state.jobs.is_some() {
            return Err(Arc::new(io::Error::other(
                "original source jobs already retained",
            )));
        }
        let made = MailboxSourceJobs::prepare(builder, endpoint, files, self.registry.key.clone())
            .map_err(Arc::new);
        if let Err(error) = &made {
            state.first = Some(error.clone());
        }
        state.jobs = Some(made.clone());
        made
    }
}
impl Drop for SourceRegistry {
    fn drop(&mut self) {
        let _ = self.request_stop();
        // The registry never detaches a native handle. Its retained jobs (and
        // any live internal alias) still own both actual handles/terminal guards;
        // coordinated cleanup consumes them before original key retirement.
    }
}
