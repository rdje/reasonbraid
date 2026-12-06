//! Scope each notification before it can consume space in a stream's queue.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

use tokio::sync::broadcast;
use uuid::Uuid;

use super::{ControlApiError, Notice};

const NOTICE_BUFFER: usize = 256;

struct Subscriber {
    tenant: String,
    role: String,
    sender: broadcast::Sender<Notice>,
}

impl Subscriber {
    fn receives(&self, id: Uuid, notice: &Notice) -> bool {
        match notice {
            Notice::MailFor(role) => self.role == *role,
            Notice::ReadReceipt(receipt) => self.role == receipt.sender_role,
            Notice::PeerNameChanged(peer) => self.tenant == peer.tenant_id,
            Notice::SubscriptionCheck { connection_id, .. }
            | Notice::UnreadReminder { connection_id, .. } => id == *connection_id,
            Notice::Resync => true,
        }
    }
}

type Subscribers = Mutex<HashMap<Uuid, Subscriber>>;

#[derive(Clone, Default)]
pub(super) struct Broker(Arc<Subscribers>);

pub(super) struct Subscription {
    pub id: Uuid,
    pub receiver: broadcast::Receiver<Notice>,
    subscribers: Weak<Subscribers>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(subscribers) = self.subscribers.upgrade() {
            if let Ok(mut subscribers) = subscribers.lock() {
                subscribers.remove(&self.id);
            }
        }
    }
}

impl Broker {
    pub fn subscribe(&self, tenant: &str, role: &str) -> Result<Subscription, ControlApiError> {
        let id = Uuid::now_v7();
        let (sender, receiver) = broadcast::channel(NOTICE_BUFFER);
        self.0
            .lock()
            .map_err(|_| ControlApiError::internal())?
            .insert(
                id,
                Subscriber {
                    tenant: tenant.to_owned(),
                    role: role.to_owned(),
                    sender,
                },
            );
        Ok(Subscription {
            id,
            receiver,
            subscribers: Arc::downgrade(&self.0),
        })
    }

    pub fn publish(&self, notice: Notice) -> bool {
        let Ok(subscribers) = self.0.lock() else {
            return false;
        };
        let mut delivered = false;
        for (&id, subscriber) in subscribers.iter() {
            if subscriber.receives(id, &notice) {
                delivered |= subscriber.sender.send(notice.clone()).is_ok();
            }
        }
        delivered
    }
}
