//! Bounded local state snapshots. Network request/recovery policy belongs to the
//! caller; this module owns path binding, file lifetime and publication durability.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::{CliError, StateFile};

/// Duplicate names or thread keys are ambiguous, even if their values happen to
/// match. The ordinary BTreeMap deserializer would silently keep the last one.
pub(super) fn unique_map<'de, D, T>(deserializer: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Unique<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object with unique keys")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut entries = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, T>()? {
                if entries.insert(key, value).is_some() {
                    return Err(M::Error::custom("duplicate local state key"));
                }
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_map(Unique(PhantomData))
}

fn invalid(detail: &str) -> CliError {
    CliError::state(detail.to_owned())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Workspace {
    ReasonBraid,
    MailboxCaller,
}

/// Validate the actual encoded snapshot without touching the store. A caller
/// can establish capacity for a later phase before causing a remote effect.
pub(crate) fn check_snapshot(state: &StateFile) -> Result<(), CliError> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        codec::encode(state).map(|_| ())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = state;
        Err(invalid(
            "verified local state storage currently requires Linux or macOS",
        ))
    }
}

/// One update lifetime: fresh state is loaded only after acquiring the lock, and
/// the same descriptor remains held through asynchronous work and publication.
/// Dropping an interrupted operation releases exclusion without publishing it.
pub(crate) struct Writer {
    state: StateFile,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    publication: unix::Publication,
}

impl Writer {
    pub(crate) fn open(path: &std::path::Path) -> Result<Self, CliError> {
        Self::open_checked(path, Workspace::ReasonBraid)
    }

    pub(crate) fn open_mailbox(path: &std::path::Path) -> Result<Self, CliError> {
        Self::open_checked(path, Workspace::MailboxCaller)
    }

    fn open_checked(path: &std::path::Path, workspace: Workspace) -> Result<Self, CliError> {
        let writer = Self::open_in(path, workspace)?;
        if writer
            .state
            .bootstrap
            .as_ref()
            .is_some_and(|recovery| recovery.pending.is_some())
        {
            return Err(invalid("bootstrap recovery is pending; use the matching recovery operation before another writer"));
        }
        Ok(writer)
    }

    /// Only the bootstrap coordinator may select and reconcile pending intent.
    /// The same path, snapshot and lock checks apply to both entrypoints.
    pub(crate) fn open_recovery(path: &std::path::Path) -> Result<Self, CliError> {
        Self::open_in(path, Workspace::ReasonBraid)
    }

    fn open_in(path: &std::path::Path, workspace: Workspace) -> Result<Self, CliError> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            let publication = unix::Publication::open(path, workspace)?;
            let state = publication.load()?;
            Ok(Self { state, publication })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (path, workspace);
            Err(invalid(
                "verified local state storage currently requires Linux or macOS",
            ))
        }
    }

    pub(crate) fn state(&self) -> &StateFile {
        &self.state
    }

    pub(crate) fn state_mut(&mut self) -> &mut StateFile {
        &mut self.state
    }

    /// Publish an intermediate snapshot while retaining this operation's lock.
    pub(crate) fn persist(&self) -> Result<(), CliError> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            self.publication.publish(&codec::encode(&self.state)?)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            Err(invalid(
                "verified local state storage currently requires Linux or macOS",
            ))
        }
    }
    pub(crate) fn publish(self) -> Result<(), CliError> {
        self.persist()
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod codec {
    use super::{invalid, CliError, StateFile};
    use crate::{bootstrap_state::canonical_server, MAILBOX_CONNECTION_STATE_VERSION};
    use reasonbraid_core::{AgentRoleId, HumanPrincipalId, TenantId, ThreadId};
    use std::fmt;
    use std::io::{self, Write};
    use std::str::FromStr;

    pub(super) const MAX_STATE_BYTES: usize = 8 * 1024 * 1024;
    fn canonical<T: FromStr + fmt::Display>(raw: &str) -> bool {
        raw.parse::<T>().is_ok_and(|id| id.to_string() == raw)
    }

    fn validate(state: &StateFile) -> Result<(), CliError> {
        if state.version > MAILBOX_CONNECTION_STATE_VERSION
            || (state.version == 0 && (!state.principals.is_empty() || !state.threads.is_empty()))
            || (state.version < 2 && state.bootstrap.is_some())
            || (state.version == 2 && state.bootstrap.is_none())
        {
            return Err(invalid("unsupported or inconsistent local state version"));
        }
        if let Some(recovery) = &state.bootstrap {
            crate::bootstrap_state::validate(recovery)?;
        }
        for principal in state.principals.values() {
            let id_valid = match principal.kind.as_str() {
                "human" => canonical::<HumanPrincipalId>(&principal.id),
                "role" => canonical::<AgentRoleId>(&principal.id),
                _ => false,
            };
            if !id_valid || !canonical::<TenantId>(&principal.tenant) {
                return Err(invalid(
                    "local principal kind, identity or tenant is malformed",
                ));
            }
            if let Some(server) = principal.server.as_deref() {
                if state.version < MAILBOX_CONNECTION_STATE_VERSION
                    || principal.kind != "role"
                    || canonical_server(server).as_deref().ok() != Some(server)
                {
                    return Err(invalid("local role server binding is malformed"));
                }
            }
        }
        for (id, thread) in &state.threads {
            if !canonical::<ThreadId>(id) || !canonical::<TenantId>(&thread.tenant_id) {
                return Err(invalid("local thread identity or tenant is malformed"));
            }
        }
        Ok(())
    }

    pub(super) fn decode(raw: &[u8]) -> Result<StateFile, CliError> {
        // Deserialize the original bytes so duplicate struct fields and map keys
        // cannot be normalized away by a serde_json::Value intermediary.
        let state: StateFile = serde_json::from_slice(raw).map_err(|_| {
            invalid("local state JSON is malformed or has unknown/duplicate fields")
        })?;
        let shape: serde_json::Value =
            serde_json::from_slice(raw).map_err(|_| invalid("local state JSON is malformed"))?;
        if !shape.is_object()
            || ["principals", "threads"].iter().any(|field| {
                shape[*field]
                    .as_object()
                    .is_none_or(|entries| entries.values().any(|value| !value.is_object()))
            })
        {
            return Err(invalid("local state and its records must be JSON objects"));
        }
        crate::bootstrap_state::validate_shape(&shape, state.version)?;
        if state.version < MAILBOX_CONNECTION_STATE_VERSION
            && shape["principals"].as_object().is_some_and(|principals| {
                principals
                    .values()
                    .any(|entry| entry.get("server").is_some())
            })
        {
            return Err(invalid(
                "local role server binding requires state version three",
            ));
        }
        validate(&state)?;
        Ok(state)
    }

    pub(super) fn encode(state: &StateFile) -> Result<Vec<u8>, CliError> {
        validate(state)?;
        struct Bounded(Vec<u8>);
        impl Write for Bounded {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if bytes.len() > MAX_STATE_BYTES.saturating_sub(self.0.len()) {
                    return Err(io::Error::other("local state exceeds the 8 MiB limit"));
                }
                self.0.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut bytes = Bounded(Vec::new());
        serde_json::to_writer_pretty(&mut bytes, state)
            .map_err(|_| invalid("cannot encode local state within the 8 MiB limit"))?;
        Ok(bytes.0)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) use unix::{load, save};

pub(crate) fn load_mailbox(path: &std::path::Path) -> Result<StateFile, CliError> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::load_in(path, Workspace::MailboxCaller)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        load(path)
    }
}

/// A separate mailbox record under the same descriptor-relative path and lock
/// checks as the mailbox state. The caller owns its codec and transitions.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use unix::{
    mailbox_workspace_root, open_mailbox_worktree_input, read_mailbox_host_profile,
    read_optional_mailbox_host_profile, require_ignored_mailbox_host_profile,
    verify_mailbox_checkpoint, MailboxRecord, MailboxRecordReader, MailboxRecordScope,
};

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
pub(crate) use unix::after_next_snapshot_open;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn load(_: &std::path::Path) -> Result<StateFile, CliError> {
    Err(invalid(
        "verified local state storage currently requires Linux or macOS",
    ))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn save(_: &std::path::Path, _: &StateFile) -> Result<(), CliError> {
    Err(invalid(
        "verified local state storage currently requires Linux or macOS",
    ))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix {
    use std::ffi::OsString;
    use std::fs::{File, Metadata};
    use std::io::{Read, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Component, Path, PathBuf};
    use std::process::Command;

    use rustix::fs::{self, AtFlags, FlockOperation, Mode, OFlags};
    use rustix::io::Errno;

    use super::codec::{decode, encode, MAX_STATE_BYTES};
    use super::{invalid, CliError, StateFile, Workspace};

    const STATE: &str = "state.json";
    const LOCK: &str = "state.lock";
    const NEXT: &str = "state.json.next";
    const MAILBOX_WORKTREE_REQUIRED: &str =
        "run rb mailbox from within your Git worktree. Open /onboarding/guide on your ReasonBraid server for the direct HTTP inbox and event stream.";
    const DIRECTORY: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::CLOEXEC)
        .union(OFlags::NOFOLLOW);
    const READ_FILE: OFlags = OFlags::RDONLY
        .union(OFlags::CLOEXEC)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK);

    #[cfg(test)]
    type SnapshotOpen = Box<dyn FnOnce(&File)>;

    #[cfg(test)]
    thread_local! {
        static AFTER_SNAPSHOT_OPEN: std::cell::Cell<Option<SnapshotOpen>> =
            const { std::cell::Cell::new(None) };
    }

    #[cfg(test)]
    pub(crate) fn after_next_snapshot_open(callback: impl FnOnce(&File) + 'static) {
        AFTER_SNAPSHOT_OPEN.set(Some(Box::new(callback)));
    }

    /// Own exclusion separately from the descriptor's reference count. Forked
    /// children can retain the open-file description before close-on-exec runs.
    struct StateLock {
        file: File,
    }

    impl Drop for StateLock {
        fn drop(&mut self) {
            // Unlock the shared description while our valid descriptor still
            // exists, including error/unwind paths. File close remains the
            // fallback if the OS unexpectedly refuses this nonblocking unlock.
            let _ = rustix::io::retry_on_intr(|| fs::flock(&self.file, FlockOperation::Unlock));
        }
    }

    fn failure(operation: &str, error: impl std::fmt::Display) -> CliError {
        invalid(&format!("local state {operation}: {error}"))
    }

    fn synchronize(file: &File) -> Result<(), CliError> {
        fs::fsync(file).map_err(|error| failure("synchronization failed", error))?;
        #[cfg(target_os = "macos")]
        fs::fcntl_fullfsync(file).map_err(|error| failure("full synchronization failed", error))?;
        Ok(())
    }

    fn unsafe_metadata() -> CliError {
        invalid("local state requires owned, non-writable-by-others directories and single-link regular files on the repository volume")
    }

    fn owned_metadata(file: &File, device: u64, directory: bool) -> Result<Metadata, CliError> {
        let meta = file
            .metadata()
            .map_err(|error| failure("metadata failed", error))?;
        let correct_type = if directory {
            meta.is_dir()
        } else {
            meta.is_file()
        };
        if !correct_type
            || meta.dev() != device
            || meta.uid() != rustix::process::geteuid().as_raw()
            || meta.mode() & 0o022 != 0
        {
            return Err(unsafe_metadata());
        }
        Ok(meta)
    }

    fn require_single_link(meta: &Metadata) -> Result<(), CliError> {
        if meta.nlink() != 1 {
            return Err(unsafe_metadata());
        }
        Ok(())
    }

    fn metadata(file: &File, device: u64, directory: bool) -> Result<Metadata, CliError> {
        let meta = owned_metadata(file, device, directory)?;
        if !directory {
            require_single_link(&meta)?;
        }
        Ok(meta)
    }

    fn reasonbraid_source(path: &Path) -> bool {
        path.join("Cargo.toml").is_file()
            && path.join("crates/reasonbraid-cli/Cargo.toml").is_file()
            && path.join("migrations").is_dir()
    }

    fn repository(cwd: &Path) -> Result<&Path, CliError> {
        cwd.ancestors()
            .find(|path| reasonbraid_source(path))
            .ok_or_else(|| invalid("run rb from within the ReasonBraid repository"))
    }

    fn mailbox_repository(cwd: &Path) -> Result<&Path, CliError> {
        for path in cwd.ancestors() {
            match std::fs::symlink_metadata(path.join(".git")) {
                Ok(marker) if marker.is_file() || marker.is_dir() => return Ok(path),
                Ok(_) => {
                    return Err(invalid(
                        "the current Git worktree has an unsafe .git marker",
                    ))
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => return Err(failure("Git worktree lookup failed", error)),
            }
        }
        repository(cwd).map_err(|_| invalid(MAILBOX_WORKTREE_REQUIRED))
    }

    pub(crate) fn mailbox_workspace_root() -> Result<std::path::PathBuf, CliError> {
        let cwd = std::env::current_dir()
            .map_err(|error| failure("current worktree lookup failed", error))?;
        Ok(mailbox_repository(&cwd)?.to_path_buf())
    }

    fn worktree_git(root: &Path) -> Command {
        // A harness may inherit Git variables for a different checkout. Git
        // should validate only the caller's worktree and its ignore rules.
        let mut git = Command::new("git");
        git.current_dir(root);
        for (name, _) in
            std::env::vars_os().filter(|(name, _)| name.as_bytes().starts_with(b"GIT_"))
        {
            git.env_remove(name);
        }
        git
    }

    fn require_git_worktree(root: &Path) -> Result<(), CliError> {
        let worktree = worktree_git(root)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .map_err(|error| failure("could not locate the Git worktree", error))?;
        if !worktree.status.success()
            || worktree.stdout.strip_suffix(b"\n") != Some(root.as_os_str().as_bytes())
        {
            return Err(invalid(MAILBOX_WORKTREE_REQUIRED));
        }
        Ok(())
    }

    /// Check the caller's exact committed revision and return its resume blob.
    pub(crate) fn verify_mailbox_checkpoint(
        expected_revision: &str,
        resume_pointer: &Path,
    ) -> Result<String, CliError> {
        if resume_pointer.as_os_str().is_empty()
            || !resume_pointer
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(invalid(
                "The resume pointer must be relative to the worktree root.",
            ));
        }
        let resume_pointer = resume_pointer
            .to_str()
            .ok_or_else(|| invalid("The resume pointer must be a UTF-8 path."))?;
        let root = mailbox_workspace_root()?;
        require_git_worktree(&root)?;
        let inspect_git = |args: &[&str]| {
            let result = worktree_git(&root)
                .args([
                    "--no-optional-locks",
                    "--literal-pathspecs",
                    "-c",
                    "core.fsmonitor=false",
                ])
                .args(args)
                .output()
                .map_err(|error| failure("could not inspect the Git checkpoint", error))?;
            if !result.status.success() {
                return Err(invalid("Git could not inspect the handoff checkpoint."));
            }
            Ok(result.stdout)
        };
        let head = || inspect_git(&["rev-parse", "--verify", "HEAD"]);
        let revision = head()?;
        if revision.strip_suffix(b"\n") != Some(expected_revision.as_bytes()) {
            return Err(invalid(
                "The checkout no longer matches the reported full commit ID.",
            ));
        }
        let entry = inspect_git(&["ls-tree", "-lz", expected_revision, "--", resume_pointer])?;
        let resume_blob = std::str::from_utf8(&entry)
            .ok()
            .and_then(|entry| entry.strip_suffix('\0'))
            .and_then(|entry| entry.split_once('\t'))
            .filter(|(_, path)| *path == resume_pointer)
            .and_then(|(metadata, _)| {
                let mut fields = metadata.split_ascii_whitespace();
                match (
                    fields.next(),
                    fields.next(),
                    fields.next(),
                    fields.next(),
                    fields.next(),
                ) {
                    (Some("100644" | "100755"), Some("blob"), Some(blob), Some(size), None)
                        if size.parse::<u64>().is_ok_and(|size| size > 0) =>
                    {
                        Some(blob.to_owned())
                    }
                    _ => None,
                }
            })
            .ok_or_else(|| {
                invalid("The exact commit must contain a nonempty regular resume file.")
            })?;
        if !inspect_git(&[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignore-submodules=dirty",
        ])?
        .is_empty()
        {
            return Err(invalid("The worktree has uncommitted changes."));
        }
        if head()? != revision {
            return Err(invalid(
                "The committed revision changed while checking the handoff.",
            ));
        }
        Ok(resume_blob)
    }

    fn require_ignored_state(root: &Path, relative: &Path) -> Result<(), CliError> {
        require_git_worktree(root)?;
        let result = worktree_git(root)
            .args(["check-ignore", "--"])
            .args([STATE, LOCK, NEXT].map(|name| Path::new(".").join(relative).join(name)))
            .output()
            .map_err(|error| failure("could not check Git ignore rules", error))?;
        let ignored_files = result
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty());
        // Git emits one quoted line per ignored input. Tracked inputs are not
        // emitted, even if an ignore rule would otherwise match them.
        if !result.status.success() || ignored_files.count() != 3 {
            return Err(invalid(
                "set REASONBRAID_CLI_STATE to an ignored directory in this worktree",
            ));
        }
        Ok(())
    }

    fn components(path: &Path) -> Result<Vec<OsString>, CliError> {
        let mut parts = Vec::new();
        for part in path.components() {
            match part {
                Component::Normal(name) => {
                    if parts.len() == 64 {
                        return Err(invalid("local state path exceeds 64 components"));
                    }
                    parts.push(name.to_owned());
                }
                Component::CurDir => (),
                _ => {
                    return Err(invalid(
                        "local state path must stay inside the repository without parent traversal",
                    ))
                }
            }
        }
        if parts.is_empty() {
            return Err(invalid(
                "local state needs a directory below the repository root",
            ));
        }
        Ok(parts)
    }

    fn check_mailbox_components(parts: &[OsString]) -> Result<(), CliError> {
        if parts.iter().any(|part| part == ".git") {
            return Err(invalid(
                "select a local state directory outside Git metadata",
            ));
        }
        Ok(())
    }

    fn descend(
        root: &File,
        parts: &[OsString],
        device: u64,
        create: bool,
        guard_worktree: bool,
    ) -> Result<Option<File>, CliError> {
        let mut parent = root
            .try_clone()
            .map_err(|error| failure("directory handle failed", error))?;
        for part in parts {
            let next = match fs::openat(&parent, part, DIRECTORY, Mode::empty()) {
                Ok(fd) => File::from(fd),
                Err(Errno::NOENT) if !create => return Ok(None),
                Err(Errno::NOENT) => {
                    match fs::mkdirat(&parent, part, Mode::from_raw_mode(0o700)) {
                        Ok(()) | Err(Errno::EXIST) => (),
                        Err(error) => return Err(failure("directory creation failed", error)),
                    }
                    File::from(
                        fs::openat(&parent, part, DIRECTORY, Mode::empty())
                            .map_err(|error| failure("directory open failed", error))?,
                    )
                }
                Err(error) => return Err(failure("directory open failed", error)),
            };
            metadata(&next, device, true)?;
            if guard_worktree {
                match fs::statat(&next, ".git", AtFlags::SYMLINK_NOFOLLOW) {
                    Err(Errno::NOENT) => (),
                    Err(error) => return Err(failure("nested worktree check failed", error)),
                    Ok(_) => {
                        return Err(invalid(
                            "the local state path enters a different Git worktree",
                        ))
                    }
                }
            }
            if create {
                synchronize(&parent)?;
            }
            parent = next;
        }
        if create {
            synchronize(&parent)?;
        }
        Ok(Some(parent))
    }

    struct Directory {
        file: File,
        device: u64,
        mailbox: Option<MailboxLocation>,
        #[cfg(test)]
        fault: Option<Checkpoint>,
    }

    struct MailboxLocation {
        root: PathBuf,
        relative: PathBuf,
    }

    enum SnapshotRead {
        Strict,
        Polling,
        Current,
        CurrentState,
    }

    impl Directory {
        fn open(path: &Path, create: bool, workspace: Workspace) -> Result<Option<Self>, CliError> {
            let cwd = std::env::current_dir()
                .map_err(|error| failure("current directory unavailable", error))?;
            Self::from_cwd(path, create, &cwd, workspace)
        }

        fn from_cwd(
            path: &Path,
            create: bool,
            cwd: &Path,
            workspace: Workspace,
        ) -> Result<Option<Self>, CliError> {
            let guard_worktree = workspace == Workspace::MailboxCaller;
            let root_path = if guard_worktree {
                mailbox_repository(cwd)?
            } else {
                repository(cwd)?
            };
            let relative = if path.is_absolute() {
                path.strip_prefix(root_path).map_err(|_| {
                    invalid("absolute local state path is outside the current repository")
                })?
            } else {
                path
            };
            let parts = components(relative)?;
            if guard_worktree {
                check_mailbox_components(&parts)?;
                if !reasonbraid_source(root_path) {
                    require_ignored_state(root_path, relative)?;
                }
            }
            let root = File::from(
                fs::open(root_path, DIRECTORY, Mode::empty())
                    .map_err(|error| failure("repository open failed", error))?,
            );
            let device = root
                .metadata()
                .map_err(|error| failure("repository metadata failed", error))?
                .dev();
            metadata(&root, device, true)?;
            // Old releases interpreted relative input from CWD. Do not silently
            // abandon an existing different store when adopting root-relative input.
            if !path.is_absolute() && cwd != root_path {
                let legacy = cwd
                    .strip_prefix(root_path)
                    .map_err(|_| invalid("current directory left the repository"))?
                    .join(relative);
                let legacy_parts = components(&legacy)?;
                if descend(&root, &legacy_parts, device, false, guard_worktree)?.is_some() {
                    return Err(invalid(
                        "ambiguous legacy CWD-relative state directory; run from the repository root with the intended repository-relative state path",
                    ));
                }
            }
            Ok(
                descend(&root, &parts, device, create, guard_worktree)?.map(|file| Self {
                    file,
                    device,
                    mailbox: guard_worktree.then(|| MailboxLocation {
                        root: root_path.to_owned(),
                        relative: relative.to_owned(),
                    }),
                    #[cfg(test)]
                    fault: None,
                }),
            )
        }

        fn mailbox_descendant(&self, path: &Path, create: bool) -> Result<Option<Self>, CliError> {
            let location = self
                .mailbox
                .as_ref()
                .ok_or_else(|| invalid("missing mailbox state location"))?;
            let parts = components(path)?;
            check_mailbox_components(&parts)?;
            let relative = location.relative.join(path);
            if !reasonbraid_source(&location.root) {
                require_ignored_state(&location.root, &relative)?;
            }
            Ok(
                descend(&self.file, &parts, self.device, create, true)?.map(|file| Self {
                    file,
                    device: self.device,
                    mailbox: Some(MailboxLocation {
                        root: location.root.clone(),
                        relative,
                    }),
                    #[cfg(test)]
                    fault: None,
                }),
            )
        }

        fn open_descriptor(&self, name: &str) -> Result<Option<File>, CliError> {
            match fs::openat(&self.file, name, READ_FILE, Mode::empty()) {
                Ok(fd) => Ok(Some(File::from(fd))),
                Err(Errno::NOENT) => Ok(None),
                Err(error) => Err(failure("file open failed", error)),
            }
        }

        fn open_file(&self, name: &str) -> Result<Option<File>, CliError> {
            let file = self.open_descriptor(name)?;
            if let Some(file) = &file {
                metadata(file, self.device, false)?;
            }
            Ok(file)
        }

        fn load(&self, purpose: SnapshotRead) -> Result<StateFile, CliError> {
            self.read_snapshot(purpose)?
                .map_or_else(|| Ok(StateFile::default()), |bytes| decode(&bytes))
        }

        fn read_bytes(&self) -> Result<Option<Vec<u8>>, CliError> {
            self.read_snapshot(SnapshotRead::Strict)
        }

        fn read_snapshot(&self, purpose: SnapshotRead) -> Result<Option<Vec<u8>>, CliError> {
            // A live reader can retry a replacement without waiting on the writer.
            const MAX_REOPENS: u8 = 2;
            let mut remaining_reopens = MAX_REOPENS;
            let (file, meta) = loop {
                let Some(file) = self.open_descriptor(STATE)? else {
                    if matches!(purpose, SnapshotRead::CurrentState)
                        && remaining_reopens < MAX_REOPENS
                    {
                        return Err(invalid("local state disappeared while being read"));
                    }
                    return Ok(None);
                };
                #[cfg(test)]
                if let Some(after_open) = AFTER_SNAPSHOT_OPEN.take() {
                    after_open(&file);
                }
                let meta = owned_metadata(&file, self.device, false)?;
                if meta.nlink() == 0 {
                    match purpose {
                        SnapshotRead::Polling => return Ok(None),
                        SnapshotRead::Current | SnapshotRead::CurrentState
                            if remaining_reopens > 0 =>
                        {
                            remaining_reopens -= 1;
                            continue;
                        }
                        SnapshotRead::Current | SnapshotRead::CurrentState => {
                            return Err(invalid("local state changed repeatedly while being read"));
                        }
                        SnapshotRead::Strict => (),
                    }
                }
                require_single_link(&meta)?;
                break (file, meta);
            };
            if meta.len() > MAX_STATE_BYTES as u64 {
                return Err(invalid("local state exceeds the 8 MiB limit"));
            }
            let mut bytes = Vec::new();
            file.take(MAX_STATE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| failure("read failed", error))?;
            if bytes.len() > MAX_STATE_BYTES {
                return Err(invalid("local state exceeds the 8 MiB limit"));
            }
            Ok(Some(bytes))
        }

        fn lock(&self) -> Result<StateLock, CliError> {
            self.lock_with_retries(0)
        }

        fn lock_with_retries(&self, mut retries: u8) -> Result<StateLock, CliError> {
            let file = File::from(
                fs::openat(
                    &self.file,
                    LOCK,
                    OFlags::RDWR
                        | OFlags::CREATE
                        | OFlags::CLOEXEC
                        | OFlags::NOFOLLOW
                        | OFlags::NONBLOCK,
                    Mode::from_raw_mode(0o600),
                )
                .map_err(|error| failure("lock open failed", error))?,
            );
            metadata(&file, self.device, false)?;
            let acquired = loop {
                match fs::flock(&file, FlockOperation::NonBlockingLockExclusive) {
                    Err(Errno::WOULDBLOCK) if retries > 0 => {
                        retries -= 1;
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    result => break result,
                }
            };
            acquired.map_err(|error| {
                if error == Errno::WOULDBLOCK {
                    // The holder is a writer, or a process a killed writer started
                    // that still shares its lock (`SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.2`):
                    // the latter never "finishes" as a writer would.
                    invalid(
                        "another process holds this directory's state lock (a writer, or a process a writer started); retry after it exits",
                    )
                } else {
                    failure("lock failed", error)
                }
            })?;
            // Install release ownership before any later fallible validation.
            let held = StateLock { file };
            self.check_lock(&held.file)?;
            synchronize(&self.file)?;
            Ok(held)
        }

        fn check_lock(&self, held: &File) -> Result<Metadata, CliError> {
            let current = self
                .open_file(LOCK)?
                .ok_or_else(|| invalid("local state lock was removed while held"))?;
            let a = held
                .metadata()
                .map_err(|error| failure("lock metadata failed", error))?;
            let b = metadata(&current, self.device, false)?;
            if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
                return Err(invalid("local state lock identity changed while held"));
            }
            metadata(held, self.device, false)
        }

        fn checkpoint(&self, point: Checkpoint) -> Result<(), CliError> {
            #[cfg(test)]
            if self.fault == Some(point) {
                return Err(invalid("owned publication fault"));
            }
            crate::kill_point::reached(point.name());
            Ok(())
        }

        fn publish(&self, held: &File, bytes: &[u8]) -> Result<(), CliError> {
            self.check_lock(held)?;
            // Refuse corrupt/linked current state instead of silently erasing it.
            let current = self.load(SnapshotRead::Strict)?;
            // Validate continuity against the exact encoded replacement, before
            // any working-file cleanup or write can change the old snapshot.
            let replacement = decode(bytes)?;
            crate::bootstrap_state::validate_transition(&current, &replacement)?;
            self.replace(held, bytes)
        }

        fn replace(&self, held: &File, bytes: &[u8]) -> Result<(), CliError> {
            // NEXT is a reserved private working file, never a source of truth.
            // Only remove an owned, private, bounded single-link regular residue.
            if let Some(stale) = self.open_file(NEXT)? {
                let meta = metadata(&stale, self.device, false)?;
                if meta.mode() & 0o7777 != 0o600 || meta.len() > MAX_STATE_BYTES as u64 {
                    return Err(invalid(
                        "ambiguous local state working file; preserve it for inspection",
                    ));
                }
                fs::unlinkat(&self.file, NEXT, AtFlags::empty())
                    .map_err(|error| failure("working-file cleanup failed", error))?;
                synchronize(&self.file)?;
            }
            let mut next = File::from(
                fs::openat(
                    &self.file,
                    NEXT,
                    OFlags::WRONLY
                        | OFlags::CREATE
                        | OFlags::EXCL
                        | OFlags::CLOEXEC
                        | OFlags::NOFOLLOW,
                    Mode::from_raw_mode(0o600),
                )
                .map_err(|error| failure("working-file creation failed", error))?,
            );
            metadata(&next, self.device, false)?;
            let mut replacing = false;
            let result = (|| {
                self.checkpoint(Checkpoint::Created)?;
                next.write_all(bytes)
                    .map_err(|error| failure("write failed", error))?;
                self.checkpoint(Checkpoint::Written)?;
                synchronize(&next)?;
                self.checkpoint(Checkpoint::FileSynced)?;
                self.check_lock(held)?;
                replacing = true;
                fs::renameat(&self.file, NEXT, &self.file, STATE)
                    .map_err(|error| failure("replacement failed", error))?;
                self.checkpoint(Checkpoint::Renamed)?;
                synchronize(&self.file)?;
                self.checkpoint(Checkpoint::DirectorySynced)?;
                Ok(())
            })();
            if let Err(error) = result {
                // Preserve the exact reserved residue on error. The next holder
                // validates it before cleanup; never unlink a possibly swapped
                // pathname during failure unwinding or delete the published file.
                return Err(if replacing {
                    invalid(&format!(
                        "local state replacement/durability is unconfirmed: {error}"
                    ))
                } else {
                    error
                });
            }
            Ok(())
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Checkpoint {
        Created,
        Written,
        FileSynced,
        Renamed,
        DirectorySynced,
    }

    impl Checkpoint {
        /// The kill-point name (`crate::kill_point`).
        fn name(self) -> &'static str {
            match self {
                Checkpoint::Created => "publish:Created",
                Checkpoint::Written => "publish:Written",
                Checkpoint::FileSynced => "publish:FileSynced",
                Checkpoint::Renamed => "publish:Renamed",
                Checkpoint::DirectorySynced => "publish:DirectorySynced",
            }
        }
    }

    pub(crate) fn load(path: &Path) -> Result<StateFile, CliError> {
        load_in(path, Workspace::ReasonBraid)
    }

    pub(super) fn load_in(path: &Path, workspace: Workspace) -> Result<StateFile, CliError> {
        Directory::open(path, false, workspace)?.map_or_else(
            || Ok(StateFile::default()),
            |dir| dir.load(SnapshotRead::CurrentState),
        )
    }

    pub(super) struct Publication {
        directory: Directory,
        lock: StateLock,
    }

    impl Publication {
        pub(super) fn open(path: &Path, workspace: Workspace) -> Result<Self, CliError> {
            let directory = Directory::open(path, true, workspace)?
                .ok_or_else(|| invalid("local state directory is missing"))?;
            let lock = directory.lock()?;
            Ok(Self { directory, lock })
        }

        pub(super) fn load(&self) -> Result<StateFile, CliError> {
            self.directory.load(SnapshotRead::Strict)
        }

        pub(super) fn publish(&self, bytes: &[u8]) -> Result<(), CliError> {
            self.directory.publish(&self.lock.file, bytes)
        }
    }

    pub(crate) struct MailboxRecord(Publication);

    pub(crate) struct MailboxRecordReader(Directory);

    /// A mailbox record's verified directory, with optional writer ownership.
    #[derive(Clone, Copy)]
    pub(crate) struct MailboxRecordScope<'a> {
        directory: &'a Directory,
        lock: Option<&'a File>,
    }

    impl MailboxRecordScope<'_> {
        pub(crate) fn read_child(self, path: &Path) -> Result<Option<Vec<u8>>, CliError> {
            self.directory
                .mailbox_descendant(path, false)?
                .map_or(Ok(None), |directory| {
                    directory.read_snapshot(SnapshotRead::Current)
                })
        }

        pub(crate) fn open_child(self, path: &Path) -> Result<MailboxRecord, CliError> {
            let parent_lock = self
                .lock
                .ok_or_else(|| invalid("mailbox descendants require an owned writer"))?;
            self.directory.check_lock(parent_lock)?;
            let directory = self
                .directory
                .mailbox_descendant(path, true)?
                .ok_or_else(|| invalid("local state directory is missing"))?;
            let lock = directory.lock()?;
            Ok(MailboxRecord(Publication { directory, lock }))
        }
    }

    pub(crate) fn read_mailbox_host_profile(path: &Path) -> Result<Vec<u8>, CliError> {
        read_optional_mailbox_host_profile(path)?
            .ok_or_else(|| invalid("use a private host profile in the current Git worktree"))
    }

    pub(crate) fn require_ignored_mailbox_host_profile(path: &Path) -> Result<(), CliError> {
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(name) if name != ".git"))
        {
            return Err(invalid("use an ignored host profile file in this worktree"));
        }
        let root = mailbox_workspace_root()?;
        require_git_worktree(&root)?;
        let result = worktree_git(&root)
            .args(["check-ignore", "--quiet", "--"])
            .arg(Path::new(".").join(path))
            .output()
            .map_err(|error| failure("could not check Git ignore rules", error))?;
        if !result.status.success() {
            return Err(invalid("use an ignored host profile file in this worktree"));
        }
        Ok(())
    }

    pub(crate) fn read_optional_mailbox_host_profile(
        path: &Path,
    ) -> Result<Option<Vec<u8>>, CliError> {
        const MAX_PROFILE_BYTES: u64 = 16 * 1024;
        let invalid_profile = || invalid("use a private host profile in the current Git worktree");
        let Some(file) = open_mailbox_worktree_input(path)? else {
            return Ok(None);
        };
        if file.metadata().map_err(|_| invalid_profile())?.mode() & 0o077 != 0 {
            return Err(invalid_profile());
        }
        let mut bytes = Vec::new();
        file.take(MAX_PROFILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid_profile())?;
        if bytes.len() as u64 > MAX_PROFILE_BYTES {
            return Err(invalid("host profile exceeds the 16 KiB limit"));
        }
        Ok(Some(bytes))
    }

    pub(crate) fn open_mailbox_worktree_input(path: &Path) -> Result<Option<File>, CliError> {
        let invalid_path = || invalid("use a private host profile in the current Git worktree");
        if path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(invalid_path());
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| *name != ".git")
            .ok_or_else(invalid_path)?;
        let parent = path.parent().ok_or_else(invalid_path)?;
        let Some(directory) = Directory::open(parent, false, Workspace::MailboxCaller)? else {
            return Ok(None);
        };
        directory.open_file(name)
    }

    impl MailboxRecordReader {
        pub(crate) fn scope(&self) -> MailboxRecordScope<'_> {
            MailboxRecordScope {
                directory: &self.0,
                lock: None,
            }
        }

        pub(crate) fn read(&self) -> Result<Option<Vec<u8>>, CliError> {
            self.0.read_bytes()
        }

        /// Read one published snapshot, skipping an inode detached after opening.
        pub(crate) fn read_for_poll(&self) -> Result<Option<Vec<u8>>, CliError> {
            self.0.read_snapshot(SnapshotRead::Polling)
        }

        /// Reopen a snapshot detached after opening while preserving real absence.
        pub(crate) fn read_current(&self) -> Result<Option<Vec<u8>>, CliError> {
            self.0.read_snapshot(SnapshotRead::Current)
        }

        pub(crate) fn is_owned(&self) -> Result<bool, CliError> {
            Ok(self.held_lock()?.is_some())
        }

        pub(crate) fn held_lock(&self) -> Result<Option<Metadata>, CliError> {
            let Some(file) = self.0.open_file(LOCK)? else {
                return Ok(None);
            };
            let owned = match rustix::io::retry_on_intr(|| {
                fs::flock(&file, FlockOperation::NonBlockingLockShared)
            }) {
                Ok(()) => false,
                Err(Errno::WOULDBLOCK) => true,
                Err(error) => return Err(failure("lock observation failed", error)),
            };
            let metadata = self.0.check_lock(&file)?;
            Ok(owned.then_some(metadata))
        }
    }

    impl MailboxRecord {
        pub(crate) fn scope(&self) -> MailboxRecordScope<'_> {
            MailboxRecordScope {
                directory: &self.0.directory,
                lock: Some(&self.0.lock.file),
            }
        }

        pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, CliError> {
            Self::reader(path)?.map_or(Ok(None), |record| record.read())
        }

        pub(crate) fn read_current(path: &Path) -> Result<Option<Vec<u8>>, CliError> {
            Self::reader(path)?.map_or(Ok(None), |record| record.read_current())
        }

        pub(crate) fn open(path: &Path) -> Result<Self, CliError> {
            Publication::open(path, Workspace::MailboxCaller).map(Self)
        }

        /// Give frequent lock probes a brief chance to release their shared lock.
        pub(crate) fn open_with_observers(path: &Path) -> Result<Self, CliError> {
            let directory = Directory::open(path, true, Workspace::MailboxCaller)?
                .ok_or_else(|| invalid("local state directory is missing"))?;
            let lock = directory.lock_with_retries(32)?;
            Ok(Self(Publication { directory, lock }))
        }

        pub(crate) fn reader(path: &Path) -> Result<Option<MailboxRecordReader>, CliError> {
            Ok(Directory::open(path, false, Workspace::MailboxCaller)?.map(MailboxRecordReader))
        }

        pub(crate) fn is_owned(path: &Path) -> Result<bool, CliError> {
            Self::reader(path)?.map_or(Ok(false), |record| record.is_owned())
        }

        pub(crate) fn held_lock(path: &Path) -> Result<Option<Metadata>, CliError> {
            Self::reader(path)?.map_or(Ok(None), |record| record.held_lock())
        }

        pub(crate) fn load(&self) -> Result<Option<Vec<u8>>, CliError> {
            self.0.directory.check_lock(&self.0.lock.file)?;
            self.0.directory.read_bytes()
        }

        /// Release the writer lock and keep the verified directory for subsequent reads.
        pub(crate) fn into_reader(self) -> MailboxRecordReader {
            let Publication { directory, lock } = self.0;
            drop(lock);
            MailboxRecordReader(directory)
        }

        pub(crate) fn publish(&self, bytes: &[u8]) -> Result<(), CliError> {
            if bytes.len() > MAX_STATE_BYTES {
                return Err(invalid("local mailbox record exceeds the 8 MiB limit"));
            }
            self.0.directory.check_lock(&self.0.lock.file)?;
            self.0.directory.replace(&self.0.lock.file, bytes)
        }
    }

    pub(crate) fn save(path: &Path, state: &StateFile) -> Result<(), CliError> {
        // Preserve the convenience API's validation-before-filesystem-effects
        // boundary, even though complete CLI updates open their guard earlier.
        let bytes = encode(state)?;
        Publication::open(path, Workspace::ReasonBraid)?.publish(&bytes)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::state_store::Writer;
        use crate::StoredPrincipal;
        use crate::{BootstrapOutcome, BootstrapRecovery, BootstrapRequest, CompletedBootstrap};
        use std::os::unix::fs::{symlink, PermissionsExt};
        use std::path::PathBuf;

        struct Fixture(PathBuf);
        impl Fixture {
            fn new() -> Self {
                let cwd = std::env::current_dir().unwrap();
                let root = repository(&cwd).unwrap();
                let base = root.join("target/cli-state-controls");
                std::fs::create_dir_all(&base).unwrap();
                let path = base.join(format!("unit-{}", uuid::Uuid::now_v7()));
                std::fs::create_dir(&path).unwrap();
                assert_eq!(
                    std::fs::metadata(&path).unwrap().dev(),
                    std::fs::metadata(root).unwrap().dev()
                );
                Self(path)
            }
            fn dir(&self) -> PathBuf {
                self.0.join("store")
            }
        }
        impl Drop for Fixture {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).unwrap();
            }
        }
        fn state(name: &str) -> StateFile {
            let mut state = StateFile {
                version: 1,
                ..StateFile::default()
            };
            state.principals.insert(
                name.into(),
                StoredPrincipal {
                    kind: "human".into(),
                    id: "hpr_00000000-0000-7000-8000-000000000001".into(),
                    tenant: "ten_00000000-0000-7000-8000-000000000001".into(),
                    server: None,
                },
            );
            state
        }

        fn pending_state() -> StateFile {
            StateFile {
                version: 2,
                bootstrap: Some(BootstrapRecovery {
                    pending: Some(BootstrapRequest {
                        request_id: "req_00000000-0000-7000-8000-000000000001".into(),
                        server: "http://127.0.0.1:4310".into(),
                        name: "alice".into(),
                        actions: None,
                    }),
                    completed: None,
                }),
                ..StateFile::default()
            }
        }

        fn add_completed_outcome(value: &mut StateFile) {
            let request = value.bootstrap.as_ref().unwrap().pending.clone().unwrap();
            let principal = state("alice").principals.remove("alice").unwrap();
            let outcome = BootstrapOutcome {
                bootstrap_request_id: request.request_id.clone(),
                kind: "human".into(),
                name: request.name.clone(),
                principal_id: principal.id.clone(),
                tenant_id: principal.tenant.clone(),
                boundary_id: format!("bnd_{}", principal.tenant),
                grant_id: format!("grt_{}", principal.id),
                replayed: false,
            };
            value.principals.insert(request.name.clone(), principal);
            value.bootstrap.as_mut().unwrap().completed =
                Some(CompletedBootstrap { request, outcome });
        }

        fn assert_exclusion(path: &Path) {
            let probe = File::open(path.join(LOCK)).unwrap();
            assert_eq!(
                fs::flock(&probe, FlockOperation::NonBlockingLockExclusive),
                Err(Errno::WOULDBLOCK)
            );
        }

        /// Retain the real lock's open-file description in an independent
        /// process, with explicit inheritance rather than a scheduling race.
        struct InheritedLock {
            child: std::process::Child,
            reader: Option<std::thread::JoinHandle<()>>,
        }

        impl InheritedLock {
            fn start(file: &File) -> Self {
                use std::io::{BufRead, BufReader};
                use std::process::{Command, Stdio};

                let metadata = file.metadata().unwrap();
                let child = Command::new("python3")
                    .args([
                        "-B",
                        "-c",
                        "import os,sys\nm=os.fstat(2)\nprint(f'{m.st_dev}:{m.st_ino}',flush=True)\nassert sys.stdin.buffer.read(1)==b'x'",
                    ])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::from(file.try_clone().unwrap()))
                    .spawn()
                    .unwrap();
                let mut holder = Self {
                    child,
                    reader: None,
                };
                let stdout = holder.child.stdout.take().unwrap();
                let (send, received) = std::sync::mpsc::sync_channel(1);
                holder.reader = Some(std::thread::spawn(move || {
                    let mut line = String::new();
                    let result = BufReader::new(stdout).read_line(&mut line).map(|_| line);
                    let _ = send.send(result);
                }));
                let witness = received
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("inherited lock witness deadline")
                    .unwrap();
                holder.reader.take().unwrap().join().unwrap();
                assert_eq!(
                    witness.trim(),
                    format!("{}:{}", metadata.dev(), metadata.ino())
                );
                holder
            }

            fn finish(mut self) {
                use std::time::{Duration, Instant};

                self.child.stdin.take().unwrap().write_all(b"x").unwrap();
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    if let Some(status) = self.child.try_wait().unwrap() {
                        assert!(status.success(), "inherited lock holder: {status}");
                        return;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "inherited lock shutdown deadline"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }

        impl Drop for InheritedLock {
            fn drop(&mut self) {
                // Also consume the holder/reader when a witness assertion fails.
                let _ = self.child.kill();
                let _ = self.child.wait();
                if let Some(reader) = self.reader.take() {
                    let _ = reader.join();
                }
            }
        }

        #[test]
        fn writer_release_does_not_wait_for_an_inherited_descriptor() {
            let mut retained = Vec::new();
            for outcome in [
                "success",
                "encoding-error",
                "publication-error",
                "discard",
                "unwind",
            ] {
                let fixture = Fixture::new();
                let path = fixture.dir();
                state("original").save(&path).unwrap();
                let before = std::fs::read(path.join(STATE)).unwrap();
                let mut writer = Writer::open(&path).unwrap();
                let child = InheritedLock::start(&writer.publication.lock.file);
                assert_exclusion(&path);
                assert!(Writer::open(&path).is_err());
                assert_exclusion(&path);
                *writer.state_mut() = state("replacement");
                match outcome {
                    "success" => writer.publish().unwrap(),
                    "encoding-error" => {
                        writer.state_mut().version = 4;
                        assert!(writer.publish().is_err());
                    }
                    "publication-error" => {
                        writer.publication.directory.fault = Some(Checkpoint::Written);
                        assert!(writer.publish().is_err());
                    }
                    "discard" => drop(writer),
                    "unwind" => {
                        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let _writer = writer;
                            panic!("owned state writer unwind");
                        }))
                        .is_err());
                    }
                    _ => unreachable!(),
                }
                // Observe before releasing the child, but consume it before
                // asserting the desired result so the red baseline is clean.
                let successor = Writer::open(&path);
                child.finish();
                if successor.is_ok() {
                    // Closing the old description must not unlock a new owner.
                    assert_exclusion(&path);
                } else {
                    retained.push(outcome);
                }
                drop(successor);
                assert_eq!(
                    std::fs::read(path.join(STATE)).unwrap() == before,
                    outcome != "success"
                );
                let current = Writer::open(&path).unwrap();
                assert_eq!(
                    current.state().principals.contains_key("replacement"),
                    outcome == "success"
                );
            }
            assert!(
                retained.is_empty(),
                "completed writers retained exclusion: {retained:?}"
            );
        }

        /// `SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.2`: the embedded writer the next control
        /// kills. It does nothing unless that control starts it. It opens the store,
        /// hands its lock description to a descendant that waits for a release
        /// file (not for this process), reports the lock's identity, and waits to
        /// be killed.
        #[test]
        #[ignore = "started by a_killed_writer_whose_descendant_holds_the_lock_refuses_successors_until_it_exits"]
        fn embedded_writer_holding_an_inherited_lock() {
            use std::io::{BufRead, BufReader};
            use std::process::{Command, Stdio};

            let Some(path) = std::env::var_os("REASONBRAID_TEST_EMBEDDED_WRITER") else {
                return;
            };
            let release = std::env::var_os("REASONBRAID_TEST_EMBEDDED_RELEASE").unwrap();
            let writer = Writer::open_recovery(Path::new(&path)).unwrap();
            let file = &writer.publication.lock.file;
            let metadata = file.metadata().unwrap();
            // Bounded: the descendant exits on its own after 120 s, so a failed
            // control cannot leave it behind.
            let mut descendant = Command::new("python3")
                .args([
                    "-B",
                    "-c",
                    "import os,sys,time\nm=os.fstat(2)\nprint(f'{m.st_dev}:{m.st_ino}',flush=True)\nend=time.time()+120\nwhile not os.path.exists(sys.argv[1]) and time.time()<end: time.sleep(0.02)\ntry: os.remove(sys.argv[1])\nexcept FileNotFoundError: pass",
                ])
                .arg(&release)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::from(file.try_clone().unwrap()))
                .spawn()
                .unwrap();
            let mut witness = String::new();
            BufReader::new(descendant.stdout.take().unwrap())
                .read_line(&mut witness)
                .unwrap();
            assert_eq!(
                witness.trim(),
                format!("{}:{}", metadata.dev(), metadata.ino())
            );
            // libtest has already printed "test <name> ... " without a newline.
            println!("\nready {}", witness.trim());
            // Killed here by the control; otherwise ends with its descendant.
            let _ = descendant.wait();
        }

        /// `SIGNOFF-REPAIR.3.3.4.3.3.3.3.3.2`: abrupt death runs no release code,
        /// so a descendant sharing a killed writer's lock description keeps the
        /// store locked for exactly its own lifetime. Successors must refuse
        /// promptly, with the store unchanged and a message that does not promise
        /// a writer will finish, and must proceed once the descendant exits, with
        /// a pending bootstrap still recoverable by its key.
        #[test]
        fn a_killed_writer_whose_descendant_holds_the_lock_refuses_successors_until_it_exits() {
            use std::io::{BufRead, BufReader};
            use std::process::{Command, Stdio};
            use std::time::{Duration, Instant};

            struct Release(PathBuf);
            impl Drop for Release {
                // Ends exactly the descendant this control started, on every
                // path: never a process chosen by name or owner. The descendant
                // removes the file as it exits, so the release is complete
                // only when it is gone: the fixture directory holding it is
                // removed next, and a file deleted with it would never be seen.
                fn drop(&mut self) {
                    let _ = std::fs::write(&self.0, b"release");
                    let deadline = Instant::now() + Duration::from_secs(10);
                    while self.0.exists() && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let _ = std::fs::remove_file(&self.0);
                }
            }

            let fixture = Fixture::new();
            let path = fixture.dir();
            pending_state().save(&path).unwrap();
            let before = std::fs::read(path.join(STATE)).unwrap();
            let release = Release(fixture.0.join("release"));
            let mut writer = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "state_store::unix::tests::embedded_writer_holding_an_inherited_lock",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("REASONBRAID_TEST_EMBEDDED_WRITER", &path)
                .env("REASONBRAID_TEST_EMBEDDED_RELEASE", &release.0)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let stdout = writer.stdout.take().unwrap();
            let (send, received) = std::sync::mpsc::sync_channel(1);
            let reader = std::thread::spawn(move || {
                let ready = BufReader::new(stdout)
                    .lines()
                    .map_while(Result::ok)
                    .find(|line| line.starts_with("ready "));
                let _ = send.send(ready);
            });
            let ready = received.recv_timeout(Duration::from_secs(30));
            let lock = std::fs::metadata(path.join(LOCK)).unwrap();
            let expected = format!("ready {}:{}", lock.dev(), lock.ino());
            if ready.as_ref().ok().and_then(|line| line.as_deref()) != Some(expected.as_str()) {
                let _ = writer.kill();
                let _ = writer.wait();
                panic!("embedded writer never reported its descendant: {ready:?}");
            }
            assert_exclusion(&path);

            writer.kill().unwrap();
            assert!(!writer.wait().unwrap().success());
            reader.join().unwrap();
            // The writer is dead; its descendant still holds the description.
            assert_exclusion(&path);
            type Open = fn(&Path) -> Result<Writer, CliError>;
            let opens: [(&str, Open); 2] = [
                ("ordinary", Writer::open),
                ("recovery", Writer::open_recovery),
            ];
            for (kind, open) in opens {
                let started = Instant::now();
                let error = match open(&path) {
                    Ok(_) => panic!("{kind}: a successor took a lock a live descendant holds"),
                    Err(error) => error.to_string(),
                };
                assert!(
                    started.elapsed() < Duration::from_secs(1),
                    "{kind}: not prompt"
                );
                assert!(
                    error.contains("or a process a writer started"),
                    "{kind}: {error}"
                );
            }
            assert_eq!(std::fs::read(path.join(STATE)).unwrap(), before);

            drop(release);
            let deadline = Instant::now() + Duration::from_secs(10);
            let probe = File::open(path.join(LOCK)).unwrap();
            while fs::flock(&probe, FlockOperation::NonBlockingLockExclusive).is_err() {
                assert!(
                    Instant::now() < deadline,
                    "the descendant never released the lock"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
            fs::flock(&probe, FlockOperation::Unlock).unwrap();
            drop(probe);
            let recovered = Writer::open_recovery(&path).unwrap();
            assert_eq!(
                recovered.state().bootstrap,
                pending_state().bootstrap,
                "the pending key survives the killed writer"
            );
            assert_eq!(std::fs::read(path.join(STATE)).unwrap(), before);
        }

        #[test]
        fn borrowed_publications_retain_one_guard_through_pending_completion_and_cleanup() {
            let fixture = Fixture::new();
            let path = fixture.dir();
            let mut writer = Writer::open(&path).unwrap();
            *writer.state_mut() = pending_state();
            writer.persist().unwrap();
            assert_exclusion(&path);
            let before = std::fs::read(path.join(STATE)).unwrap();
            writer
                .state_mut()
                .bootstrap
                .as_mut()
                .unwrap()
                .pending
                .as_mut()
                .unwrap()
                .name = "different".into();
            assert!(writer.persist().is_err());
            assert_eq!(std::fs::read(path.join(STATE)).unwrap(), before);
            assert_exclusion(&path);
            *writer.state_mut() = pending_state();
            add_completed_outcome(writer.state_mut());
            writer.persist().unwrap();
            assert_exclusion(&path);
            let published = StateFile::load(&path).unwrap();
            assert_eq!(published.principals["alice"].kind, "human");
            assert!(published.bootstrap.unwrap().pending.is_some());
            writer.state_mut().bootstrap.as_mut().unwrap().pending = None;
            writer.persist().unwrap();
            assert_exclusion(&path);
            drop(writer);
            let reopened = Writer::open(&path).unwrap();
            assert!(reopened
                .state()
                .bootstrap
                .as_ref()
                .unwrap()
                .pending
                .is_none());
            assert!(reopened
                .state()
                .bootstrap
                .as_ref()
                .unwrap()
                .completed
                .is_some());
        }

        #[test]
        fn intermediate_failure_preserves_the_recoverable_key_and_does_not_release_the_guard() {
            for point in [
                Checkpoint::Created,
                Checkpoint::Written,
                Checkpoint::FileSynced,
                Checkpoint::Renamed,
                Checkpoint::DirectorySynced,
            ] {
                let fixture = Fixture::new();
                let path = fixture.dir();
                state("original").save(&path).unwrap();
                let mut writer = Writer::open(&path).unwrap();
                let original_principals = writer.state().principals.clone();
                *writer.state_mut() = pending_state();
                writer.state_mut().principals = original_principals;
                writer.publication.directory.fault = Some(point);
                let error = writer.persist().unwrap_err();
                assert_exclusion(&path);
                let replacement =
                    matches!(point, Checkpoint::Renamed | Checkpoint::DirectorySynced);
                let observed = StateFile::load(&path).unwrap();
                assert!(observed.principals.contains_key("original"));
                assert_eq!(observed.bootstrap.is_some(), replacement);
                assert_eq!(error.to_string().contains("unconfirmed"), replacement);
                drop(writer);
                if replacement {
                    assert_eq!(
                        observed.bootstrap.unwrap().pending.unwrap().request_id,
                        "req_00000000-0000-7000-8000-000000000001"
                    );
                    let error = match Writer::open(&path) {
                        Ok(_) => panic!("ordinary writer must refuse unresolved recovery"),
                        Err(error) => error,
                    };
                    assert!(error.to_string().contains("pending"));
                } else {
                    assert!(Writer::open(&path).is_ok());
                }
            }
        }

        #[test]
        fn unlocked_state_load_reopens_a_replaced_snapshot() {
            let fixture = Fixture::new();
            let path = fixture.dir();
            state("original").save(&path).unwrap();
            let writer_path = path.clone();
            after_next_snapshot_open(move |original| {
                assert_eq!(original.metadata().unwrap().nlink(), 1);
                state("replacement").save(&writer_path).unwrap();
                assert_eq!(original.metadata().unwrap().nlink(), 0);
            });

            let observed = StateFile::load(&path).unwrap();
            assert_eq!(observed.principals.len(), 1);
            assert!(observed.principals.contains_key("replacement"));
        }

        #[test]
        fn unlocked_state_load_refuses_a_snapshot_removed_during_read() {
            let fixture = Fixture::new();
            let path = fixture.dir();
            state("original").save(&path).unwrap();
            let snapshot_path = path.join(STATE);
            after_next_snapshot_open(move |original| {
                std::fs::remove_file(snapshot_path).unwrap();
                assert_eq!(original.metadata().unwrap().nlink(), 0);
            });

            let error = StateFile::load(&path).unwrap_err();
            assert!(error.to_string().contains("disappeared while being read"));
        }

        #[test]
        fn publication_failures_keep_complete_snapshots_and_recover_reserved_work() {
            for point in [
                Checkpoint::Created,
                Checkpoint::Written,
                Checkpoint::FileSynced,
                Checkpoint::Renamed,
                Checkpoint::DirectorySynced,
            ] {
                let f = Fixture::new();
                let path = f.dir();
                state("original").save(&path).unwrap();
                let mut directory = Directory::open(&path, true, Workspace::ReasonBraid)
                    .unwrap()
                    .unwrap();
                directory.fault = Some(point);
                let held = directory.lock().unwrap();
                let error = directory
                    .publish(&held.file, &encode(&state("replacement")).unwrap())
                    .unwrap_err();
                let published = matches!(point, Checkpoint::Renamed | Checkpoint::DirectorySynced);
                let observed = StateFile::load(&path).unwrap();
                assert!(observed.principals.contains_key(if published {
                    "replacement"
                } else {
                    "original"
                }));
                assert_eq!(
                    error.to_string().contains("unconfirmed"),
                    published,
                    "{point:?}: {error}"
                );
                assert_eq!(path.join(NEXT).exists(), !published);
                drop(held);
                drop(directory);
                state("recovered").save(&path).unwrap();
                let loaded = StateFile::load(&path).unwrap();
                assert_eq!(loaded.principals.len(), 1);
                assert!(loaded.principals.contains_key("recovered"));
                assert!(!path.join(NEXT).exists());
                assert_eq!(
                    std::fs::metadata(path.join(STATE)).unwrap().mode() & 0o777,
                    0o600
                );
            }
        }

        #[test]
        fn invalid_state_is_refused_and_preserved_instead_of_overwritten() {
            let principal = r#"{"kind":"human","id":"hpr_00000000-0000-7000-8000-000000000001","tenant":"ten_00000000-0000-7000-8000-000000000001"}"#;
            let cases = [
                "not-json".into(),
                r#"[1,{},{}]"#.into(),
                r#"{"version":2,"principals":{},"threads":{}}"#.into(),
                r#"{"version":1,"principals":{},"threads":{},"extra":true}"#.into(),
                r#"{"version":1,"version":1,"principals":{},"threads":{}}"#.into(),
                format!(r#"{{"version":0,"principals":{{"a":{principal}}},"threads":{{}}}}"#),
                format!(r#"{{"version":1,"principals":{{"a":{principal},"a":{principal}}},"threads":{{}}}}"#),
                r#"{"version":1,"principals":{"a":["human","hpr_00000000-0000-7000-8000-000000000001","ten_00000000-0000-7000-8000-000000000001"]},"threads":{}}"#.into(),
                format!(r#"{{"version":1,"principals":{{"a":{}}},"threads":{{}}}}"#, principal.replace("human", "unknown")),
                format!(r#"{{"version":1,"principals":{{"a":{}}},"threads":{{}}}}"#, principal.replace("hpr_", "rol_")),
                format!(r#"{{"version":1,"principals":{{"a":{}}},"threads":{{}}}}"#, principal.replace("ten_", "bad_")),
                r#"{"version":1,"principals":{},"threads":{"bad":{"tenant_id":"ten_00000000-0000-7000-8000-000000000001","subject":"test"}}}"#.into(),
            ];
            for (index, raw) in cases.into_iter().enumerate() {
                let f = Fixture::new();
                let path = f.dir();
                std::fs::create_dir(&path).unwrap();
                std::fs::write(path.join(STATE), &raw).unwrap();
                assert!(StateFile::load(&path).is_err(), "case {index}");
                assert!(state("replacement").save(&path).is_err(), "case {index}");
                assert_eq!(std::fs::read_to_string(path.join(STATE)).unwrap(), raw);
            }
            // Empty legacy version zero remains valid. Canonical older UUID
            // versions remain valid identities; UUIDv7 is specific to new keys.
            let f = Fixture::new();
            StateFile::default().save(&f.dir()).unwrap();
            assert_eq!(StateFile::load(&f.dir()).unwrap().version, 0);
            let mut legacy = state("legacy");
            legacy.principals.get_mut("legacy").unwrap().tenant =
                "ten_00000000-0000-4000-8000-000000000001".into();
            legacy.save(&f.dir()).unwrap();
            assert_eq!(
                StateFile::load(&f.dir()).unwrap().principals["legacy"].tenant,
                "ten_00000000-0000-4000-8000-000000000001"
            );
        }

        #[test]
        fn oversized_reads_and_writes_are_bounded_without_erasing_state() {
            let f = Fixture::new();
            let path = f.dir();
            std::fs::create_dir(&path).unwrap();
            let file = File::create(path.join(STATE)).unwrap();
            file.set_len(MAX_STATE_BYTES as u64 + 1).unwrap();
            let error = StateFile::load(&path).unwrap_err();
            assert!(error.to_string().contains("8 MiB"));
            assert!(state("replacement").save(&path).is_err());
            assert_eq!(file.metadata().unwrap().len(), MAX_STATE_BYTES as u64 + 1);
            let absent = f.0.join("oversized-output");
            let too_large = state(&"x".repeat(MAX_STATE_BYTES + 1));
            assert!(too_large
                .save(&absent)
                .unwrap_err()
                .to_string()
                .contains("8 MiB"));
            assert!(!absent.exists());
        }

        #[test]
        fn unsafe_working_files_and_lock_replacement_are_preserved_and_refused() {
            for kind in ["symlink", "hardlink", "unreserved-mode", "directory"] {
                let f = Fixture::new();
                let path = f.dir();
                state("original").save(&path).unwrap();
                let original = std::fs::read(path.join(STATE)).unwrap();
                let target = f.0.join("owned-target");
                std::fs::write(&target, b"preserve owned target").unwrap();
                match kind {
                    "symlink" => symlink(&target, path.join(NEXT)).unwrap(),
                    "hardlink" => std::fs::hard_link(&target, path.join(NEXT)).unwrap(),
                    "unreserved-mode" => {
                        std::fs::write(path.join(NEXT), b"ambiguous").unwrap();
                        std::fs::set_permissions(
                            path.join(NEXT),
                            std::fs::Permissions::from_mode(0o644),
                        )
                        .unwrap();
                    }
                    "directory" => std::fs::create_dir(path.join(NEXT)).unwrap(),
                    _ => unreachable!(),
                }
                assert!(state("replacement").save(&path).is_err(), "{kind}");
                assert_eq!(std::fs::read(path.join(STATE)).unwrap(), original);
                assert_eq!(std::fs::read(target).unwrap(), b"preserve owned target");
                assert!(std::fs::symlink_metadata(path.join(NEXT)).is_ok());
            }
            let f = Fixture::new();
            let path = f.dir();
            state("original").save(&path).unwrap();
            let directory = Directory::open(&path, true, Workspace::ReasonBraid)
                .unwrap()
                .unwrap();
            let held = directory.lock().unwrap();
            std::fs::remove_file(path.join(LOCK)).unwrap();
            let replacement = File::create(path.join(LOCK)).unwrap();
            let error = directory
                .publish(&held.file, &encode(&state("replacement")).unwrap())
                .unwrap_err();
            assert!(error.to_string().contains("lock identity changed"));
            assert!(StateFile::load(&path)
                .unwrap()
                .principals
                .contains_key("original"));
            drop(replacement);
        }

        #[test]
        fn root_relative_paths_refuse_traversal_links_and_ambiguous_legacy_locations() {
            let f = Fixture::new();
            let root = repository(&f.0).unwrap();
            let path = f.dir();
            state("original").save(&path).unwrap();
            let relative = path.strip_prefix(root).unwrap();
            let cwd = f.0.join("cwd");
            std::fs::create_dir(&cwd).unwrap();
            let selected = Directory::from_cwd(relative, false, &cwd, Workspace::ReasonBraid)
                .unwrap()
                .unwrap();
            assert!(selected
                .load(SnapshotRead::Strict)
                .unwrap()
                .principals
                .contains_key("original"));
            std::fs::create_dir_all(cwd.join(relative)).unwrap();
            let Err(error) = Directory::from_cwd(relative, false, &cwd, Workspace::ReasonBraid)
            else {
                panic!("the ambiguous legacy state directory must be refused");
            };
            assert!(error.to_string().contains("run from the repository root"));
            let alias = f.0.join("alias");
            symlink(&path, &alias).unwrap();
            assert!(StateFile::load(&alias).is_err());
            assert!(state("replacement").save(&alias).is_err());
            assert!(StateFile::load(&path.join("..").join("store")).is_err());
            assert!(StateFile::load(Path::new("/outside-reasonbraid-owned-state")).is_err());
            let excessive: PathBuf = f.0.join((0..65).map(|_| "component").collect::<PathBuf>());
            assert!(Directory::from_cwd(&excessive, true, &cwd, Workspace::ReasonBraid).is_err());
            assert!(!f.0.join("component").exists());
        }
    }
}

/// `SIGNOFF-REPAIR.3.3.4.3.3.3.3.2.4.2`: every JSON example in the bootstrap
/// chapter is decoded by the code that reads the real thing, so an example
/// cannot drift from the format unnoticed. A block of no known shape fails:
/// a new example gets a decoder here rather than being skipped.
#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod book_examples {
    const CHAPTER: &str = include_str!("../../../docs/book/src/cli-bootstrap-state.md");

    fn json_blocks(text: &str) -> Vec<&str> {
        text.split("```json\n")
            .skip(1)
            .map(|rest| rest.split("\n```").next().unwrap())
            .collect()
    }

    #[test]
    fn every_json_example_decodes_through_the_real_decoders() {
        let mut request = None;
        let (mut snapshots, mut outputs) = (0, 0);
        for block in json_blocks(CHAPTER) {
            let value: serde_json::Value = serde_json::from_str(block).unwrap();
            if value.get("version").is_some() {
                // The store's own decoder: shape, canonical identities and the
                // recovery record's bindings, exactly as a state file is read.
                let state = super::codec::decode(block.as_bytes())
                    .unwrap_or_else(|error| panic!("{error}: {block}"));
                if let Some(pending) = state.bootstrap.and_then(|recovery| recovery.pending) {
                    request = Some(pending);
                }
                snapshots += 1;
            } else if let Some(source) = value.get("recovery_source") {
                assert!(source == "server" || source == "local_receipt", "{block}");
                let mut outcome = value.clone();
                outcome.as_object_mut().unwrap().remove("recovery_source");
                // The CLI's strict reply decoder, bound to the request the
                // chapter's pending example saved.
                let request = request
                    .as_ref()
                    .expect("an output example follows the pending request it answers");
                crate::bootstrap_flow::decode_outcome(outcome.to_string().as_bytes(), request)
                    .unwrap_or_else(|error| panic!("{error}: {block}"));
                outputs += 1;
            } else {
                panic!("a JSON example of no known shape: {block}");
            }
        }
        eprintln!("bootstrap chapter: {snapshots} state snapshots and {outputs} outputs decoded");
        assert!(
            snapshots >= 2 && outputs >= 1,
            "{snapshots} snapshots, {outputs} outputs"
        );
    }
}
