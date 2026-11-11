//! Physical mailbox inputs/fixed builder; no original host or launch permit.
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

use super::{refused, GuestWork, WorkerProgram};

pub(in crate::node) struct MailboxWorkerEnvironment {
    program: WorkerProgram,
    work: GuestWork,
}

/// Terminal source resources only. Original file/key/pair/current authority
/// remains with the credential-owned factory; no Host or native-job backreference.
pub(in crate::node) struct MailboxSourceEnvironment {
    program: WorkerProgram,
    work: GuestWork,
    cut: Instant,
}
/// Actual fixed builder and its original terminal environment. No Clone,
/// serialization, public command/stdio getter or constructor from labels.
pub(in crate::node) struct MailboxSourceBuilder {
    environment: Arc<MailboxSourceEnvironment>,
    command: Command,
}
mod source_process;
pub(in crate::node) use source_process::MailboxSourceProcess;
impl MailboxSourceBuilder {
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        self.environment.check()?;
        if self.command.get_program() != self.environment.program.path.as_os_str() {
            return Err(refused("original fixed source builder required"));
        }
        self.environment.check()
    }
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

impl MailboxSourceEnvironment {
    pub(in crate::node) fn prepare_builder(self: &Arc<Self>) -> io::Result<MailboxSourceBuilder> {
        let owner = MailboxSourceBuilder {
            environment: self.clone(),
            command: self.fixed_command()?,
        };
        owner.check()?;
        Ok(owner)
    }
    #[cfg(test)]
    pub(in crate::node) fn fixed_command_for_control(&self) -> io::Result<Command> {
        self.fixed_command()
    }
    #[cfg(test)]
    pub(in crate::node) fn spawn_fixed_for_control(
        &self,
        command: &mut Option<Command>,
        child: &mut Option<std::process::Child>,
    ) -> io::Result<()> {
        self.check()?;
        // Test-only fixture uses the same reviewed exec hygiene. Its actual
        // Child is retained in the caller's slot before any later check.
        super::spawn_command(command, child)
    }
    pub(in crate::node) fn open(deadline: Instant) -> io::Result<Self> {
        cut(deadline)?;
        let program = WorkerProgram::find()?;
        cut(deadline)?;
        let mut work = GuestWork::create_mailbox_source()?;
        work.prepare_cache()?;
        let owner = Self {
            program,
            work,
            cut: deadline,
        };
        owner.check()?;
        Ok(owner)
    }
    pub(in crate::node) fn check(&self) -> io::Result<()> {
        cut(self.cut)?;
        self.program.check()?;
        self.work.check()?;
        self.work.cache_argument()?;
        if !self
            .relative()
            .starts_with("target/mailbox-source-workers/worker-")
        {
            return Err(refused(
                "fixed original mailbox source environment required",
            ));
        }
        self.program.check()?;
        cut(self.cut)
    }
    pub(in crate::node) fn relative(&self) -> &str {
        self.work.relative()
    }
    /// Fixed builder only. No caller args, stdio, main or replacement cut;
    /// original consumers must retain source/key/input guards through cleanup.
    fn fixed_command(&self) -> io::Result<Command> {
        self.check()?;
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.relative());
        let mut command = Command::new(&self.program.path);
        command
            .args(["-I", "-B", "-S", "-X"])
            .arg(self.work.cache_argument()?)
            .arg(root.join("scripts/harness_mailbox_source_worker.py"))
            .current_dir(&work)
            .env_clear()
            .env("PATH", &self.program.path_environment)
            .env("LANG", "C")
            .env("LC_ALL", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .env("XDG_CACHE_HOME", &work)
            .env("PYTHONNOUSERSITE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        self.check()?;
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
    fn actual_source_environment_retains_fixed_builder_and_distinct_private_resources() {
        let cut = Instant::now() + Duration::from_secs(5);
        let first = MailboxSourceEnvironment::open(cut).unwrap();
        let second = MailboxSourceEnvironment::open(cut).unwrap();
        let preparation = MailboxWorkerEnvironment::open(cut).unwrap();
        assert_ne!(first.relative(), second.relative());
        assert_ne!(first.relative(), preparation.relative());
        let root = reasonbraid_core::repository_root().unwrap();
        let work = root.join(first.relative());
        let metadata = fs::metadata(&work).unwrap();
        assert_eq!(metadata.dev(), fs::metadata(&root).unwrap().dev());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.uid(), rustix::process::geteuid().as_raw());
        let command = first.fixed_command().unwrap();
        assert_eq!(command.get_program(), first.program.path.as_os_str());
        assert_eq!(command.get_current_dir(), Some(work.as_path()));
        let args: Vec<_> = command.get_args().map(|value| value.to_owned()).collect();
        assert_eq!(
            args,
            vec![
                std::ffi::OsString::from("-I"),
                "-B".into(),
                "-S".into(),
                "-X".into(),
                first.work.cache_argument().unwrap(),
                root.join("scripts/harness_mailbox_source_worker.py")
                    .into_os_string()
            ]
        );
        let env: std::collections::BTreeMap<_, _> = command
            .get_envs()
            .map(|(key, value)| (key.to_owned(), value.unwrap().to_owned()))
            .collect();
        assert_eq!(env.len(), 7);
        for name in ["HOME", "TMPDIR", "XDG_CACHE_HOME"] {
            assert_eq!(
                env.get(std::ffi::OsStr::new(name))
                    .map(|value| value.as_os_str()),
                Some(work.as_os_str())
            );
        }
        assert_eq!(
            env.get(std::ffi::OsStr::new("PATH")),
            Some(&first.program.path_environment)
        );
        for (name, value) in [("LANG", "C"), ("LC_ALL", "C"), ("PYTHONNOUSERSITE", "1")] {
            assert_eq!(
                env.get(std::ffi::OsStr::new(name))
                    .map(|value| value.as_os_str()),
                Some(std::ffi::OsStr::new(value))
            );
        }
        first.check().unwrap();
        second.check().unwrap();
        preparation.check(cut).unwrap();
        println!("mailbox source builder witness: actual installed program, distinct same-volume private work/fresh lookup and fixed isolated main/args/environment; retained untouched builder only, Child0/current Node or source-use permission not observed");
    }

    #[test]
    fn source_environment_cache_and_original_cut_refuse_without_replacement_builder() {
        let cut = Instant::now() + Duration::from_secs(5);
        let first = MailboxSourceEnvironment::open(cut).unwrap();
        let second = MailboxSourceEnvironment::open(cut).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let entries: Vec<_> = fs::read_dir(root.join(first.relative()))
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
        assert!(first.check().is_err());
        assert!(first.fixed_command().is_err());
        second.check().unwrap();
        assert!(MailboxSourceEnvironment::open(Instant::now()).is_err());
    }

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
