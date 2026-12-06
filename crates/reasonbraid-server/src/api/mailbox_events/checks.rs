//! On-demand checks for one opted-in mailbox event connection.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use serde::Serialize;
use tokio::{
    sync::oneshot,
    time::{timeout_at, Instant},
};
use uuid::Uuid;

use super::ControlApiError;

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Default)]
pub(super) struct Registry(Arc<Mutex<HashMap<Uuid, Connection>>>);

struct Connection {
    tenant: String,
    role: String,
    request: Option<Request>,
}

struct Request {
    id: Uuid,
    deadline: Instant,
    answer: oneshot::Sender<()>,
}

pub(super) struct Subscription {
    id: Uuid,
    registry: Registry,
}

impl Subscription {
    pub fn has_pending(&self, check_id: Uuid) -> bool {
        self.registry.0.lock().is_ok_and(|connections| {
            connections
                .get(&self.id)
                .and_then(|connection| connection.request.as_ref())
                .is_some_and(|request| request.id == check_id && request.deadline > Instant::now())
        })
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Ok(mut connections) = self.registry.0.lock() {
            connections.remove(&self.id);
        }
    }
}

pub(super) enum Start {
    Unavailable,
    Busy,
    Pending(Pending),
}

#[derive(PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Outcome {
    Unavailable,
    Busy,
    Responsive,
    TimedOut,
}

pub(super) struct Pending {
    pub connection: Uuid,
    pub id: Uuid,
    deadline: Instant,
    answer: oneshot::Receiver<()>,
    registry: Registry,
}

impl Pending {
    pub async fn wait(mut self) -> Outcome {
        match timeout_at(self.deadline, &mut self.answer).await {
            Ok(Ok(())) => Outcome::Responsive,
            Ok(Err(_)) => Outcome::Unavailable,
            Err(_) => Outcome::TimedOut,
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Ok(mut connections) = self.registry.0.lock() {
            if let Some(connection) = connections.get_mut(&self.connection) {
                if connection
                    .request
                    .as_ref()
                    .is_some_and(|request| request.id == self.id)
                {
                    connection.request = None;
                }
            }
        }
    }
}

impl Registry {
    fn connections(&self) -> Result<MutexGuard<'_, HashMap<Uuid, Connection>>, ControlApiError> {
        self.0.lock().map_err(|_| ControlApiError::internal())
    }

    pub fn recipients(&self) -> Result<HashSet<(String, String)>, ControlApiError> {
        Ok(self
            .connections()?
            .values()
            .map(|connection| (connection.tenant.clone(), connection.role.clone()))
            .collect())
    }

    pub fn is_connected(&self, id: Uuid) -> Result<bool, ControlApiError> {
        Ok(self.connections()?.contains_key(&id))
    }

    pub fn subscribe(
        &self,
        id: Uuid,
        tenant: &str,
        role: &str,
    ) -> Result<Subscription, ControlApiError> {
        self.connections()?.insert(
            id,
            Connection {
                tenant: tenant.to_owned(),
                role: role.to_owned(),
                request: None,
            },
        );
        Ok(Subscription {
            id,
            registry: self.clone(),
        })
    }

    pub fn start(&self, tenant: &str, role: &str) -> Result<Start, ControlApiError> {
        let mut connections = self.connections()?;
        let Some((&connection_id, connection)) = connections
            .iter_mut()
            .filter(|(_, connection)| connection.tenant == tenant && connection.role == role)
            .max_by_key(|(id, _)| **id)
        else {
            return Ok(Start::Unavailable);
        };
        let now = Instant::now();
        if connection
            .request
            .as_ref()
            .is_some_and(|request| request.deadline > now)
        {
            return Ok(Start::Busy);
        }
        let (send_answer, answer) = oneshot::channel();
        let id = Uuid::now_v7();
        let deadline = now + CHECK_TIMEOUT;
        connection.request = Some(Request {
            id,
            deadline,
            answer: send_answer,
        });
        Ok(Start::Pending(Pending {
            connection: connection_id,
            id,
            deadline,
            answer,
            registry: self.clone(),
        }))
    }

    pub fn answer(
        &self,
        tenant: &str,
        role: &str,
        check_id: Uuid,
    ) -> Result<bool, ControlApiError> {
        let mut connections = self.connections()?;
        let now = Instant::now();
        let request = connections
            .values_mut()
            .filter(|connection| connection.tenant == tenant && connection.role == role)
            .find_map(|connection| {
                if connection
                    .request
                    .as_ref()
                    .is_some_and(|request| request.id == check_id && request.deadline > now)
                {
                    connection.request.take()
                } else {
                    None
                }
            });
        Ok(request.is_some_and(|request| request.answer.send(()).is_ok()))
    }
}
