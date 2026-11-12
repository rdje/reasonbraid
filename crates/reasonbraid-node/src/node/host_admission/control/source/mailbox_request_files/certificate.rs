//! Actual fixed work-certificate FD; bytes bind DATA, never origin or use.
use super::super::{acl, Stamp};
use super::MailboxRequestFiles;
use rustix::fs::{fcntl_getfl, openat, Mode, OFlags};
use rustix::io::{fcntl_getfd, FdFlags};
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::sync::Arc;

const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bound private mailbox work certificate required",
    )
}
fn snapshot(file: &File, device: u64) -> io::Result<Metadata> {
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.dev() != device
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o077 != 0
        || meta.nlink() != 1
        || !(1..=4096).contains(&meta.len())
        || fcntl_getfl(file)? & OFlags::ACCMODE != OFlags::RDONLY
        || !fcntl_getfd(file)?.contains(FdFlags::CLOEXEC)
    {
        return Err(refused());
    }
    acl(file)?;
    Ok(meta)
}
/// Terminal actual file and its original request-directory guard. No raw FD
/// getter, constructor from paths/roles, selected source or execution authority.
pub(in crate::node) struct MailboxWorkCertificate {
    request: Arc<MailboxRequestFiles>,
    file: File,
    stamp: Stamp,
    expected: Vec<u8>,
}
impl MailboxRequestFiles {
    /// Fixed certificate.pem beneath the actual held Call work only. Expected
    /// DATA is supplied internally by the original selected-certificate owner.
    /// This neither creates nor copies a work file or a source-use grant.
    pub(in crate::node) fn bind_certificate(
        self: &Arc<Self>,
        expected: &[u8],
    ) -> io::Result<MailboxWorkCertificate> {
        self.check()?;
        if expected.is_empty() || expected.len() > 4096 {
            return Err(refused());
        }
        let file = File::from(openat(&self.work, "certificate.pem", FLAGS, Mode::empty())?);
        let stamp = Stamp::of(&snapshot(&file, self.work.metadata()?.dev())?);
        let held = MailboxWorkCertificate {
            request: self.clone(),
            file,
            stamp,
            expected: expected.to_vec(),
        };
        held.check()?;
        Ok(held)
    }
}
impl MailboxWorkCertificate {
    pub(in crate::node) fn source_metadata(&self) -> io::Result<Metadata> {
        self.check()?;
        self.file.metadata()
    }
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        self.request.check()?;
        let device = self.request.work.metadata()?.dev();
        if Stamp::of(&snapshot(&self.file, device)?) != self.stamp {
            return Err(refused());
        }
        let mut bytes = vec![0; self.expected.len()];
        self.file.read_exact_at(&mut bytes, 0)?;
        let named = File::from(openat(
            &self.request.work,
            "certificate.pem",
            FLAGS,
            Mode::empty(),
        )?);
        if bytes != self.expected
            || bytes.len() as u64 != self.file.metadata()?.len()
            || Stamp::of(&snapshot(&self.file, device)?) != self.stamp
            || Stamp::of(&snapshot(&named, device)?) != self.stamp
        {
            return Err(refused());
        }
        self.request.check()
    }
    pub(in crate::node) fn is_same_request(&self, request: &Arc<MailboxRequestFiles>) -> bool {
        Arc::ptr_eq(&self.request, request)
    }
}
