//! Held private operator files and fixed DATA, no referenced file is opened.
use crate::configuration_file::HeldConfiguration;
use crate::{GuestMailboxProfile, GuestSystemMailboxProfile};
use serde::de::DeserializeOwned;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfileKind {
    Fixture,
    System,
}

pub(in crate::node::mailbox::host::startup) struct OperatorFiles {
    runtime: HeldConfiguration,
    provider: HeldConfiguration,
    runtime_data: RuntimeData,
    provider_data: ProviderData,
    provider_relative: String,
    kind: ProfileKind,
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "fixed private mailbox operator source refused",
    )
}
fn parse_named<T: DeserializeOwned>(bytes: &[u8], named_children: &[&str]) -> io::Result<T> {
    let shape: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| refused())?;
    if !shape.is_object() || named_children.iter().any(|name| !shape[*name].is_object()) {
        return Err(refused());
    }
    // Deserialize the original bytes so duplicate fields still refuse.
    serde_json::from_slice(bytes).map_err(|_| refused())
}

fn system_provider_allowed(provider: &ProviderData) -> bool {
    let Some(authority) = provider
        .endpoint
        .strip_prefix("https://")
        .and_then(|route| route.strip_suffix("/v1/responses"))
    else {
        return false;
    };
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    let Some((_, suffix)) = host.rsplit_once('.') else {
        return false;
    };
    if host == "provider.example.invalid"
        || host.len() > 253
        || !suffix
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_lowercase)
    {
        return false;
    }
    let dns_character = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if !host.split('.').all(|label| {
        let bytes = label.as_bytes();
        bytes.len() <= 63
            && bytes.first().is_some_and(dns_character)
            && bytes.last().is_some_and(dns_character)
            && bytes
                .iter()
                .all(|byte| dns_character(byte) || *byte == b'-')
    }) {
        return false;
    }
    let model = provider.model.as_bytes();
    model.len() <= 128
        && model.first().is_some_and(u8::is_ascii_alphanumeric)
        && model
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:/-".contains(byte))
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
        Self::open_named(
            profile.runtime_profile(),
            profile.provider_profile(),
            ProfileKind::Fixture,
        )
    }

    pub(super) fn open_system(profile: &GuestSystemMailboxProfile) -> io::Result<Self> {
        Self::open_named(
            profile.runtime_profile(),
            profile.provider_profile(),
            ProfileKind::System,
        )
    }

    fn open_named(
        runtime_relative: &str,
        provider_relative: &str,
        kind: ProfileKind,
    ) -> io::Result<Self> {
        let runtime = HeldConfiguration::open_private(runtime_relative, MAX_BYTES)?;
        let runtime_data: RuntimeData = parse_named(runtime.bytes(), &[])?;
        let provider = HeldConfiguration::open_private(provider_relative, MAX_BYTES)?;
        let provider_data: ProviderData = parse_named(provider.bytes(), &["credential", "tls"])?;
        for path in [
            &runtime_data.assets,
            &runtime_data.attempts,
            &provider_data.attempts,
            &provider_data.credential.path,
        ] {
            crate::configuration_path::relative(path).map_err(|_| refused())?;
        }
        let credential = &provider_data.credential;
        let allowed_provider = match kind {
            ProfileKind::Fixture => {
                provider_data.endpoint == "https://provider.example.invalid/v1/responses"
                    && provider_data.model == "reasonbraid-probe-model"
            }
            ProfileKind::System => system_provider_allowed(&provider_data),
        };
        if runtime_data.version != 1
            || runtime_data.profile != PROFILE
            || overlap(&runtime_data.assets, &runtime_data.attempts)
            || provider_data.version != 1
            || provider_data.profile != PROFILE
            || !allowed_provider
            || provider_data.tls.minimum != "1.3"
            || provider_data.tls.trust != "system"
            || !(1..=128).contains(&credential.version.len())
            || !credential
                .version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
            || !credential.path.contains('/')
            || overlap(&credential.path, &provider_data.attempts)
            || provider_relative == credential.path
            || provider_relative == provider_data.attempts
            || provider_relative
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
            provider_relative: provider_relative.to_owned(),
            kind,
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
