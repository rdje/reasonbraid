//! Physical mailbox request and permitted directory guards, no original grant.
use super::request::{RequestFamily, RequestFile};
use super::{directory, refused, same_directory, walk, DIRECTORY};
use crate::GuestMailboxRun;
use rustix::fs::{open, Mode};
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;

pub(super) mod input_directories;
pub(in crate::node) use input_directories::MailboxInputDirectories;

mod certificate;
pub(in crate::node) use certificate::MailboxWorkCertificate;

pub(in crate::node) struct MailboxRequestFiles {
    root: File,
    attempts: File,
    work: File,
    attempts_relative: String,
    work_suffix: String,
    request: RequestFile,
}
impl MailboxRequestFiles {
    /// Work, request, attempts and repository, from these actual held guards.
    /// These observations cannot stand in for the guards or received rights.
    pub(in crate::node) fn source_metadata(&self) -> io::Result<[Metadata; 4]> {
        self.check()?;
        for file in [&self.work, &self.attempts, &self.root] {
            input_directories::readonly(file)?;
        }
        let result = [
            self.work.metadata()?,
            self.request.source_metadata(&self.work)?,
            self.attempts.metadata()?,
            self.root.metadata()?,
        ];
        self.check()?;
        Ok(result)
    }
    pub(in crate::node) fn open(
        attempts_relative: &str,
        work_relative: &str,
        expected_bytes: u64,
        digest: &str,
        original: &GuestMailboxRun,
        model: &str,
        output_tokens: u64,
    ) -> io::Result<Self> {
        if !(1..=2048).contains(&output_tokens) {
            return Err(refused(
                "bounded mailbox request output declaration required",
            ));
        }
        crate::configuration_path::relative(attempts_relative)?;
        crate::configuration_path::relative(work_relative)?;
        let suffix = work_relative
            .strip_prefix(attempts_relative)
            .and_then(|tail| tail.strip_prefix('/'))
            .filter(|tail| !tail.is_empty())
            .ok_or_else(|| refused("mailbox work outside original provider attempts"))?;
        let root = File::from(open(
            reasonbraid_core::repository_root()?,
            DIRECTORY,
            Mode::empty(),
        )?);
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let attempts = walk(&root, attempts_relative, device, true)?;
        let work = walk(&attempts, suffix, device, true)?;
        let request = RequestFile::open(
            &work,
            expected_bytes,
            crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES as u64,
            digest,
            RequestFamily::Mailbox,
        )?;
        if !original.matches_source_request(request.bytes()) {
            return Err(refused("full original mailbox source request mismatch"));
        }
        let body: serde_json::Value = serde_json::from_slice(request.bytes())
            .map_err(|_| refused("typed original mailbox request required"))?;
        if body.get("model").and_then(serde_json::Value::as_str) != Some(model)
            || body
                .get("max_output_tokens")
                .and_then(serde_json::Value::as_u64)
                != Some(output_tokens)
        {
            return Err(refused(
                "original mailbox request model/output declaration mismatch",
            ));
        }
        let files = Self {
            root,
            attempts,
            work,
            attempts_relative: attempts_relative.into(),
            work_suffix: suffix.into(),
            request,
        };
        files.check()?;
        Ok(files)
    }
    #[cfg(test)]
    pub(in crate::node) fn physical_for_control(
    ) -> (reasonbraid_core::fixture::Fixture, std::sync::Arc<Self>) {
        let (fixture, attempts, work, run, bytes) = tests::setup();
        let files = tests::open(&attempts, &work, &run, &bytes).unwrap();
        (fixture, std::sync::Arc::new(files))
    }
    #[cfg(test)]
    pub(in crate::node) fn source_preparation_for_control() -> (
        reasonbraid_core::fixture::Fixture,
        std::sync::Arc<Self>,
        serde_json::Value,
    ) {
        use sha2::{Digest, Sha256};
        let (fixture, attempts, work, run, bytes) = tests::setup();
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        value["stream"] = serde_json::json!(true);
        value["store"] = serde_json::json!(false);
        let bytes = serde_json::to_vec(&value).unwrap();
        tests::write(&fixture.join("attempts/call-one/request.json"), &bytes);
        let files = tests::open(&attempts, &work, &run, &bytes).unwrap();
        let call = serde_json::json!({"protocol":5,"kind":"guest_mailbox_call",
            "scope_id":"physical_native_dispatch_only","sequence":1,"work":work,
            "request_bytes":bytes.len(),"output_tokens":1,
            "request_sha256":format!("{:x}",Sha256::digest(&bytes)),
            "input_sha256":format!("{:x}",Sha256::digest(run.encoded_payload()))});
        (fixture, std::sync::Arc::new(files), call)
    }
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        let root = File::from(open(
            reasonbraid_core::repository_root()?,
            DIRECTORY,
            Mode::empty(),
        )?);
        let device = self.root.metadata()?.dev();
        directory(&self.root, device, false)?;
        directory(&root, device, false)?;
        directory(&self.attempts, device, true)?;
        directory(&self.work, device, true)?;
        let attempts = walk(&root, &self.attempts_relative, device, true)?;
        let work = walk(&attempts, &self.work_suffix, device, true)?;
        if !same_directory(&self.root.metadata()?, &root.metadata()?)
            || !same_directory(&self.attempts.metadata()?, &attempts.metadata()?)
            || !same_directory(&self.work.metadata()?, &work.metadata()?)
        {
            return Err(refused("original mailbox request directories changed"));
        }
        self.request.check(&self.work)
    }
    pub(in crate::node) fn validate_provider_body(
        &self,
        original: &GuestMailboxRun,
        model: &str,
        output: u64,
    ) -> io::Result<Vec<u8>> {
        self.check()?;
        let encoded = crate::request_input::validate_mailbox_provider_body(
            original,
            self.request.bytes(),
            model,
            output,
        )?;
        self.check()?;
        Ok(encoded)
    }
    pub(in crate::node) fn request_bytes(&self) -> usize {
        self.request.bytes().len()
    }
}

#[cfg(test)]
mod tests;
