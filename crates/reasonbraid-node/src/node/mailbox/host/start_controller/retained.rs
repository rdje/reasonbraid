//! Retain one actual future and its first result, independent of tick observers.
use super::MailboxHostError;
use std::sync::Arc;
use std::{future::Future, pin::Pin};

type Running<T> = Pin<Box<dyn Future<Output = Result<T, MailboxHostError>> + Send>>;
enum State<T> {
    Running(Running<T>),
    Finished(Result<T, Arc<MailboxHostError>>),
}
pub(in crate::node::mailbox) struct Retained<T> {
    state: State<T>,
}
impl<T> Retained<T> {
    pub(in crate::node::mailbox) fn new(
        future: impl Future<Output = Result<T, MailboxHostError>> + Send + 'static,
    ) -> Self {
        Self {
            state: State::Running(Box::pin(future)),
        }
    }
    pub(in crate::node::mailbox) fn result(&self) -> Option<Result<&T, &MailboxHostError>> {
        match &self.state {
            State::Running(_) => None,
            State::Finished(result) => Some(result.as_ref().map_err(Arc::as_ref)),
        }
    }
    pub(in crate::node::mailbox) fn error_arc(&self) -> Option<Arc<MailboxHostError>> {
        match &self.state {
            State::Finished(Err(error)) => Some(error.clone()),
            _ => None,
        }
    }
    pub(in crate::node::mailbox) async fn wait(&mut self) -> Result<&T, &MailboxHostError> {
        if let State::Running(future) = &mut self.state {
            let result = future.as_mut().await;
            self.state = State::Finished(result.map_err(Arc::new));
        }
        match &self.state {
            State::Finished(result) => result.as_ref().map_err(Arc::as_ref),
            State::Running(_) => unreachable!("the awaited original result was retained"),
        }
    }
    pub(in crate::node::mailbox) fn close_pending(&mut self) {
        if matches!(self.state, State::Running(_)) {
            self.state = State::Finished(Err(Arc::new(MailboxHostError::Closing)));
        }
    }
}
