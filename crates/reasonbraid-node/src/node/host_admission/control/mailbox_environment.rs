//! Physical mailbox inputs/fixed builder; no original host or launch permit.
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Instant;

use super::{refused, GuestWork, WorkerProgram};

pub(in crate::node) struct MailboxWorkerEnvironment {
    program: WorkerProgram,
    work: GuestWork,
}
fn cut(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "original mailbox environment cut expired",
        ));
    }
    Ok(())
}
impl MailboxWorkerEnvironment {
    pub(in crate::node) fn open(deadline: Instant) -> io::Result<Self> {
        cut(deadline)?;
        let program = WorkerProgram::find()?;
        cut(deadline)?;
        let mut work = GuestWork::create_mailbox()?;
        work.prepare_cache()?;
        let owner = Self { program, work };
        owner.check(deadline)?;
        Ok(owner)
    }
    pub(in crate::node) fn check(&self, deadline: Instant) -> io::Result<()> {
        cut(deadline)?;
        self.program.check()?;
        self.work.check()?;
        self.work.cache_argument()?;
        if !self
            .work
            .relative()
            .starts_with("target/mailbox-workers/worker-")
        {
            return Err(refused("fixed original mailbox environment required"));
        }
        self.program.check()?;
        cut(deadline)
    }
    /// Relative location DATA only; no constructor accepts it as authority.
    pub(in crate::node) fn relative(&self) -> &str {
        self.work.relative()
    }
    /// Build only the fixed mailbox main; no stdio transfer or child is created.
    pub(in crate::node) fn fixed_command(&self, deadline: Instant) -> io::Result<Command> {
        self.check(deadline)?;
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.work.relative());
        let mut command = Command::new(&self.program.path);
        command
            .args(["-I", "-B", "-S", "-X"])
            .arg(self.work.cache_argument()?)
            .arg(root.join("scripts/harness_mailbox_worker.py"))
            .current_dir(&work)
            .env_clear()
            .env("PATH", &self.program.path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        self.check(deadline)?;
        Ok(command)
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::time::Duration;

    #[test]
    fn actual_mailbox_environment_holds_installed_program_and_distinct_private_work_cache() {
        let cut = Instant::now() + Duration::from_secs(5);
        let first = MailboxWorkerEnvironment::open(cut).unwrap();
        let second = MailboxWorkerEnvironment::open(cut).unwrap();
        assert_ne!(first.relative(), second.relative());
        first.check(cut).unwrap();
        second.check(cut).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let path = root.join(first.relative());
        let metadata = fs::metadata(&path).unwrap();
        assert_eq!(metadata.dev(), fs::metadata(root).unwrap().dev());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.uid(), rustix::process::geteuid().as_raw());
        let entries: Vec<_> = fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(entries.len(), 1);
        assert!(entries[0]
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("python-cache-"));
        assert_eq!(fs::read_dir(&entries[0]).unwrap().count(), 0);
        fs::write(entries[0].join("untrusted.pyc"), b"not loaded").unwrap();
        assert!(first.check(cut).is_err());
        second.check(cut).unwrap();
        assert!(MailboxWorkerEnvironment::open(Instant::now()).is_err());
        assert!(second.check(Instant::now()).is_err());
    }
}
