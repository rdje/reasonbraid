//! Retain one actual future and its first result, independent of tick observers.
use super::MailboxHostError;
use std::sync::Arc;
use std::{future::Future, pin::Pin};

type Running<T> = Pin<Box<dyn Future<Output = Result<T, MailboxHostError>> + Send>>;
enum State<T> {
    Running(Running<T>),
    Finished(Result<T, Arc<MailboxHostError>>),
}
pub(super) struct Retained<T> {
    state: State<T>,
}
impl<T> Retained<T> {
    pub(super) fn new(
        future: impl Future<Output = Result<T, MailboxHostError>> + Send + 'static,
    ) -> Self {
        Self {
            state: State::Running(Box::pin(future)),
        }
    }
    pub(super) fn result(&self) -> Option<Result<&T, &MailboxHostError>> {
        match &self.state {
            State::Running(_) => None,
            State::Finished(result) => Some(result.as_ref().map_err(Arc::as_ref)),
        }
    }
    pub(super) fn error_arc(&self) -> Option<Arc<MailboxHostError>> {
        match &self.state {
            State::Finished(Err(error)) => Some(error.clone()),
            _ => None,
        }
    }
    pub(super) async fn wait(&mut self) -> Result<&T, &MailboxHostError> {
        if let State::Running(future) = &mut self.state {
            let result = future.as_mut().await;
            self.state = State::Finished(result.map_err(Arc::new));
        }
        match &self.state {
            State::Finished(result) => result.as_ref().map_err(Arc::as_ref),
            State::Running(_) => unreachable!("the awaited original result was retained"),
        }
    }
    pub(super) fn close_pending(&mut self) {
        if matches!(self.state, State::Running(_)) {
            self.state = State::Finished(Err(Arc::new(MailboxHostError::Closing)));
        }
    }
}
