//! Read-only held source/work guards for the fixed internal fixture worker.
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;

use rustix::fs::{open, openat, statat, AtFlags, Mode, OFlags};

use super::refused;

pub(super) const SCRIPT: &str = "harness_fixture_worker.py";
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

#[derive(PartialEq, Eq)]
pub(super) struct Stamp {
    device: u64,
    inode: u64,
    length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    mode: u32,
    owner: u32,
}
impl Stamp {
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            length: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
            mode: metadata.mode(),
            owner: metadata.uid(),
        }
    }
}

pub(super) struct WorkerFiles {
    root: File,
    work: File,
    script: File,
    work_relative: String,
    script_stamp: Stamp,
}
impl WorkerFiles {
    pub(super) fn open(work_relative: &str) -> io::Result<Self> {
        let root_path = reasonbraid_core::repository_root()?;
        let root = File::from(open(&root_path, DIRECTORY, Mode::empty())?);
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let work = walk(&root, work_relative, device, true)?;
        let scripts = walk(&root, "scripts", device, false)?;
        let script = File::from(openat(
            &scripts,
            SCRIPT,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
        )?);
        let metadata = script.metadata()?;
        if !metadata.is_file()
            || metadata.dev() != device
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || metadata.mode() & 0o022 != 0
            || metadata.nlink() != 1
            || metadata.len() == 0
            || metadata.len() > 1024 * 1024
        {
            return Err(refused("owned same-volume fixed worker source required"));
        }
        acl(&script)?;
        Ok(Self {
            root,
            work,
            script,
            work_relative: work_relative.into(),
            script_stamp: Stamp::of(&metadata),
        })
    }

    pub(super) fn check(&self) -> io::Result<()> {
        // Discover the root again, retaining relative data rather than a build-
        // checkout path. New opens validate every name/permission/volume/ACL.
        let current = Self::open(&self.work_relative)?;
        if !same_directory(&self.root.metadata()?, &current.root.metadata()?)
            || !same_directory(&self.work.metadata()?, &current.work.metadata()?)
            || Stamp::of(&self.script.metadata()?) != self.script_stamp
            || current.script_stamp != self.script_stamp
        {
            return Err(refused("original fixed worker source or work changed"));
        }
        Ok(())
    }
}

fn same_directory(held: &Metadata, named: &Metadata) -> bool {
    held.is_dir() && named.is_dir() && (held.dev(), held.ino()) == (named.dev(), named.ino())
}
fn directory(file: &File, device: u64, private: bool) -> io::Result<()> {
    let metadata = file.metadata()?;
    if !metadata.is_dir()
        || metadata.dev() != device
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & if private { 0o077 } else { 0o022 } != 0
    {
        return Err(refused("owned local protected fixture directory required"));
    }
    acl(file)
}
fn walk(root: &File, relative: &str, device: u64, private: bool) -> io::Result<File> {
    let mut current = root.try_clone()?;
    let parts: Vec<_> = relative.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        let child = File::from(openat(&current, *part, DIRECTORY, Mode::empty())?);
        directory(&child, device, private && index + 1 == parts.len())?;
        // Presence alone is a read-only boundary; no git subprocess, inspection
        // of another repository or write past its marker is needed.
        match statat(&child, ".git", AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => return Err(refused("nested repository fixture work refused")),
            Err(rustix::io::Errno::NOENT) => {}
            Err(error) => return Err(error.into()),
        }
        current = child;
    }
    Ok(current)
}
pub(super) fn acl(file: &File) -> io::Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        crate::identity::check_no_extended_acl(file)
            .map_err(|error| io::Error::new(error.kind(), "fixture storage ACL refused"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = file;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "fixture storage host unqualified",
        ))
    }
}
