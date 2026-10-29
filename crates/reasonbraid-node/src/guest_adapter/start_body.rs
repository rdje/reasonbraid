//! Private fixed start body shared by original fixture/task attachments.
use std::future::Future;
use std::io;

use super::execution::Stop;
use chrono::{DateTime, Utc};

// The private module admits only these original owner types, never a caller
// function, copied scope, runtime selector or reconstructed attachment.
pub(super) trait Attachment {
    fn deadline(&self) -> DateTime<Utc>;
    fn begin(&mut self) -> impl Future<Output = ()>;
}
impl Attachment for crate::GuestFixtureAttachment {
    fn deadline(&self) -> DateTime<Utc> {
        self.run().deadline()
    }
    async fn begin(&mut self) {
        crate::GuestFixtureAttachment::begin(self).await;
    }
}
impl Attachment for crate::GuestTaskAttachment {
    fn deadline(&self) -> DateTime<Utc> {
        self.run().deadline()
    }
    async fn begin(&mut self) {
        crate::GuestTaskAttachment::begin(self).await;
    }
}

pub(super) fn start_original<A: Attachment>(
    mut attachment: A,
    stop: Stop,
) -> (A, Option<io::Error>) {
    if stop.requested() {
        return (attachment, None);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let error = match runtime {
        Err(error) => Some(error),
        Ok(runtime) => {
            if stop.requested() {
                return (attachment, None);
            }
            // Preserve the original absolute cut, including queued time. The
            // timeout borrows the attachment, which remains on this own stack.
            let remaining = (attachment.deadline() - Utc::now())
                .to_std()
                .unwrap_or_default();
            runtime.block_on(async {
                tokio::time::timeout(remaining, attachment.begin())
                    .await
                    .err()
                    .map(|_| {
                        io::Error::new(io::ErrorKind::TimedOut, "original host start cut expired")
                    })
            })
        }
    };
    (attachment, error)
}
