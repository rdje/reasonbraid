//! Observe the owner of a managed loopback instance without relying on mail delivery.

use super::{events::can_reconnect, MailboxIdentity};
use crate::{ApiClient, CliError, PrincipalRef, PRINCIPAL_HEADER};
use reqwest::{StatusCode, Url};
use rustix::{
    fs::{self, FlockOperation, Mode, OFlags},
    process::geteuid,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::time;

const LEASE_HEADER: &str = "x-reasonbraid-local-instance-lease";
const IDENTITY_WAIT: Duration = Duration::from_secs(2);
const IDENTITY_RETRY: Duration = Duration::from_secs(1);

pub(super) struct InstanceLifetime {
    owner: File,
    attachment: File,
    endpoint: PathBuf,
}

#[derive(Deserialize)]
struct RuntimeIdentity {
    port: u16,
    tenant_id: String,
}

pub(super) enum InstanceObservation {
    Unconfirmed,
    Independent,
    Attached(InstanceLifetime),
    Stopped,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum InstanceAttachment {
    Unconfirmed,
    Independent,
    Attached,
}

impl InstanceObservation {
    async fn discover(api: &ApiClient, role: &PrincipalRef) -> Result<Self, CliError> {
        let endpoint = Url::parse(&api.base)
            .map_err(|_| CliError::usage("The mailbox server address is invalid.".into()))?;
        if endpoint.scheme() != "http" || endpoint.host_str() != Some("127.0.0.1") {
            return Ok(Self::Independent);
        }
        let request = api
            .http
            .get(format!("{}/v1/messages/identity", api.base))
            .header(PRINCIPAL_HEADER, &role.id)
            .send();
        let Ok(Ok(response)) = time::timeout(IDENTITY_WAIT, request).await else {
            return Ok(Self::Unconfirmed);
        };
        let status = response.status();
        if status.is_server_error()
            || matches!(
                status,
                StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
            )
        {
            return Ok(Self::Unconfirmed);
        }
        let Some(header) = response.headers().get(LEASE_HEADER) else {
            return Ok(Self::Independent);
        };
        let owner = header
            .to_str()
            .ok()
            .and_then(|value| Url::parse(value).ok())
            .and_then(|url| url.to_file_path().ok())
            .ok_or_else(invalid_lease)?;
        let response = match time::timeout(IDENTITY_WAIT, api.parse(response)).await {
            Err(_) => return Ok(Self::Unconfirmed),
            Ok(Err(error)) if can_reconnect(&error) => return Ok(Self::Unconfirmed),
            Ok(result) => result?,
        };
        let identity: MailboxIdentity =
            serde_json::from_value(response).map_err(|_| invalid_lease())?;
        if identity.principal_id != role.id
            || role
                .tenant
                .as_deref()
                .is_some_and(|tenant| tenant != identity.tenant_id)
        {
            return Err(invalid_lease());
        }
        InstanceLifetime::open(owner, endpoint.port_or_known_default(), &identity.tenant_id)
    }

    pub(super) async fn watch_shutdown(
        &mut self,
        api: &ApiClient,
        role: &PrincipalRef,
        on_running: impl FnOnce(InstanceAttachment),
    ) -> Result<(), CliError> {
        while matches!(self, Self::Unconfirmed) {
            *self = Self::discover(api, role).await?;
            if matches!(self, Self::Unconfirmed) {
                time::sleep(IDENTITY_RETRY).await;
            }
        }
        if matches!(self, Self::Stopped) {
            return Ok(());
        }
        let instance = match self {
            Self::Attached(instance) => Some(&*instance),
            _ => None,
        };
        on_running(if instance.is_some() {
            InstanceAttachment::Attached
        } else {
            InstanceAttachment::Independent
        });
        wait_for_shutdown(instance).await
    }
}

impl InstanceLifetime {
    pub(super) fn endpoint(&self) -> &Path {
        &self.endpoint
    }

    pub(super) fn attachment_stdin(&self) -> Result<Stdio, CliError> {
        // The child's copy keeps the shared lock held before it can open its
        // own lifetime. Its native subprocess receives a separate stdin.
        self.attachment
            .try_clone()
            .map(Stdio::from)
            .map_err(lease_error)
    }

    pub(super) async fn observe(
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<Option<Self>, CliError> {
        match InstanceObservation::discover(api, role).await? {
            InstanceObservation::Attached(instance) => Ok(Some(instance)),
            InstanceObservation::Independent => Ok(None),
            InstanceObservation::Stopped => Err(CliError::state(
                "The local ReasonBraid instance has already stopped.".into(),
            )),
            InstanceObservation::Unconfirmed => Err(CliError::state(
                "Could not confirm the local ReasonBraid instance's lifetime. Try again when the server responds.".into(),
            )),
        }
    }

    fn open(
        owner: PathBuf,
        port: Option<u16>,
        tenant: &str,
    ) -> Result<InstanceObservation, CliError> {
        let runtime = owner.parent().ok_or_else(invalid_lease)?;
        let target = runtime.parent().ok_or_else(invalid_lease)?;
        let root = target.parent().ok_or_else(invalid_lease)?;
        if owner.file_name().and_then(|name| name.to_str()) != Some("launcher-lifetime")
            || target.file_name().and_then(|name| name.to_str()) != Some("target")
            || !runtime
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix("dev-runtime."))
                .is_some_and(|suffix| {
                    suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
                })
            || !root.join("crates/reasonbraid-cli/Cargo.toml").is_file()
        {
            return Err(invalid_lease());
        }
        let control = runtime.join("reload");
        if control.canonicalize().map_err(lease_error)? != control {
            return Err(invalid_lease());
        }
        let device = root.metadata().map_err(lease_error)?.dev();
        let record = open_private(&control.join("instance.json"), device)?;
        if !record.metadata().map_err(lease_error)?.is_file() {
            return Err(invalid_lease());
        }
        let identity: RuntimeIdentity =
            serde_json::from_reader(record.take(2048)).map_err(|_| invalid_lease())?;
        if Some(identity.port) != port || identity.tenant_id != tenant {
            // A relay can forward the header at a different origin.
            return Ok(InstanceObservation::Independent);
        }
        let attachment = open_private(&runtime.join("mailbox-attachments.lock"), device)?;
        if !attachment.metadata().map_err(lease_error)?.is_file() {
            return Err(invalid_lease());
        }
        let pipe = open_private(&owner, device)?;
        if !pipe.metadata().map_err(lease_error)?.file_type().is_fifo() {
            return Err(invalid_lease());
        }
        let locked = fs::flock(&attachment, FlockOperation::NonBlockingLockShared);
        // The launcher closes the pipe before taking the exclusive drain lock.
        if owner_closed(&pipe)? {
            return Ok(InstanceObservation::Stopped);
        }
        locked.map_err(lease_error)?;
        Ok(InstanceObservation::Attached(Self {
            owner: pipe,
            attachment,
            endpoint: owner,
        }))
    }
}

fn open_private(path: &Path, device: u64) -> Result<File, CliError> {
    let file = File::from(
        fs::open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(lease_error)?,
    );
    let metadata = file.metadata().map_err(lease_error)?;
    if metadata.uid() != geteuid().as_raw()
        || metadata.dev() != device
        || metadata.mode() & 0o077 != 0
    {
        return Err(invalid_lease());
    }
    Ok(file)
}

fn invalid_lease() -> CliError {
    CliError::state("Could not verify the local ReasonBraid instance's lifetime.".into())
}

fn lease_error(error: impl std::fmt::Display) -> CliError {
    CliError::state(format!(
        "Could not observe the local instance lifetime: {error}"
    ))
}

pub(super) async fn wait_for_shutdown(instance: Option<&InstanceLifetime>) -> Result<(), CliError> {
    let Some(instance) = instance else {
        return std::future::pending().await;
    };
    while !owner_closed(&instance.owner)? {
        time::sleep(Duration::from_millis(100)).await;
    }
    Ok(())
}

fn owner_closed(mut pipe: &File) -> Result<bool, CliError> {
    loop {
        // A nonblocking read observes EOF even when macOS does not wake
        // an asynchronous readiness waiter for a named pipe's close.
        match pipe.read(&mut [0u8; 1]) {
            Ok(0) => return Ok(true),
            Ok(_) => return Err(invalid_lease()),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(error) => return Err(lease_error(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mailbox::{listener_tests::Fixture, role_mailbox};
    use axum::{routing::get, Json, Router};
    use serde_json::json;
    use std::{fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt, process::Command};
    use tokio::{net::TcpListener, sync::watch};

    fn launcher_fixture(fixture: &Fixture, port: u16, tenant: &str) -> (PathBuf, File) {
        let root = fixture.cfg.state_dir.canonicalize().unwrap();
        let runtime = root.join("target/dev-runtime.abcdef");
        let control = runtime.join("reload");
        std::fs::create_dir_all(&control).unwrap();
        std::fs::create_dir_all(root.join("crates/reasonbraid-cli")).unwrap();
        File::create(root.join("crates/reasonbraid-cli/Cargo.toml")).unwrap();
        let private_file = |path: PathBuf| {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
                .unwrap()
        };
        private_file(runtime.join("mailbox-attachments.lock"));
        write!(
            private_file(control.join("instance.json")),
            "{}",
            json!({"port": port, "tenant_id": tenant}),
        )
        .unwrap();
        let endpoint = runtime.join("launcher-lifetime");
        assert!(Command::new("mkfifo")
            .args(["-m", "600"])
            .arg(&endpoint)
            .status()
            .unwrap()
            .success());
        let launcher = File::from(
            fs::open(&endpoint, OFlags::RDWR | OFlags::NONBLOCK, Mode::empty()).unwrap(),
        );
        (endpoint, launcher)
    }

    #[test]
    fn closed_launcher_rejects_late_attachments() {
        let fixture = Fixture::new("http://127.0.0.1:53104".into());
        let (endpoint, launcher) = launcher_fixture(&fixture, 53104, "fixture");
        assert!(matches!(
            InstanceLifetime::open(endpoint.clone(), Some(53105), "fixture").unwrap(),
            InstanceObservation::Independent,
        ));
        let InstanceObservation::Attached(attached) =
            InstanceLifetime::open(endpoint.clone(), Some(53104), "fixture").unwrap()
        else {
            panic!("the live matching launcher should admit an attachment");
        };
        assert!(!owner_closed(&attached.owner).unwrap());

        // The runtime record and its lock are still present after the owner
        // closes the pipe. A stale response cannot grant a new attachment.
        drop(launcher);
        assert!(owner_closed(&attached.owner).unwrap());
        drop(attached);
        let draining = File::open(endpoint.with_file_name("mailbox-attachments.lock")).unwrap();
        fs::flock(&draining, FlockOperation::NonBlockingLockExclusive).unwrap();
        assert!(matches!(
            InstanceLifetime::open(endpoint, Some(53104), "fixture").unwrap(),
            InstanceObservation::Stopped,
        ));
    }

    #[tokio::test]
    async fn identity_body_interruption_stays_unconfirmed_until_a_complete_reply() {
        use axum::body::{Body, Bytes};
        use futures_util::{stream, StreamExt};
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = http.local_addr().unwrap();
        let fixture = Fixture::new(format!("http://{address}"));
        let (api, role) =
            role_mailbox(&fixture.cfg, &fixture.state, Some("fixture"), false).unwrap();
        let tenant = role.tenant.as_deref().unwrap();
        let (endpoint, _launcher) = launcher_fixture(&fixture, address.port(), tenant);
        let uri = Url::from_file_path(endpoint).unwrap().to_string();
        let identity = json!({"principal_id": role.id, "tenant_id": tenant, "name": "fixture"});
        let requests = Arc::new(AtomicUsize::new(0));
        let app = Router::new().route(
            "/v1/messages/identity",
            get(move || {
                let count = requests.fetch_add(1, Ordering::Relaxed);
                let (uri, identity) = (uri.clone(), identity.to_string());
                async move {
                    let body = match count {
                        0 => Body::from_stream(stream::iter([Ok(Bytes::from_static(b"{"))]).chain(
                            stream::once(async {
                                time::sleep(Duration::from_millis(50)).await;
                                Err(io::Error::other("interrupted identity body"))
                            }),
                        )),
                        1 => Body::from(identity),
                        _ => Body::from("{"),
                    };
                    ([(LEASE_HEADER, uri)], body)
                }
            }),
        );
        let server = tokio::spawn(async move { axum::serve(http, app).await.unwrap() });
        assert!(matches!(
            InstanceObservation::discover(&api, &role).await.unwrap(),
            InstanceObservation::Unconfirmed,
        ));
        assert!(matches!(
            InstanceObservation::discover(&api, &role).await.unwrap(),
            InstanceObservation::Attached(_),
        ));
        assert!(matches!(
            InstanceObservation::discover(&api, &role).await,
            Err(CliError::Malformed(_)),
        ));
        server.abort();
    }

    #[tokio::test]
    async fn identity_reply_after_launcher_close_retires_monitor_without_admitting_recovery() {
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = http.local_addr().unwrap();
        let fixture = Fixture::new(format!("http://{address}"));
        let (api, role) =
            role_mailbox(&fixture.cfg, &fixture.state, Some("fixture"), false).unwrap();
        let tenant = role.tenant.as_deref().unwrap();
        let (endpoint, launcher) = launcher_fixture(&fixture, address.port(), tenant);
        let uri = Url::from_file_path(endpoint).unwrap().to_string();
        let body = json!({"principal_id": role.id, "tenant_id": tenant, "name": "fixture"});
        let (reply_started, mut started) = watch::channel(false);
        let (release_reply, release) = watch::channel(false);
        let app = Router::new().route(
            "/v1/messages/identity",
            get(move || {
                let mut release = release.clone();
                let (reply_started, uri, body) = (reply_started.clone(), uri.clone(), body.clone());
                async move {
                    reply_started.send_replace(true);
                    release.wait_for(|ready| *ready).await.unwrap();
                    ([(LEASE_HEADER, uri)], Json(body))
                }
            }),
        );
        let server = tokio::spawn(async move { axum::serve(http, app).await.unwrap() });
        let close = async {
            started.wait_for(|observed| *observed).await.unwrap();
            drop(launcher);
            release_reply.send_replace(true);
        };
        let mut observation = InstanceObservation::Unconfirmed;
        let observe = observation.watch_shutdown(&api, &role, |_| {
            panic!("a verified stop must not enable managed recovery");
        });
        let (stopped, ()) = time::timeout(Duration::from_secs(3), async {
            tokio::join!(observe, close)
        })
        .await
        .expect("the matched launcher close should settle the listener");
        stopped.unwrap();
        let error = InstanceLifetime::observe(&api, &role).await.err().unwrap();
        assert!(error.to_string().contains("already stopped"));
        server.abort();
    }
}
