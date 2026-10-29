//! Held private task request data; no caller-selected name or execution permit.
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::{FileExt, MetadataExt};

use rustix::fs::{openat, Mode, OFlags};
use sha2::{Digest, Sha256};

use super::{acl, refused, Stamp};
use crate::GuestTaskRun;

const NAME: &str = "request.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub(super) struct TaskRequest {
    file: File,
    stamp: Stamp,
    bytes: Vec<u8>,
}

impl TaskRequest {
    pub(super) fn open(
        work: &File,
        expected_bytes: u64,
        maximum: u64,
        digest: &str,
        task: &GuestTaskRun,
    ) -> io::Result<Self> {
        if expected_bytes == 0 || expected_bytes > maximum.min(MAX_BYTES) {
            return Err(refused("bounded original task request required"));
        }
        let file = open_request(work)?;
        let metadata = snapshot(&file, work.metadata()?.dev())?;
        if metadata.len() != expected_bytes {
            return Err(refused("original task request extent changed"));
        }
        let bytes = read(&file, expected_bytes as usize)?;
        let held = Self {
            file,
            stamp: Stamp::of(&metadata),
            bytes,
        };
        held.check(work)?;
        if format!("{:x}", Sha256::digest(&held.bytes)) != digest
            || !task.matches_source_request(&held.bytes)
        {
            return Err(refused("original task source request mismatch"));
        }
        Ok(held)
    }

    pub(super) fn check(&self, work: &File) -> io::Result<()> {
        let device = work.metadata()?.dev();
        let before = snapshot(&self.file, device)?;
        if Stamp::of(&before) != self.stamp {
            return Err(refused("original task request identity changed"));
        }
        let bytes = read(&self.file, self.bytes.len())?;
        // Reopen the fixed name under the same original work descriptor after
        // reading; equal replacement bytes cannot replace the held inode.
        let named = open_request(work)?;
        if bytes != self.bytes
            || Stamp::of(&snapshot(&self.file, device)?) != self.stamp
            || Stamp::of(&snapshot(&named, device)?) != self.stamp
        {
            return Err(refused("original task request identity or bytes changed"));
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

fn snapshot(file: &File, device: u64) -> io::Result<Metadata> {
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.dev() != device
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
        || metadata.len() == 0
        || metadata.len() > MAX_BYTES
    {
        return Err(refused("owned private same-volume task request required"));
    }
    acl(file)?;
    Ok(metadata)
}

fn read(file: &File, length: usize) -> io::Result<Vec<u8>> {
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
        return Err(refused("original task request exact read refused"));
    }
    bytes.truncate(length);
    Ok(bytes)
}

#[cfg(test)]
mod tests;
