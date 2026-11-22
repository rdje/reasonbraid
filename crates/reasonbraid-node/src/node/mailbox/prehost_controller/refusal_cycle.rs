//! Original local refusal APIs retain their actual owners and first choice.
use super::*;
use crate::MailboxBeforeDispatchReason;

async fn close_actual(
    node: Node,
    original: Arc<RetainedMailboxOriginal>,
    host: Option<MailboxHostAttachment>,
) -> Result<Refusal, MailboxHostError> {
    // Select only a real alias on this exact Original, never a row/ID owner.
    let host = match host {
        Some(host) => Some(host),
        None => original.retained_host().await,
    };
    let reason = MailboxBeforeDispatchReason::LocalAdmissionRefused;
    if let Some(host) = host {
        let saved = match node.record_mailbox_host_unused(&host, reason).await {
            Ok(saved) => saved,
            // The original unknown API independently checks Dispatched or the
            // exact first frozen choice. This error alone grants no outcome.
            Err(MailboxHostError::UnusedUnavailable) => {
                node.record_mailbox_host_unknown(&host).await?
            }
            Err(error) => return Err(error),
        };
        Ok(Refusal {
            owner: Some(RefusalOwner::Host(Arc::new(host))),
            saved,
        })
    } else {
        let closed = node
            .close_mailbox_original_before_dispatch(&original, reason)
            .await
            .map_err(|error| MailboxHostError::Closure(Box::new(error)))?;
        let saved = closed.saved_report().clone();
        Ok(Refusal {
            owner: Some(RefusalOwner::Closed(Arc::new(closed))),
            saved,
        })
    }
}

impl MailboxCycleController {
    /// First local report after original closure or actual hosted root cleanup.
    /// This is DATA, never central acceptance, credit or retirement proof.
    pub fn result(&self) -> Option<&MailboxSavedReport> {
        if let Some(hosted) = &self.hosted {
            return hosted.result();
        }
        self.refusal_joined
            .then(|| &self.refusal.as_ref().unwrap().saved)
    }

    /// Borrow the actual never-hosted closure for explicit delivery/retirement.
    /// No stored report or phase can construct this handle.
    /// Observed successful finish releases it; this getter then returns None.
    pub fn closed_original(&self) -> Option<&ClosedMailboxOriginal> {
        match self.refusal.as_ref()?.owner.as_ref()? {
            RefusalOwner::Closed(closed) => Some(closed),
            RefusalOwner::Host(_) => None,
        }
    }

    /// Borrow the actual attached refusal owner, not a report-derived host.
    /// Observed successful finish releases this alias too.
    pub fn refusal_host(&self) -> Option<&MailboxHostAttachment> {
        match self.refusal.as_ref()?.owner.as_ref()? {
            RefusalOwner::Host(host) => Some(host),
            RefusalOwner::Closed(_) => None,
        }
    }

    /// Progress actual setup and hosted work, or close its first setup refusal
    /// through the original native API. Canceled observers retain the same SQL
    /// closure future. Only a finished closure error retries that API, never a
    /// producer. Setup's first native failure stays unchanged.
    ///
    /// Save the actual unused report before closing registration. Once saved,
    /// retry only cleanup; re-entering unused persistence after that close would
    /// violate its never-registered proof. Cleanup cancellation retains native
    /// owners on this exact host and the same cleanup API can resume them.
    pub async fn progress(&mut self) -> Result<&MailboxSavedReport, &MailboxHostError> {
        if self.preparation.is_some() {
            let _ = self.prepare().await;
        }
        if self.hosted.is_none() {
            return self.progress_refusal().await;
        }
        self.hosted
            .as_mut()
            .expect("prepared hosted controller")
            .progress()
            .await
    }

    async fn progress_refusal(&mut self) -> Result<&MailboxSavedReport, &MailboxHostError> {
        self.last_error = None;
        if self.refusal.is_none() {
            if self.refusal_pending.is_none() {
                let original = self
                    .original
                    .as_ref()
                    .expect("actual refused input")
                    .clone();
                self.refusal_pending = Some(Box::pin(close_actual(
                    self.node.clone(),
                    original,
                    self.refused_host.take(),
                )));
            }
            let result = self.refusal_pending.as_mut().unwrap().as_mut().await;
            self.refusal_pending = None;
            match result {
                Ok(refusal) => self.refusal = Some(refusal),
                Err(error) => {
                    self.last_error = Some(Arc::new(error));
                    return Err(self.last_error.as_deref().unwrap());
                }
            }
        }
        if !self.refusal_joined {
            if let RefusalOwner::Host(host) = self
                .refusal
                .as_ref()
                .unwrap()
                .owner
                .as_ref()
                .expect("actual refusal owner before completed retirement")
            {
                if let Err(error) = host.finish_local_startup_cleanup().await {
                    self.last_error = Some(Arc::new(error));
                    return Err(self.last_error.as_deref().unwrap());
                }
            }
            self.refusal_joined = true;
        }
        Ok(self
            .result()
            .expect("first actual report and closure/root join"))
    }
}
