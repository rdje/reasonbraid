//! Complete physical source custody; observations never create received leases.
use super::{Arc, OperatorFiles, ProfileKind};
use crate::node::host_admission::{
    MailboxInputDirectories, MailboxRequestFiles, MailboxWorkCertificate,
};
#[cfg(test)]
use std::fs::Metadata;
use std::io;

pub(in crate::node::mailbox::host::startup) struct MailboxInputFiles {
    operator: Arc<OperatorFiles>,
    request: Arc<MailboxRequestFiles>,
    certificate: Option<Arc<MailboxWorkCertificate>>,
    directories: MailboxInputDirectories,
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "same actual mailbox input file owners required",
    )
}
impl OperatorFiles {
    pub(in crate::node::mailbox::host::startup) fn bind_input_files(
        self: &Arc<Self>,
        request: Arc<MailboxRequestFiles>,
        certificate: Arc<MailboxWorkCertificate>,
    ) -> io::Result<MailboxInputFiles> {
        if self.kind != ProfileKind::Fixture {
            return Err(refused());
        }
        self.bind_files(request, Some(certificate))
    }

    pub(in crate::node::mailbox::host::startup) fn bind_system_input_files(
        self: &Arc<Self>,
        request: Arc<MailboxRequestFiles>,
    ) -> io::Result<MailboxInputFiles> {
        if self.kind != ProfileKind::System {
            return Err(refused());
        }
        self.bind_files(request, None)
    }

    fn bind_files(
        self: &Arc<Self>,
        request: Arc<MailboxRequestFiles>,
        certificate: Option<Arc<MailboxWorkCertificate>>,
    ) -> io::Result<MailboxInputFiles> {
        self.check()?;
        if certificate
            .as_ref()
            .is_some_and(|held| !held.is_same_request(&request))
        {
            return Err(refused());
        }
        let directories = request.bind_input_directories(
            &self.provider_relative,
            &self.provider_data.credential.path,
            &self.provider_data.attempts,
        )?;
        let files = MailboxInputFiles {
            operator: self.clone(),
            request,
            certificate,
            directories,
        };
        files.check()?;
        Ok(files)
    }
}
impl MailboxInputFiles {
    pub(in crate::node::mailbox::host::startup) fn check(&self) -> io::Result<()> {
        self.operator.check()?;
        self.request.source_metadata()?;
        if let Some(certificate) = &self.certificate {
            if !certificate.is_same_request(&self.request) {
                return Err(refused());
            }
            certificate.source_metadata()?;
        }
        self.operator.provider.source_metadata()?;
        self.directories.check()?;
        self.operator.check()
    }
    pub(in crate::node::mailbox::host::startup) fn check_original(
        &self,
        operator: &Arc<OperatorFiles>,
        request: &Arc<MailboxRequestFiles>,
        certificate: &Arc<MailboxWorkCertificate>,
    ) -> io::Result<()> {
        if !Arc::ptr_eq(&self.operator, operator)
            || !Arc::ptr_eq(&self.request, request)
            || !self
                .certificate
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, certificate))
        {
            return Err(refused());
        }
        self.check()
    }

    pub(in crate::node::mailbox::host::startup) fn check_system_original(
        &self,
        operator: &Arc<OperatorFiles>,
        request: &Arc<MailboxRequestFiles>,
    ) -> io::Result<()> {
        if !Arc::ptr_eq(&self.operator, operator)
            || !Arc::ptr_eq(&self.request, request)
            || self.certificate.is_some()
        {
            return Err(refused());
        }
        self.check()
    }
    /// Work, request, CA, provider, profile directory, credential directory,
    /// attempts, repository. Fixed order from actual retained sources only.
    #[cfg(test)]
    pub(in crate::node::mailbox::host::startup) fn source_metadata(
        &self,
    ) -> io::Result<[Metadata; 8]> {
        self.check()?;
        let [work, request, attempts, root] = self.request.source_metadata()?;
        let certificate = self
            .certificate
            .as_ref()
            .ok_or_else(refused)?
            .source_metadata()?;
        let provider = self.operator.provider.source_metadata()?;
        let [profile_directory, credential_directory] = self.directories.source_metadata()?;
        self.check()?;
        Ok([
            work,
            request,
            certificate,
            provider,
            profile_directory,
            credential_directory,
            attempts,
            root,
        ])
    }

    #[cfg(test)]
    pub(in crate::node::mailbox::host::startup) fn system_source_metadata(
        &self,
    ) -> io::Result<[Metadata; 7]> {
        if self.certificate.is_some() {
            return Err(refused());
        }
        self.check()?;
        let [work, request, attempts, root] = self.request.source_metadata()?;
        let provider = self.operator.provider.source_metadata()?;
        let [profile_directory, credential_directory] = self.directories.source_metadata()?;
        self.check()?;
        Ok([
            work,
            request,
            provider,
            profile_directory,
            credential_directory,
            attempts,
            root,
        ])
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) fn physical_for_control() -> (
    reasonbraid_core::fixture::Fixture,
    Arc<OperatorFiles>,
    Arc<MailboxRequestFiles>,
    Arc<MailboxWorkCertificate>,
) {
    tests::setup()
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) fn system_physical_for_control() -> (
    reasonbraid_core::fixture::Fixture,
    Arc<OperatorFiles>,
    Arc<MailboxRequestFiles>,
) {
    tests::setup_system()
}
