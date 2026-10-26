//! Required read-only installed interpreter, selected only by the host's PATH.
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use rustix::fs::{open, Mode, OFlags};

use super::{
    refused,
    source::{acl, Stamp},
};

pub(in crate::node::host_admission) struct WorkerProgram {
    pub(in crate::node::host_admission) path: PathBuf,
    pub(in crate::node::host_admission) path_environment: OsString,
    file: File,
    stamp: Stamp,
}
impl WorkerProgram {
    pub(in crate::node::host_admission) fn find() -> io::Result<Self> {
        let path =
            std::env::var_os("PATH").ok_or_else(|| refused("host interpreter PATH missing"))?;
        let directories: Vec<_> = std::env::split_paths(&path)
            .filter(|path| path.is_absolute())
            .collect();
        let path_environment =
            std::env::join_paths(&directories).map_err(|_| refused("invalid host tool PATH"))?;
        let candidate = directories
            .iter()
            .map(|path| path.join("python3"))
            .find(|path| path.is_file())
            .ok_or_else(|| refused("fixed installed python3 missing"))?;
        let path = candidate.canonicalize()?;
        let file = File::from(open(
            &path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || ![0, rustix::process::geteuid().as_raw()].contains(&metadata.uid())
            || metadata.mode() & 0o022 != 0
            || metadata.mode() & 0o111 == 0
            || metadata.len() == 0
            || metadata.len() > 128 * 1024 * 1024
        {
            return Err(refused("trusted installed interpreter required"));
        }
        acl(&file)?;
        let program = Self {
            path,
            path_environment,
            file,
            stamp: Stamp::of(&metadata),
        };
        program.check()?;
        Ok(program)
    }
    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        let named = std::fs::symlink_metadata(&self.path)?;
        if !named.is_file()
            || Stamp::of(&named) != self.stamp
            || Stamp::of(&self.file.metadata()?) != self.stamp
        {
            return Err(refused("original installed interpreter changed"));
        }
        acl(&self.file)
    }
}
