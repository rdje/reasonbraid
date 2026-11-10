//! Exclusive empty bytecode lookup, retained by the actual worker environment.
//! Python -B suppresses writes, but still reads adjacent preexisting bytecode.
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;

use rustix::fs::{mkdirat, open, openat, Dir, Mode};
use rustix::io::{fcntl_getfd, FdFlags};

use super::{directory, refused, same_directory, walk, DIRECTORY};

pub(super) struct WorkerCache {
    root: File,
    work: File,
    cache: File,
    work_relative: String,
    name: String,
}

impl WorkerCache {
    // Only actual WorkerFiles/GuestWork call this with their held descriptors.
    pub(super) fn create(root: &File, work: &File, work_relative: &str) -> io::Result<Self> {
        let device = root.metadata()?.dev();
        directory(root, device, false)?;
        directory(work, device, true)?;
        for _ in 0..8 {
            let name = format!("python-cache-{}", uuid::Uuid::now_v7());
            match mkdirat(work, name.as_str(), Mode::from_raw_mode(0o700)) {
                Ok(()) => {
                    let cache = walk(work, &name, device, true)?;
                    let owner = Self {
                        root: root.try_clone()?,
                        work: work.try_clone()?,
                        cache,
                        work_relative: work_relative.into(),
                        name,
                    };
                    owner.check()?;
                    return Ok(owner);
                }
                Err(rustix::io::Errno::EXIST) => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(refused("exclusive empty worker bytecode lookup required"))
    }

    pub(super) fn check(&self) -> io::Result<()> {
        let root = File::from(open(
            reasonbraid_core::repository_root()?,
            DIRECTORY,
            Mode::empty(),
        )?);
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let work = walk(&root, &self.work_relative, device, true)?;
        let cache = walk(&work, &self.name, device, true)?;
        for (held, named, private) in [
            (&self.root, &root, false),
            (&self.work, &work, true),
            (&self.cache, &cache, true),
        ] {
            directory(held, device, private)?;
            if !same_directory(&held.metadata()?, &named.metadata()?)
                || !fcntl_getfd(held)?.contains(FdFlags::CLOEXEC)
            {
                return Err(refused("original worker bytecode lookup changed"));
            }
        }
        // A fresh cursor each time; duplicating the held directory's cursor
        // would let an earlier census hide later entries. No recursion/read.
        let cursor = openat(&self.cache, ".", DIRECTORY, Mode::empty())?;
        let mut entries = Dir::new(cursor)?;
        for entry in &mut entries {
            if !matches!(entry?.file_name().to_bytes(), b"." | b"..") {
                return Err(refused("empty worker bytecode lookup required"));
            }
        }
        Ok(())
    }

    pub(super) fn argument(&self) -> io::Result<OsString> {
        self.check()?;
        let path = reasonbraid_core::repository_root()?
            .join(&self.work_relative)
            .join(&self.name);
        let mut argument = OsString::from("pycache_prefix=");
        argument.push(path);
        Ok(argument)
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;
