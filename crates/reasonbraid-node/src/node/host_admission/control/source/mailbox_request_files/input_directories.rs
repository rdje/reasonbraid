//! Actual provider/credential directory guards tied to the original request.
use super::{directory, refused, same_directory, walk, MailboxRequestFiles};
use rustix::fs::fcntl_getfl;
use rustix::io::{fcntl_getfd, FdFlags};
use std::fs::File;
#[cfg(test)]
use std::fs::Metadata;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

pub(in crate::node) struct MailboxInputDirectories {
    request: Arc<MailboxRequestFiles>,
    profile: File,
    credential: File,
    profile_parent: String,
    credential_parent: String,
}
fn parent(relative: &str) -> io::Result<&str> {
    crate::configuration_path::relative(relative)?;
    relative
        .rsplit_once('/')
        .map(|(parent, _)| parent)
        .ok_or_else(|| refused("private mailbox source parent required"))
}
pub(in super::super) fn readonly(file: &File) -> io::Result<()> {
    if fcntl_getfl(file)? & rustix::fs::OFlags::ACCMODE != rustix::fs::OFlags::RDONLY
        || !fcntl_getfd(file)?.contains(FdFlags::CLOEXEC)
    {
        return Err(refused("readonly noninheritable mailbox source required"));
    }
    Ok(())
}
impl MailboxRequestFiles {
    /// Physical directory custody only. Original operator references are
    /// supplied by the typed internal owner; no key or provider file is read.
    pub(in crate::node) fn bind_input_directories(
        self: &Arc<Self>,
        profile: &str,
        credential: &str,
        attempts: &str,
    ) -> io::Result<MailboxInputDirectories> {
        self.check()?;
        if attempts != self.attempts_relative {
            return Err(refused("same original mailbox provider attempts required"));
        }
        let device = self.root.metadata()?.dev();
        let profile_parent = parent(profile)?.to_owned();
        let credential_parent = parent(credential)?.to_owned();
        let held = MailboxInputDirectories {
            request: self.clone(),
            profile: walk(&self.root, &profile_parent, device, true)?,
            credential: walk(&self.root, &credential_parent, device, true)?,
            profile_parent,
            credential_parent,
        };
        held.check()?;
        Ok(held)
    }
}
impl MailboxInputDirectories {
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        self.request.check()?;
        let device = self.request.root.metadata()?.dev();
        for (held, relative) in [
            (&self.profile, &self.profile_parent),
            (&self.credential, &self.credential_parent),
        ] {
            directory(held, device, true)?;
            readonly(held)?;
            let named = walk(&self.request.root, relative, device, true)?;
            if !same_directory(&held.metadata()?, &named.metadata()?) {
                return Err(refused("original mailbox input directory changed"));
            }
        }
        self.request.check()
    }
    #[cfg(test)]
    pub(in crate::node) fn source_metadata(&self) -> io::Result<[Metadata; 2]> {
        self.check()?;
        let result = [self.profile.metadata()?, self.credential.metadata()?];
        self.check()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn mailbox_input_directories_refuse_inheritable_actual_descriptor() {
        let (fixture, request) = MailboxRequestFiles::physical_for_control();
        fs::create_dir(fixture.join("credentials")).unwrap();
        fs::set_permissions(
            fixture.join("credentials"),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let base = fixture.path().strip_prefix(root).unwrap().to_str().unwrap();
        let directories = request
            .bind_input_directories(
                &format!("{base}/provider.json"),
                &format!("{base}/credentials/unopened.key"),
                &format!("{base}/attempts"),
            )
            .unwrap();
        for held in [&directories.profile, &directories.credential] {
            rustix::io::fcntl_setfd(held, FdFlags::empty()).unwrap();
            assert!(directories.check().is_err());
            rustix::io::fcntl_setfd(held, FdFlags::CLOEXEC).unwrap();
            directories.check().unwrap();
        }
    }
}
