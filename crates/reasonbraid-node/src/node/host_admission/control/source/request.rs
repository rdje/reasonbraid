//! Shared private request-file mechanics; typed task binding remains separate.
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::{FileExt, MetadataExt};

use rustix::fs::{openat, Mode, OFlags};
use sha2::{Digest, Sha256};

use super::{acl, refused, Stamp};
use crate::GuestTaskRun;

const NAME: &str = "request.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) enum RequestFamily {
    Task,
    Mailbox,
}
impl RequestFamily {
    fn refused(self, detail: &str) -> io::Error {
        // Keep the legacy task diagnostics while sharing physical mechanics.
        if matches!(self, Self::Task) {
            match detail {
                "bounds required" => return refused("bounded original task request required"),
                "source digest mismatch" => {
                    return refused("original task source request mismatch")
                }
                "owned private same-volume file required" => {
                    return refused("owned private same-volume task request required")
                }
                _ => {}
            }
        }
        let family = match self {
            Self::Task => "task",
            Self::Mailbox => "mailbox",
        };
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("original {family} request {detail}"),
        )
    }
}
pub(super) struct TaskRequest {
    held: RequestFile,
}
impl TaskRequest {
    pub(super) fn open(
        work: &File,
        expected_bytes: u64,
        maximum: u64,
        digest: &str,
        task: &GuestTaskRun,
    ) -> io::Result<Self> {
        let held = RequestFile::open(work, expected_bytes, maximum, digest, RequestFamily::Task)?;
        if !task.matches_source_request(held.bytes()) {
            return Err(refused("original task source request mismatch"));
        }
        Ok(Self { held })
    }
    pub(super) fn check(&self, work: &File) -> io::Result<()> {
        self.held.check(work)
    }
}

// Physical FD/bytes only, no task/mailbox/Node root or execution owner.
pub(super) struct RequestFile {
    family: RequestFamily,
    file: File,
    stamp: Stamp,
    bytes: Vec<u8>,
}

impl RequestFile {
    pub(super) fn open(
        work: &File,
        expected_bytes: u64,
        maximum: u64,
        digest: &str,
        family: RequestFamily,
    ) -> io::Result<Self> {
        if expected_bytes == 0 || expected_bytes > maximum.min(MAX_BYTES) {
            return Err(family.refused("bounds required"));
        }
        let file = open_request(work)?;
        let metadata = snapshot(&file, work.metadata()?.dev(), family)?;
        if metadata.len() != expected_bytes {
            return Err(family.refused("extent changed"));
        }
        let bytes = read(&file, expected_bytes as usize, family)?;
        let held = Self {
            family,
            file,
            stamp: Stamp::of(&metadata),
            bytes,
        };
        held.check(work)?;
        if format!("{:x}", Sha256::digest(&held.bytes)) != digest {
            return Err(family.refused("source digest mismatch"));
        }
        Ok(held)
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub(super) fn source_metadata(&self, work: &File) -> io::Result<Metadata> {
        self.check(work)?;
        super::mailbox_request_files::input_directories::readonly(&self.file)?;
        self.file.metadata()
    }
    pub(super) fn check(&self, work: &File) -> io::Result<()> {
        let device = work.metadata()?.dev();
        let before = snapshot(&self.file, device, self.family)?;
        if Stamp::of(&before) != self.stamp {
            return Err(self.family.refused("identity changed"));
        }
        let bytes = read(&self.file, self.bytes.len(), self.family)?;
        // Reopen the fixed name under the same original work descriptor after
        // reading; equal replacement bytes cannot replace the held inode.
        let named = open_request(work)?;
        if bytes != self.bytes
            || Stamp::of(&snapshot(&self.file, device, self.family)?) != self.stamp
            || Stamp::of(&snapshot(&named, device, self.family)?) != self.stamp
        {
            return Err(self.family.refused("identity or bytes changed"));
        }
        Ok(())
    }
}

fn open_request(work: &File) -> io::Result<File> {
    Ok(File::from(openat(
        work,
        NAME,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )?))
}

fn snapshot(file: &File, device: u64, family: RequestFamily) -> io::Result<Metadata> {
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.dev() != device
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
        || metadata.len() == 0
        || metadata.len() > MAX_BYTES
    {
        return Err(family.refused("owned private same-volume file required"));
    }
    acl(file)?;
    Ok(metadata)
}

fn read(file: &File, length: usize, family: RequestFamily) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; length + 1];
    let mut offset = 0;
    while offset < bytes.len() {
        match file.read_at(&mut bytes[offset..], offset as u64) {
            Ok(0) => break,
            Ok(count) => offset += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    if offset != length {
        return Err(family.refused("exact read refused"));
    }
    bytes.truncate(length);
    Ok(bytes)
}

#[cfg(test)]
mod tests;
