//! Fixed compiled mailbox snapshot and actual read-only source custody.
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::time::Instant;

use rustix::fs::{fcntl_getfl, open, openat, statat, AtFlags, Dir, FileType, Mode, OFlags};
use rustix::io::{fcntl_getfd, FdFlags};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const RECORD: &str = include_str!(concat!(env!("OUT_DIR"), "/mailbox_worker_sources.json"));
const SCRIPT: &str = "scripts/harness_mailbox_worker.py";
const SCOPE: &str = "unselected-mailbox-worker-flat-source-review";
const CONSUMER_RECORD: &str = include_str!(concat!(
    env!("OUT_DIR"),
    "/mailbox_source_worker_sources.json"
));
const CONSUMER_SCRIPT: &str = "scripts/harness_mailbox_source_worker.py";
const CONSUMER_SCOPE: &str = "unselected-mailbox-source-main-flat-source-review";
const NATIVE_SOURCE: &str = "scripts/harness_native_owned_fd.c";
const MAX_FILES: usize = 128;
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_NAMESPACE: usize = 2048;
const MAX_RECORD: usize = 256 * 1024;
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const SOURCE: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

fn refused(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn cut(deadline: Instant) -> io::Result<()> {
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "original mailbox source cut expired",
        ));
    }
    Ok(())
}
fn component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && ![".", ".."].contains(&name)
        && !name.contains('/')
        && !name.contains('\\')
        && name.chars().all(|value| value >= ' ' && value != '\u{7f}')
}
fn local_name(path: &str) -> Option<&str> {
    path.strip_prefix("scripts/").filter(|name| component(name))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    bytes: u64,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u8,
    scope: String,
    entrypoint: String,
    namespace: Vec<String>,
    sources: BTreeMap<String, Input>,
}
impl Snapshot {
    fn parse(data: &str) -> io::Result<Self> {
        Self::parse_fixed(data, SCRIPT, SCOPE)
    }
    fn parse_consumer(data: &str) -> io::Result<Self> {
        Self::parse_fixed(data, CONSUMER_SCRIPT, CONSUMER_SCOPE)
    }
    fn parse_fixed(data: &str, script: &str, scope: &str) -> io::Result<Self> {
        if data.is_empty() || data.len() > MAX_RECORD {
            return Err(refused("bounded compiled mailbox source record required"));
        }
        let snapshot: Self = serde_json::from_str(data)
            .map_err(|_| refused("closed compiled mailbox source record required"))?;
        if snapshot.version != 1
            || snapshot.scope != scope
            || snapshot.entrypoint != script
            || snapshot.sources.is_empty()
            || snapshot.sources.len() > MAX_FILES
            || !snapshot.sources.contains_key(script)
            || snapshot.namespace.len() > MAX_NAMESPACE
            || snapshot.namespace.windows(2).any(|pair| pair[0] >= pair[1])
            || snapshot
                .namespace
                .iter()
                .any(|path| local_name(path.strip_suffix('/').unwrap_or(path)).is_none())
        {
            return Err(refused("fixed unselected mailbox source record required"));
        }
        let mut total = 0_u64;
        for (name, input) in &snapshot.sources {
            if local_name(name).is_none()
                || !(name.ends_with(".py") || name == NATIVE_SOURCE)
                || input.bytes == 0
                || input.sha256.len() != 64
                || !input
                    .sha256
                    .bytes()
                    .all(|value| value.is_ascii_digit() || (b'a'..=b'f').contains(&value))
            {
                return Err(refused("bounded canonical mailbox source input required"));
            }
            total = total
                .checked_add(input.bytes)
                .filter(|total| *total <= MAX_BYTES)
                .ok_or_else(|| refused("bounded complete mailbox source bytes required"))?;
        }
        Ok(snapshot)
    }
}

#[cfg(test)]
pub(super) fn reviewed_source_count() -> usize {
    Snapshot::parse(RECORD)
        .expect("valid compiled mailbox worker review")
        .sources
        .len()
}

#[derive(PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    mode: u32,
    owner: u32,
    links: u64,
}
impl Stamp {
    fn of(value: &Metadata) -> Self {
        Self {
            bytes: value.len(),
            modified: (value.mtime(), value.mtime_nsec()),
            changed: (value.ctime(), value.ctime_nsec()),
            mode: value.mode(),
            owner: value.uid(),
            links: value.nlink(),
        }
    }
}
fn acl(file: &File) -> io::Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        crate::identity::check_no_extended_acl(file)
            .map_err(|error| io::Error::new(error.kind(), "mailbox worker source ACL refused"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = file;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "mailbox source host unqualified",
        ))
    }
}
fn directory(file: &File, device: u64) -> io::Result<Metadata> {
    let value = file.metadata()?;
    if !value.is_dir()
        || value.dev() != device
        || value.uid() != rustix::process::geteuid().as_raw()
        || value.mode() & 0o022 != 0
        || !fcntl_getfd(file)?.contains(FdFlags::CLOEXEC)
    {
        return Err(refused(
            "owned same-volume mailbox source directory required",
        ));
    }
    acl(file)?;
    Ok(value)
}
fn source(file: &File, device: u64) -> io::Result<Metadata> {
    let value = file.metadata()?;
    if !value.is_file()
        || value.dev() != device
        || value.uid() != rustix::process::geteuid().as_raw()
        || value.nlink() != 1
        || value.mode() & 0o022 != 0
        || value.len() == 0
        || value.len() > MAX_BYTES
        || !fcntl_getfd(file)?.contains(FdFlags::CLOEXEC)
    {
        return Err(refused(
            "owned same-volume read-only mailbox source required",
        ));
    }
    acl(file)?;
    Ok(value)
}
fn scripts(root: &File) -> io::Result<File> {
    let file = File::from(openat(root, "scripts", DIRECTORY, Mode::empty())?);
    directory(&file, root.metadata()?.dev())?;
    match statat(&file, ".git", AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => return Err(refused("nested repository mailbox source refused")),
        Err(rustix::io::Errno::NOENT) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(file)
}
fn namespace(scripts: &File) -> io::Result<Vec<String>> {
    // A fresh fd-relative directory stream has its own cursor; never assume
    // macOS fdescfs exposes /dev/fd/N as an enumerable directory.
    let mut stream = Dir::new(openat(scripts, ".", DIRECTORY, Mode::empty())?)?;
    let mut result = BTreeSet::new();
    for entry in &mut stream {
        let entry = entry?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|_| refused("UTF-8 mailbox source name required"))?;
        // Generated caches/desktop metadata are not portable source inputs.
        // Actual interpreter lookup must use the separately owned private
        // cache prefix before this source review can establish loaded code.
        if [".", "..", "__pycache__", ".DS_Store"].contains(&name) {
            continue;
        }
        if !component(name) {
            return Err(refused("canonical mailbox source namespace required"));
        }
        result.insert(format!("scripts/{name}"));
        let metadata = statat(scripts, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW)?;
        if matches!(
            FileType::from_raw_mode(metadata.st_mode),
            FileType::Directory | FileType::Symlink
        ) {
            result.insert(format!("scripts/{name}/"));
        }
        if result.len() > MAX_NAMESPACE {
            return Err(refused("bounded mailbox source namespace required"));
        }
    }
    Ok(result.into_iter().collect())
}
struct Held {
    file: File,
    stamp: Stamp,
    flags: OFlags,
}

pub(super) struct WorkerSources {
    root: File,
    scripts: File,
    files: BTreeMap<String, Held>,
    namespace: Vec<String>,
}
impl WorkerSources {
    pub(super) fn open(deadline: Instant) -> io::Result<Self> {
        cut(deadline)?;
        let snapshot = Snapshot::parse(RECORD)?;
        Self::open_snapshot(snapshot, deadline)
    }
    /// Fixed actual source main only. Callers cannot supply a record or entry.
    pub(super) fn open_consumer(deadline: Instant) -> io::Result<Self> {
        cut(deadline)?;
        let snapshot = Snapshot::parse_consumer(CONSUMER_RECORD)?;
        Self::open_snapshot(snapshot, deadline)
    }
    fn open_snapshot(snapshot: Snapshot, deadline: Instant) -> io::Result<Self> {
        let root = File::from(open(
            reasonbraid_core::repository_root()?,
            DIRECTORY,
            Mode::empty(),
        )?);
        Self::open_at(root, snapshot, deadline)
    }
    fn open_at(root: File, snapshot: Snapshot, deadline: Instant) -> io::Result<Self> {
        let device = root.metadata()?.dev();
        directory(&root, device)?;
        let scripts = scripts(&root)?;
        if namespace(&scripts)? != snapshot.namespace {
            return Err(refused("compiled mailbox source namespace changed"));
        }
        let mut files = BTreeMap::new();
        for (name, input) in snapshot.sources {
            cut(deadline)?;
            let file = File::from(openat(
                &scripts,
                local_name(&name).unwrap(),
                SOURCE,
                Mode::empty(),
            )?);
            let before = source(&file, device)?;
            if before.len() != input.bytes {
                return Err(refused("compiled mailbox source extent changed"));
            }
            let mut data = Vec::with_capacity(input.bytes as usize);
            (&file).take(input.bytes + 1).read_to_end(&mut data)?;
            cut(deadline)?;
            let stamp = Stamp::of(&before);
            if data.len() as u64 != input.bytes
                || stamp != Stamp::of(&source(&file, device)?)
                || format!("{:x}", Sha256::digest(&data)) != input.sha256
            {
                return Err(refused("complete original mailbox source bytes changed"));
            }
            let flags = fcntl_getfl(&file)?;
            files.insert(name, Held { file, stamp, flags });
        }
        let owner = Self {
            root,
            scripts,
            files,
            namespace: snapshot.namespace,
        };
        owner.check_at(&owner.root)?;
        cut(deadline)?;
        Ok(owner)
    }
    pub(super) fn count(&self) -> usize {
        self.files.len()
    }
    pub(super) fn check(&self) -> io::Result<()> {
        let current = File::from(open(
            reasonbraid_core::repository_root()?,
            DIRECTORY,
            Mode::empty(),
        )?);
        self.check_at(&current)
    }
    fn check_at(&self, root: &File) -> io::Result<()> {
        let held_root = self.root.metadata()?;
        let device = held_root.dev();
        let current_root = directory(root, device)?;
        directory(&self.root, device)?;
        let current_scripts = scripts(root)?;
        let held_scripts = directory(&self.scripts, device)?;
        let named_scripts = current_scripts.metadata()?;
        if (held_root.dev(), held_root.ino()) != (current_root.dev(), current_root.ino())
            || (held_scripts.dev(), held_scripts.ino())
                != (named_scripts.dev(), named_scripts.ino())
            || namespace(&self.scripts)? != self.namespace
        {
            return Err(refused("original mailbox source root or namespace changed"));
        }
        for (name, held) in &self.files {
            let named = File::from(openat(
                &self.scripts,
                local_name(name).unwrap(),
                SOURCE,
                Mode::empty(),
            )?);
            let held_metadata = source(&held.file, device)?;
            let named_metadata = source(&named, device)?;
            if (held_metadata.dev(), held_metadata.ino())
                != (named_metadata.dev(), named_metadata.ino())
                || Stamp::of(&held_metadata) != held.stamp
                || Stamp::of(&named_metadata) != held.stamp
                || fcntl_getfl(&held.file)? != held.flags
            {
                return Err(refused("original held or named mailbox source changed"));
            }
        }
        Ok(())
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::time::Duration;

    fn fixture() -> (Fixture, Snapshot) {
        let fixture = Fixture::create("mailbox-source-files", "original").unwrap();
        fs::create_dir(fixture.join("scripts")).unwrap();
        let bodies = [
            (SCRIPT, b"# fixed entrypoint\n".as_slice()),
            ("scripts/helper.py", b"VALUE = 1\n".as_slice()),
        ];
        let mut sources = serde_json::Map::new();
        for (name, data) in bodies {
            fs::write(fixture.join(name), data).unwrap();
            fs::set_permissions(fixture.join(name), fs::Permissions::from_mode(0o644)).unwrap();
            sources.insert(name.into(), serde_json::json!({"bytes":data.len(),"sha256":format!("{:x}",Sha256::digest(data))}));
        }
        let record = serde_json::json!({"version":1,"scope":SCOPE,"entrypoint":SCRIPT,
            "namespace":[SCRIPT,"scripts/helper.py"],"sources":sources});
        let snapshot = Snapshot::parse(&record.to_string()).unwrap();
        (fixture, snapshot)
    }
    #[test]
    fn portable_source_namespace_ignores_generated_metadata_but_refuses_other_candidates() {
        let (fixture, snapshot) = fixture();
        let owner = WorkerSources::open_at(
            root(&fixture),
            snapshot,
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        fs::create_dir(fixture.join("scripts/__pycache__")).unwrap();
        fs::write(
            fixture.join("scripts/__pycache__/helper.pyc"),
            b"not loaded",
        )
        .unwrap();
        fs::write(fixture.join("scripts/.DS_Store"), b"metadata").unwrap();
        owner.check_at(&owner.root).unwrap();
        fs::write(fixture.join("scripts/unreviewed.pyc"), b"not reviewed").unwrap();
        assert!(owner.check_at(&owner.root).is_err());
    }

    fn root(fixture: &Fixture) -> File {
        File::from(open(fixture.path(), DIRECTORY, Mode::empty()).unwrap())
    }

    #[test]
    fn native_owner_source_is_fixed_data_not_an_additional_entrypoint() {
        let mut record: serde_json::Value = serde_json::from_str(RECORD).unwrap();
        let sources = record["sources"].as_object_mut().unwrap();
        let native = sources
            .remove(NATIVE_SOURCE)
            .expect("compiled native source input");
        for name in ["scripts/other.c", "scripts/../harness_native_owned_fd.c"] {
            let mut changed = record.clone();
            changed["sources"][name] = native.clone();
            assert!(Snapshot::parse(&changed.to_string()).is_err());
        }
        let mut native_entrypoint: serde_json::Value = serde_json::from_str(RECORD).unwrap();
        native_entrypoint["entrypoint"] = NATIVE_SOURCE.into();
        assert!(Snapshot::parse(&native_entrypoint.to_string()).is_err());
        assert!(Snapshot::parse(RECORD)
            .unwrap()
            .sources
            .contains_key(NATIVE_SOURCE));
    }

    #[test]
    fn compiled_consumer_main_custody_is_distinct_and_retains_actual_imports() {
        let snapshot = Snapshot::parse_consumer(CONSUMER_RECORD).unwrap();
        assert!(Snapshot::parse(CONSUMER_RECORD).is_err());
        assert!(Snapshot::parse_consumer(RECORD).is_err());
        assert_eq!(snapshot.entrypoint, CONSUMER_SCRIPT);
        assert!(snapshot.sources.contains_key(CONSUMER_SCRIPT));
        assert!(!snapshot.sources.contains_key(SCRIPT));
        let cut = Instant::now() + Duration::from_secs(5);
        let owner = WorkerSources::open_consumer(cut).unwrap();
        assert_eq!(owner.count(), snapshot.sources.len());
        assert_eq!(owner.namespace, snapshot.namespace);
        owner.check().unwrap();
        owner.check().unwrap();
        for held in owner.files.values() {
            assert!(fcntl_getfd(&held.file).unwrap().contains(FdFlags::CLOEXEC));
            assert_eq!(
                fcntl_getfl(&held.file).unwrap() & OFlags::ACCMODE,
                OFlags::RDONLY
            );
        }
        assert!(WorkerSources::open_consumer(Instant::now()).is_err());
        let mut changed: serde_json::Value = serde_json::from_str(CONSUMER_RECORD).unwrap();
        changed["entrypoint"] = serde_json::json!(SCRIPT);
        assert!(Snapshot::parse_consumer(&changed.to_string()).is_err());
        println!("mailbox consumer source custody witness: fixed actual main import closure and preparation closure refuse substitution; actual read-only/CLOEXEC files, original namespace and repeated checks retained; no Child/Node/source-use qualification");
    }

    #[test]
    fn compiled_mailbox_source_set_holds_exact_files_and_repeated_fd_relative_namespace_checks() {
        let snapshot = Snapshot::parse(RECORD).unwrap();
        let owner = WorkerSources::open(Instant::now() + Duration::from_secs(5)).unwrap();
        assert_eq!(owner.count(), snapshot.sources.len());
        assert_eq!(owner.namespace, snapshot.namespace);
        owner.check().unwrap();
        owner.check().unwrap(); // The directory cursor must not be shared/consumed.
        for held in owner.files.values() {
            assert!(fcntl_getfd(&held.file).unwrap().contains(FdFlags::CLOEXEC));
            assert_eq!(held.file.metadata().unwrap().nlink(), 1);
        }
    }

    #[test]
    fn original_mailbox_source_names_bytes_links_modes_flags_and_directory_custody_refuse_changes()
    {
        for case in [
            "same-bytes",
            "bytes",
            "links",
            "mode",
            "namespace",
            "directory",
            "inherit",
        ] {
            let (fixture, snapshot) = fixture();
            let owner = WorkerSources::open_at(
                root(&fixture),
                snapshot,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
            owner.check_at(&owner.root).unwrap();
            let helper = fixture.join("scripts/helper.py");
            match case {
                "same-bytes" => {
                    let bytes = fs::read(&helper).unwrap();
                    fs::rename(&helper, fixture.join("original-helper.py")).unwrap();
                    fs::write(&helper, bytes).unwrap();
                }
                "bytes" => fs::write(&helper, b"VALUE = 2\n").unwrap(),
                "links" => fs::hard_link(&helper, fixture.join("second-link.py")).unwrap(),
                "mode" => fs::set_permissions(&helper, fs::Permissions::from_mode(0o666)).unwrap(),
                "namespace" => {
                    fs::write(fixture.join("scripts/unreviewed.so"), b"not loaded").unwrap()
                }
                "directory" => {
                    fs::rename(fixture.join("scripts"), fixture.join("original-scripts")).unwrap();
                    fs::create_dir(fixture.join("scripts")).unwrap();
                    for name in ["harness_mailbox_worker.py", "helper.py"] {
                        fs::copy(
                            fixture.join("original-scripts").join(name),
                            fixture.join("scripts").join(name),
                        )
                        .unwrap();
                    }
                }
                "inherit" => rustix::io::fcntl_setfd(
                    &owner.files["scripts/helper.py"].file,
                    FdFlags::empty(),
                )
                .unwrap(),
                _ => unreachable!(),
            }
            assert!(owner.check_at(&owner.root).is_err(), "{case}");
        }
    }

    #[test]
    fn mailbox_source_snapshot_types_bounds_original_cut_and_symlink_constructor_refuse() {
        let original: serde_json::Value = serde_json::from_str(RECORD).unwrap();
        for (name, value) in [
            ("version", serde_json::json!(true)),
            ("scope", serde_json::json!("selected")),
            ("entrypoint", serde_json::json!("scripts/other.py")),
            ("extra", serde_json::json!(0)),
        ] {
            let mut changed = original.clone();
            changed[name] = value;
            assert!(Snapshot::parse(&changed.to_string()).is_err(), "{name}");
        }
        let mut changed = original.clone();
        changed["sources"][SCRIPT]["bytes"] = serde_json::json!(MAX_BYTES + 1);
        assert!(Snapshot::parse(&changed.to_string()).is_err());
        assert!(WorkerSources::open(Instant::now()).is_err());
        let (fixture, mut snapshot) = fixture();
        fs::rename(
            fixture.join("scripts/helper.py"),
            fixture.join("original-helper.py"),
        )
        .unwrap();
        symlink("../original-helper.py", fixture.join("scripts/helper.py")).unwrap();
        // Match the observed namespace to isolate the no-follow source open.
        snapshot.namespace.push("scripts/helper.py/".into());
        assert!(WorkerSources::open_at(
            root(&fixture),
            snapshot,
            Instant::now() + Duration::from_secs(5)
        )
        .is_err());
    }
}
