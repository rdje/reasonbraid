//! Held private operator files and fixed DATA, no referenced file is opened.
use crate::configuration_file::HeldConfiguration;
use crate::GuestMailboxProfile;
use serde::Deserialize;
use std::io;
use std::sync::Arc;
pub(in crate::node::mailbox::host::startup) mod input_files;

pub(super) const PROFILE: &str = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
const MAX_BYTES: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimeData {
    version: u8,
    profile: String,
    assets: String,
    attempts: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderData {
    version: u8,
    profile: String,
    endpoint: String,
    model: String,
    credential: Credential,
    attempts: String,
    tls: Tls,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    path: String,
    version: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tls {
    minimum: String,
    trust: String,
}

pub(in crate::node::mailbox::host::startup) struct OperatorFiles {
    runtime: HeldConfiguration,
    provider: HeldConfiguration,
    runtime_data: RuntimeData,
    provider_data: ProviderData,
    provider_relative: String,
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "fixed private mailbox operator source refused",
    )
}
fn overlap(left: &str, right: &str) -> bool {
    left == right
        || left
            .strip_prefix(right)
            .is_some_and(|tail| tail.starts_with('/'))
        || right
            .strip_prefix(left)
            .is_some_and(|tail| tail.starts_with('/'))
}
impl OperatorFiles {
    #[cfg(test)]
    pub(in crate::node::mailbox::host::startup) fn open_for_control(
        profile: &GuestMailboxProfile,
    ) -> io::Result<Self> {
        Self::open(profile)
    }
    pub(super) fn open(profile: &GuestMailboxProfile) -> io::Result<Self> {
        let runtime = HeldConfiguration::open_private(profile.runtime_profile(), MAX_BYTES)?;
        let runtime_data: RuntimeData =
            serde_json::from_slice(runtime.bytes()).map_err(|_| refused())?;
        let provider = HeldConfiguration::open_private(profile.provider_profile(), MAX_BYTES)?;
        let provider_data: ProviderData =
            serde_json::from_slice(provider.bytes()).map_err(|_| refused())?;
        for path in [
            &runtime_data.assets,
            &runtime_data.attempts,
            &provider_data.attempts,
            &provider_data.credential.path,
        ] {
            crate::configuration_path::relative(path).map_err(|_| refused())?;
        }
        let credential = &provider_data.credential;
        if runtime_data.version != 1
            || runtime_data.profile != PROFILE
            || overlap(&runtime_data.assets, &runtime_data.attempts)
            || provider_data.version != 1
            || provider_data.profile != PROFILE
            || provider_data.endpoint != "https://provider.example.invalid/v1/responses"
            || provider_data.model != "reasonbraid-probe-model"
            || provider_data.tls.minimum != "1.3"
            || provider_data.tls.trust != "system"
            || !(1..=128).contains(&credential.version.len())
            || !credential
                .version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
            || !credential.path.contains('/')
            || overlap(&credential.path, &provider_data.attempts)
            || profile.provider_profile() == credential.path
            || profile.provider_profile() == provider_data.attempts
            || profile
                .provider_profile()
                .strip_prefix(&provider_data.attempts)
                .is_some_and(|tail| tail.starts_with('/'))
        {
            return Err(refused());
        }
        let files = Self {
            runtime,
            provider,
            runtime_data,
            provider_data,
            provider_relative: profile.provider_profile().to_owned(),
        };
        files.check()?;
        Ok(files)
    }
    pub(in crate::node::mailbox::host::startup) fn check(&self) -> io::Result<()> {
        self.runtime.check()?;
        self.provider.check()?;
        self.runtime.check()
    }
    pub(super) fn runtime_attempts(&self) -> &str {
        &self.runtime_data.attempts
    }
    pub(super) fn provider_attempts(&self) -> &str {
        &self.provider_data.attempts
    }
    pub(super) fn model(&self) -> &str {
        &self.provider_data.model
    }
    pub(super) fn credential_reference(&self) -> (&str, &str) {
        (
            &self.provider_data.credential.path,
            &self.provider_data.credential.version,
        )
    }
}

#[cfg(test)]
mod tests;
