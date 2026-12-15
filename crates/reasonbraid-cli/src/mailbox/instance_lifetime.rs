//! Observe the owner of a managed loopback instance without relying on mail delivery.

use super::MailboxIdentity;
use crate::{ApiClient, CliError, PrincipalRef, PRINCIPAL_HEADER};
use reqwest::{StatusCode, Url};
use rustix::{
    fs::{self, FlockOperation, Mode, OFlags},
    process::geteuid,
};
use serde::Deserialize;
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
        let response = time::timeout(IDENTITY_WAIT, api.parse(response))
            .await
            .map_err(|_| invalid_lease())??;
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
        Ok(
            InstanceLifetime::open(owner, endpoint.port_or_known_default(), &identity.tenant_id)?
                .map_or(Self::Independent, Self::Attached),
        )
    }

    pub(super) async fn confirm(
        &mut self,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<Option<&InstanceLifetime>, CliError> {
        while matches!(self, Self::Unconfirmed) {
            *self = Self::discover(api, role).await?;
            if matches!(self, Self::Unconfirmed) {
                time::sleep(IDENTITY_RETRY).await;
            }
        }
        match self {
            Self::Attached(instance) => Ok(Some(instance)),
            _ => Ok(None),
        }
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
            InstanceObservation::Unconfirmed => Err(CliError::state(
                "Could not confirm the local ReasonBraid instance's lifetime. Try again when the server responds.".into(),
            )),
        }
    }

    fn open(owner: PathBuf, port: Option<u16>, tenant: &str) -> Result<Option<Self>, CliError> {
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
            return Ok(None);
        }
        let attachment = open_private(&runtime.join("mailbox-attachments.lock"), device)?;
        if !attachment.metadata().map_err(lease_error)?.is_file() {
            return Err(invalid_lease());
        }
        fs::flock(&attachment, FlockOperation::NonBlockingLockShared).map_err(lease_error)?;
        let pipe = open_private(&owner, device)?;
        if !pipe.metadata().map_err(lease_error)?.file_type().is_fifo() {
            return Err(invalid_lease());
        }
        if owner_closed(&pipe)? {
            return Err(CliError::state(
                "The local ReasonBraid instance has already stopped.".into(),
            ));
        }
        Ok(Some(Self {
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
    use crate::mailbox::listener_tests::Fixture;
    use std::{fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt, process::Command};

    #[test]
    fn closed_launcher_rejects_late_attachments() {
        let fixture = Fixture::new("http://127.0.0.1:53104".into());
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
            r#"{{"port":53104,"tenant_id":"fixture"}}"#
        )
        .unwrap();
        let endpoint = runtime.join("launcher-lifetime");
        assert!(Command::new("mkfifo")
            .args(["-m", "600"])
            .arg(&endpoint)
            .status()
            .unwrap()
            .success());
        let launcher = fs::open(&endpoint, OFlags::RDWR | OFlags::NONBLOCK, Mode::empty()).unwrap();

        assert!(
            InstanceLifetime::open(endpoint.clone(), Some(53105), "fixture")
                .unwrap()
                .is_none()
        );
        let attached = InstanceLifetime::open(endpoint.clone(), Some(53104), "fixture")
            .unwrap()
            .unwrap();
        assert!(!owner_closed(&attached.owner).unwrap());

        // The runtime record and its lock are still present after the owner
        // closes the pipe. A stale response cannot grant a new attachment.
        drop(launcher);
        assert!(owner_closed(&attached.owner).unwrap());
        let error = InstanceLifetime::open(endpoint, Some(53104), "fixture")
            .err()
            .unwrap();
        assert!(error.to_string().contains("already stopped"));
    }
}
