//! Read-only held entrypoint/work guards for fixed internal workers.
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;

use rustix::fs::{mkdirat, open, openat, statat, AtFlags, Mode, OFlags};

use super::refused;

mod request;
use request::TaskRequest;
mod mailbox_request_files;
pub(in crate::node) use mailbox_request_files::{
    MailboxInputDirectories, MailboxRequestFiles, MailboxWorkCertificate,
};
mod cache;
use cache::WorkerCache;

pub(super) const SCRIPT: &str = "harness_managed_fixture_worker.py";
const SOURCE_FIXTURE_SCRIPT: &str = "harness_source_fixture_worker.py";
pub(super) const SYSTEM_SOURCE_SCRIPT: &str = "harness_system_source_worker.py";
pub(in crate::node::host_admission) const GUEST_SCRIPT: &str = "harness_managed_guest_worker.py";
pub(in crate::node::host_admission) const GUEST_BROKER_SCRIPT: &str =
    "harness_managed_guest_broker_worker.py";
pub(in crate::node::host_admission) const GUEST_SOURCE_BROKER_SCRIPT: &str =
    "harness_guest_source_broker_worker.py";
pub(in crate::node::host_admission) const GUEST_SERIAL_BROKER_SCRIPT: &str =
    "harness_serial_broker_worker.py";
pub(in crate::node::host_admission) const GUEST_ACTIONS_BROKER_SCRIPT: &str =
    "harness_actions_broker_worker.py";
pub(in crate::node::host_admission) const GUEST_TASK_BROKER_SCRIPT: &str =
    "harness_task_broker_worker.py";
pub(in crate::node::host_admission) const GUEST_SYSTEM_TASK_BROKER_SCRIPT: &str =
    "harness_system_task_broker_worker.py";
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

#[derive(Clone, Copy)]
enum FixedScript {
    Fixture,
    SourceFixture,
    SystemSource,
    Guest,
    GuestBroker,
    GuestSourceBroker,
    GuestSerialBroker,
    GuestActionsBroker,
    GuestTaskBroker,
    GuestSystemTaskBroker,
    RawRead,
}
impl FixedScript {
    fn name(self) -> &'static str {
        match self {
            Self::Fixture => SCRIPT,
            Self::SourceFixture => SOURCE_FIXTURE_SCRIPT,
            Self::SystemSource => SYSTEM_SOURCE_SCRIPT,
            Self::Guest => GUEST_SCRIPT,
            Self::GuestBroker => GUEST_BROKER_SCRIPT,
            Self::GuestSourceBroker => GUEST_SOURCE_BROKER_SCRIPT,
            Self::GuestSerialBroker => GUEST_SERIAL_BROKER_SCRIPT,
            Self::GuestActionsBroker => GUEST_ACTIONS_BROKER_SCRIPT,
            Self::GuestTaskBroker => GUEST_TASK_BROKER_SCRIPT,
            Self::GuestSystemTaskBroker => GUEST_SYSTEM_TASK_BROKER_SCRIPT,
            Self::RawRead => "harness_raw_read_helper.py",
        }
    }
}

pub(in crate::node::host_admission) struct WorkerSource {
    root: File,
    script: File,
    kind: FixedScript,
    script_stamp: Stamp,
}
impl WorkerSource {
    pub(super) fn raw_read() -> io::Result<Self> {
        Self::open(FixedScript::RawRead)
    }

    fn open(kind: FixedScript) -> io::Result<Self> {
        let root_path = reasonbraid_core::repository_root()?;
        let root = File::from(open(&root_path, DIRECTORY, Mode::empty())?);
        Self::open_at(root, kind)
    }

    fn open_at(root: File, kind: FixedScript) -> io::Result<Self> {
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let scripts = walk(&root, "scripts", device, false)?;
        let script = File::from(openat(
            &scripts,
            kind.name(),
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
            script,
            kind,
            script_stamp: Stamp::of(&metadata),
        })
    }

    pub(in crate::node::host_admission) fn guest() -> io::Result<Self> {
        Self::open(FixedScript::Guest)
    }

    pub(in crate::node::host_admission) fn guest_broker() -> io::Result<Self> {
        Self::open(FixedScript::GuestBroker)
    }

    pub(in crate::node::host_admission) fn guest_source_broker() -> io::Result<Self> {
        Self::open(FixedScript::GuestSourceBroker)
    }

    pub(in crate::node::host_admission) fn guest_serial_broker(actions: bool) -> io::Result<Self> {
        Self::open(if actions {
            FixedScript::GuestActionsBroker
        } else {
            FixedScript::GuestSerialBroker
        })
    }

    pub(in crate::node::host_admission) fn guest_task_broker() -> io::Result<Self> {
        Self::open(FixedScript::GuestTaskBroker)
    }

    pub(in crate::node::host_admission) fn guest_system_task_broker() -> io::Result<Self> {
        Self::open(FixedScript::GuestSystemTaskBroker)
    }

    pub(in crate::node::host_admission) fn script(&self) -> &'static str {
        self.kind.name()
    }

    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        // Rediscover the root; new opens validate names/permissions/volume/ACL.
        self.check_against(&Self::open(self.kind)?)
    }

    fn check_against(&self, current: &Self) -> io::Result<()> {
        if !same_directory(&self.root.metadata()?, &current.root.metadata()?)
            || Stamp::of(&self.script.metadata()?) != self.script_stamp
            || current.script_stamp != self.script_stamp
        {
            return Err(refused("original fixed worker source or work changed"));
        }
        Ok(())
    }
}

pub(in crate::node::host_admission) struct WorkerFiles {
    source: WorkerSource,
    work: File,
    work_relative: String,
    task_request: Option<TaskRequest>,
    cache: Option<WorkerCache>,
}
impl WorkerFiles {
    pub(in crate::node::host_admission) fn script(&self) -> &'static str {
        self.source.script()
    }

    pub(super) fn open(work_relative: &str) -> io::Result<Self> {
        Self::open_kind(work_relative, FixedScript::Fixture)
    }

    pub(in crate::node::host_admission) fn source_fixture(work_relative: &str) -> io::Result<Self> {
        Self::open_kind(work_relative, FixedScript::SourceFixture)
    }

    pub(in crate::node::host_admission) fn system_source(work_relative: &str) -> io::Result<Self> {
        Self::open_kind(work_relative, FixedScript::SystemSource)
    }

    fn open_kind(work_relative: &str, kind: FixedScript) -> io::Result<Self> {
        let source = WorkerSource::open(kind)?;
        let device = source.root.metadata()?.dev();
        let work = walk(&source.root, work_relative, device, true)?;
        Ok(Self {
            source,
            work,
            work_relative: work_relative.into(),
            task_request: None,
            cache: None,
        })
    }

    // Data checks used only by the actual retained task/Call preparation.
    // Keep the original descriptor/bytes through launch, grant and cleanup.
    pub(in crate::node::host_admission) fn bind_task_request(
        &mut self,
        offer: &crate::GuestCallOffer,
        maximum: u64,
        task: &crate::GuestTaskRun,
    ) -> io::Result<()> {
        self.bind_task_request_data(offer.request_bytes(), maximum, offer.request_sha256(), task)
    }

    pub(in crate::node::host_admission) fn bind_system_task_request(
        &mut self,
        offer: &crate::GuestSystemCallOffer,
        maximum: u64,
        task: &crate::GuestTaskRun,
    ) -> io::Result<()> {
        if self.script() != SYSTEM_SOURCE_SCRIPT {
            return Err(refused(
                "fixed system source required for original task request",
            ));
        }
        self.bind_task_request_data(offer.request_bytes(), maximum, offer.request_sha256(), task)
    }

    fn bind_task_request_data(
        &mut self,
        expected_bytes: u64,
        maximum: u64,
        digest: &str,
        task: &crate::GuestTaskRun,
    ) -> io::Result<()> {
        if self.task_request.is_some() {
            return Err(refused("original task request already held"));
        }
        self.check()?;
        self.task_request = Some(TaskRequest::open(
            &self.work,
            expected_bytes,
            maximum,
            digest,
            task,
        )?);
        self.check()
    }

    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        let current = Self::open_kind(&self.work_relative, self.source.kind)?;
        self.source.check_against(&current.source)?;
        if !same_directory(&self.work.metadata()?, &current.work.metadata()?) {
            return Err(refused("original fixed worker source or work changed"));
        }
        if let Some(request) = &self.task_request {
            request.check(&self.work)?;
        }
        if let Some(cache) = &self.cache {
            cache.check()?;
        }
        Ok(())
    }

    pub(in crate::node::host_admission) fn prepare_cache(&mut self) -> io::Result<()> {
        self.check()?;
        if self.cache.is_some() {
            return Err(refused("original worker cache already prepared"));
        }
        self.cache = Some(WorkerCache::create(
            &self.source.root,
            &self.work,
            &self.work_relative,
        )?);
        self.check()
    }

    pub(in crate::node::host_admission) fn cache_argument(&self) -> io::Result<std::ffi::OsString> {
        self.cache
            .as_ref()
            .ok_or_else(|| refused("original worker cache missing"))?
            .argument()
    }
}

/// One exclusive fixed-family environment; retained after process cleanup.
/// No arbitrary base, inherited cache, directory adoption or deletion API.
pub(in crate::node::host_admission) struct GuestWork {
    root: File,
    family: File,
    work: File,
    name: String,
    relative: String,
    cache: Option<WorkerCache>,
    kind: WorkFamily,
}
#[derive(Clone, Copy)]
enum WorkFamily {
    Guest,
    Mailbox,
    MailboxSource,
}
impl WorkFamily {
    fn name(self) -> &'static str {
        match self {
            Self::Guest => "guest-workers",
            Self::Mailbox => "mailbox-workers",
            Self::MailboxSource => "mailbox-source-workers",
        }
    }
}
impl GuestWork {
    pub(in crate::node::host_admission) fn create() -> io::Result<Self> {
        Self::create_family(WorkFamily::Guest)
    }

    pub(super) fn create_mailbox() -> io::Result<Self> {
        Self::create_family(WorkFamily::Mailbox)
    }

    pub(super) fn create_mailbox_source() -> io::Result<Self> {
        Self::create_family(WorkFamily::MailboxSource)
    }

    fn create_family(kind: WorkFamily) -> io::Result<Self> {
        let root_path = reasonbraid_core::repository_root()?;
        let root = File::from(open(&root_path, DIRECTORY, Mode::empty())?);
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let mode = Mode::from_raw_mode(0o700);
        match mkdirat(&root, "target", mode) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => {}
            Err(error) => return Err(error.into()),
        }
        let target = walk(&root, "target", device, false)?;
        match mkdirat(&target, kind.name(), mode) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => {}
            Err(error) => return Err(error.into()),
        }
        let family_relative = format!("target/{}", kind.name());
        let family = walk(&root, &family_relative, device, true)?;
        for _ in 0..8 {
            let name = format!("worker-{}", uuid::Uuid::now_v7());
            match mkdirat(&family, name.as_str(), mode) {
                Ok(()) => {
                    let work = walk(&family, &name, device, true)?;
                    let relative = format!("{family_relative}/{name}");
                    return Ok(Self {
                        root,
                        family,
                        work,
                        name,
                        relative,
                        cache: None,
                        kind,
                    });
                }
                Err(rustix::io::Errno::EXIST) => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(refused("exclusive private guest environment required"))
    }

    pub(in crate::node::host_admission) fn relative(&self) -> &str {
        &self.relative
    }

    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        let root_path = reasonbraid_core::repository_root()?;
        let root = File::from(open(&root_path, DIRECTORY, Mode::empty())?);
        let device = root.metadata()?.dev();
        directory(&root, device, false)?;
        let family = walk(&root, &format!("target/{}", self.kind.name()), device, true)?;
        let work = walk(&family, &self.name, device, true)?;
        if !same_directory(&self.root.metadata()?, &root.metadata()?)
            || !same_directory(&self.family.metadata()?, &family.metadata()?)
            || !same_directory(&self.work.metadata()?, &work.metadata()?)
        {
            return Err(refused("original private guest environment changed"));
        }
        if let Some(cache) = &self.cache {
            cache.check()?;
        }
        Ok(())
    }

    pub(in crate::node::host_admission) fn prepare_cache(&mut self) -> io::Result<()> {
        self.check()?;
        if self.cache.is_some() {
            return Err(refused("original worker cache already prepared"));
        }
        self.cache = Some(WorkerCache::create(&self.root, &self.work, &self.relative)?);
        self.check()
    }

    pub(in crate::node::host_admission) fn cache_argument(&self) -> io::Result<std::ffi::OsString> {
        self.cache
            .as_ref()
            .ok_or_else(|| refused("original worker cache missing"))?
            .argument()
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

#[cfg(test)]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::io::Read;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn system_task_source_holds_its_original_fixed_family_and_names() {
        let fixture = Fixture::create("system-task-source-tests", "entrypoint").unwrap();
        fs::create_dir(fixture.join("scripts")).unwrap();
        let selected = fixture
            .join("scripts")
            .join(GUEST_SYSTEM_TASK_BROKER_SCRIPT);
        let original = fixture.join("scripts").join("original-system-task.py");
        let legacy = fixture.join("scripts").join(GUEST_TASK_BROKER_SCRIPT);
        fs::write(&selected, b"fixed task source").unwrap();
        fs::write(&legacy, b"fixed task source").unwrap();
        let load = |kind| {
            let root = File::from(open(fixture.path(), DIRECTORY, Mode::empty()).unwrap());
            WorkerSource::open_at(root, kind)
        };
        let held = load(FixedScript::GuestSystemTaskBroker).unwrap();
        let fixture_held = load(FixedScript::GuestTaskBroker).unwrap();
        assert_eq!(held.script(), GUEST_SYSTEM_TASK_BROKER_SCRIPT);
        assert_eq!(fixture_held.script(), GUEST_TASK_BROKER_SCRIPT);
        held.check_against(&load(FixedScript::GuestSystemTaskBroker).unwrap())
            .unwrap();
        assert!(held.check_against(&fixture_held).is_err());
        assert!(fixture_held.check_against(&held).is_err());

        fs::rename(&selected, &original).unwrap();
        fs::write(&selected, b"fixed task source").unwrap();
        assert!(held
            .check_against(&load(FixedScript::GuestSystemTaskBroker).unwrap())
            .is_err());
        fixture_held
            .check_against(&load(FixedScript::GuestTaskBroker).unwrap())
            .unwrap();
        fs::set_permissions(&selected, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(load(FixedScript::GuestSystemTaskBroker).is_err());
        fs::remove_file(&selected).unwrap();
        symlink("original-system-task.py", &selected).unwrap();
        assert!(load(FixedScript::GuestSystemTaskBroker).is_err());
        fs::remove_file(&selected).unwrap();
        fs::hard_link(&original, &selected).unwrap();
        assert!(load(FixedScript::GuestSystemTaskBroker).is_err());
    }

    #[test]
    fn system_source_holds_its_original_fixed_family_and_names() {
        let fixture = Fixture::create("system-source-tests", "entrypoint").unwrap();
        fs::create_dir(fixture.join("scripts")).unwrap();
        let selected = fixture.join("scripts").join(SYSTEM_SOURCE_SCRIPT);
        let original = fixture.join("scripts").join("original-system-source.py");
        let legacy = fixture.join("scripts").join(SOURCE_FIXTURE_SCRIPT);
        fs::write(&selected, b"fixed system source").unwrap();
        fs::write(&legacy, b"fixed system source").unwrap();
        let load = |kind| {
            let root = File::from(open(fixture.path(), DIRECTORY, Mode::empty()).unwrap());
            WorkerSource::open_at(root, kind)
        };
        let held = load(FixedScript::SystemSource).unwrap();
        let fixture_held = load(FixedScript::SourceFixture).unwrap();
        assert_eq!(held.script(), SYSTEM_SOURCE_SCRIPT);
        assert_eq!(fixture_held.script(), SOURCE_FIXTURE_SCRIPT);
        held.check_against(&load(FixedScript::SystemSource).unwrap())
            .unwrap();
        assert!(held.check_against(&fixture_held).is_err());
        assert!(fixture_held.check_against(&held).is_err());

        fs::rename(&selected, &original).unwrap();
        fs::write(&selected, b"fixed system source").unwrap();
        assert!(held
            .check_against(&load(FixedScript::SystemSource).unwrap())
            .is_err());
        fixture_held
            .check_against(&load(FixedScript::SourceFixture).unwrap())
            .unwrap();
        fs::set_permissions(&selected, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(load(FixedScript::SystemSource).is_err());
        fs::remove_file(&selected).unwrap();
        symlink("original-system-source.py", &selected).unwrap();
        assert!(load(FixedScript::SystemSource).is_err());
        fs::remove_file(&selected).unwrap();
        fs::hard_link(&original, &selected).unwrap();
        assert!(load(FixedScript::SystemSource).is_err());
    }

    #[test]
    fn source_fixture_preparation_holds_fixed_family_and_original_private_work() {
        let fixture = Fixture::create("source-fixture-tests", "work").unwrap();
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let relative = fixture
            .path()
            .strip_prefix(&root)
            .unwrap()
            .to_str()
            .unwrap();
        let source = WorkerFiles::source_fixture(relative).unwrap();
        let legacy = WorkerFiles::open(relative).unwrap();
        assert_eq!(source.source.script(), SOURCE_FIXTURE_SCRIPT);
        assert_eq!(legacy.source.script(), SCRIPT);
        source.check().unwrap();
        legacy.check().unwrap();
        assert!(source.source.check_against(&legacy.source).is_err());
        assert!(legacy.source.check_against(&source.source).is_err());

        let displaced = fixture.join("original-work");
        fs::create_dir(&displaced).unwrap();
        let work = fixture.join("work");
        fs::create_dir(&work).unwrap();
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).unwrap();
        let relative = work.strip_prefix(&root).unwrap().to_str().unwrap();
        let held = WorkerFiles::source_fixture(relative).unwrap();
        let original = displaced.join("work");
        fs::rename(&work, &original).unwrap();
        fs::create_dir(&work).unwrap();
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            held.check().is_err(),
            "equal name cannot replace original work"
        );
        fs::remove_dir(&work).unwrap();
        symlink("original-work/work", &work).unwrap();
        assert!(held.check().is_err());
    }

    #[test]
    fn bound_guest_sources_keep_original_source_across_identical_replacement() {
        let fixture = Fixture::create("guest-source-tests", "entrypoint").unwrap();
        fs::create_dir(fixture.join("scripts")).unwrap();
        let guest = fixture.join("scripts").join(GUEST_SCRIPT);
        let original = fixture.join("scripts").join("original-guest.py");
        fs::write(&guest, b"guest parser source").unwrap();
        fs::write(fixture.join("scripts").join(SCRIPT), b"fixture source").unwrap();
        let load = |kind| {
            let root = File::from(open(fixture.path(), DIRECTORY, Mode::empty()).unwrap());
            WorkerSource::open_at(root, kind)
        };
        let held = load(FixedScript::Guest).unwrap();
        let fixture_held = load(FixedScript::Fixture).unwrap();
        let mut bytes = Vec::new();
        held.script
            .try_clone()
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, b"guest parser source");
        let mut bytes = Vec::new();
        fixture_held
            .script
            .try_clone()
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, b"fixture source");
        held.check_against(&load(FixedScript::Guest).unwrap())
            .unwrap();
        fs::rename(&guest, &original).unwrap();
        fs::write(&guest, b"guest parser source").unwrap();
        assert!(held
            .check_against(&load(FixedScript::Guest).unwrap())
            .is_err());
        fixture_held
            .check_against(&load(FixedScript::Fixture).unwrap())
            .unwrap();
        fs::set_permissions(&guest, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(load(FixedScript::Guest).is_err());
        fs::remove_file(&guest).unwrap();
        symlink("original-guest.py", &guest).unwrap();
        assert!(load(FixedScript::Guest).is_err());
    }
}
