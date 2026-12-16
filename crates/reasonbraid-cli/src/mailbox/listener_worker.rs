//! Report the image of the worker that holds this managed registration.

use super::{instance_lifetime::InstanceAttachment, terminal_process::ChildIdentity};
use crate::{state_store::MailboxRecord, CliError};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
use std::path::Path;
use uuid::Uuid;

const WORKER: &str = "worker";
const WORKER_SUPERVISION: &str = "supervision";
const WORKER_ATTACHMENT: &str = "instance-attachment";
const SUPERVISOR_IDENTITY: &str = "identity";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorkerRegistration {
    pid: NonZeroU32,
    registration: String,
    image: LoadedImage,
}

impl WorkerRegistration {
    pub(super) fn registration_id(&self) -> &str {
        &self.registration
    }

    fn read(bytes: &[u8]) -> Result<Self, CliError> {
        serde_json::from_slice(bytes)
            .map_err(|error| CliError::state(format!("Invalid managed mailbox worker: {error}")))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LoadedImage {
    MachOUuid { uuid: String },
    ExecutableFile { device: String, inode: String },
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct SupervisorIdentity {
    generation: String,
    process: ChildIdentity,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WorkerSupervision {
    registration: String,
    supervisor: Option<SupervisorIdentity>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WorkerAttachment {
    registration: String,
    state: InstanceAttachment,
}

pub(super) struct WorkerLease {
    _worker: MailboxRecord,
    _supervision: Option<MailboxRecord>,
    registration: String,
    attachment: Option<MailboxRecord>,
}

impl WorkerLease {
    pub(super) fn record_attachment(&self, state: InstanceAttachment) {
        if let Some(record) = &self.attachment {
            let snapshot = WorkerAttachment {
                registration: self.registration.clone(),
                state,
            };
            if let Ok(bytes) = serde_json::to_vec(&snapshot) {
                // Missing diagnostics must leave the mailbox worker usable.
                let _ = record.publish(&bytes);
            }
        }
    }
}

#[derive(Eq, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum SupervisionStatus {
    Absent,
    Unverified,
    Standalone {
        worker_registration: String,
    },
    SupervisorUnavailable {
        worker_registration: String,
    },
    Supervised {
        worker_registration: String,
        supervisor_generation: String,
    },
}

fn publish_evidence(path: &Path, snapshot: &impl Serialize) -> Result<MailboxRecord, CliError> {
    let bytes = serde_json::to_vec(snapshot).map_err(|error| {
        CliError::state(format!("Could not encode mailbox supervision: {error}"))
    })?;
    let record = MailboxRecord::open_with_observers(path)?;
    record.publish(&bytes)?;
    Ok(record)
}

pub(super) fn publish_supervisor(
    path: &Path,
    generation: &str,
) -> Result<Option<MailboxRecord>, CliError> {
    let Some(process) = ChildIdentity::capture(std::process::id()) else {
        return Ok(None);
    };
    let snapshot = SupervisorIdentity {
        generation: generation.into(),
        process,
    };
    publish_evidence(
        &path.join("supervisor").join(SUPERVISOR_IDENTITY),
        &snapshot,
    )
    .map(Some)
}

fn publish_supervision(
    managed: &Path,
    registration: &str,
    supervised_by: Option<&str>,
) -> Result<Option<MailboxRecord>, CliError> {
    let supervisor = if let Some(generation) = supervised_by {
        let Some(process) = ChildIdentity::capture_current_parent() else {
            return Ok(None);
        };
        Some(SupervisorIdentity {
            generation: generation.into(),
            process,
        })
    } else {
        None
    };
    let snapshot = WorkerSupervision {
        registration: registration.into(),
        supervisor,
    };
    publish_evidence(&managed.join(WORKER_SUPERVISION), &snapshot).map(Some)
}

/// Publish before taking the managed lock and keep this lock for the run.
pub(super) fn publish(
    managed: &Path,
    supervised_by: Option<&str>,
) -> Result<Option<WorkerLease>, CliError> {
    let Some(image) = loaded_image() else {
        return Ok(None);
    };
    let registration = WorkerRegistration {
        pid: NonZeroU32::new(std::process::id()).expect("the running process has a PID"),
        registration: Uuid::now_v7().to_string(),
        image,
    };
    let bytes = serde_json::to_vec(&registration)
        .map_err(|error| CliError::state(format!("Could not encode mailbox worker: {error}")))?;
    let record = MailboxRecord::open_with_observers(&managed.join(WORKER))?;
    record.publish(&bytes)?;
    // Missing ownership evidence must not interrupt mailbox delivery.
    let supervision = publish_supervision(managed, &registration.registration, supervised_by)
        .ok()
        .flatten();
    let attachment = publish_evidence(
        &managed.join(WORKER_ATTACHMENT),
        &WorkerAttachment {
            registration: registration.registration.clone(),
            state: InstanceAttachment::Unconfirmed,
        },
    )
    .ok();
    Ok(Some(WorkerLease {
        _worker: record,
        _supervision: supervision,
        registration: registration.registration,
        attachment,
    }))
}

pub(super) fn observe(managed: &Path) -> Result<Option<WorkerRegistration>, CliError> {
    let Some(registration) = MailboxRecord::reader(managed)? else {
        return Ok(None);
    };
    if !registration.is_owned()? {
        return Ok(None);
    }
    let Some(worker) = MailboxRecord::reader(&managed.join(WORKER))? else {
        return Ok(None);
    };
    if !worker.is_owned()? {
        return Ok(None);
    }
    let Some(bytes) = worker.read_for_poll()? else {
        return Ok(None);
    };
    // A replacement publishes its identity before taking the managed lock.
    // Compare again after checking both locks so a retained record cannot be
    // paired with the next worker's ownership.
    if !worker.is_owned()?
        || !registration.is_owned()?
        || worker.read_for_poll()?.as_deref() != Some(bytes.as_slice())
    {
        return Ok(None);
    }
    WorkerRegistration::read(&bytes).map(Some)
}

pub(super) fn observe_attachment(
    managed: &Path,
    worker: &WorkerRegistration,
) -> Result<Option<InstanceAttachment>, CliError> {
    let Some(reader) = MailboxRecord::reader(&managed.join(WORKER_ATTACHMENT))? else {
        return Ok(None);
    };
    if !reader.is_owned()? {
        return Ok(None);
    }
    let Some(bytes) = reader.read_for_poll()? else {
        return Ok(None);
    };
    let snapshot: WorkerAttachment = serde_json::from_slice(&bytes)
        .map_err(|error| CliError::state(format!("Invalid worker instance attachment: {error}")))?;
    if snapshot.registration != worker.registration || !reader.is_owned()? {
        return Ok(None);
    }
    Ok(Some(snapshot.state))
}

fn matches_supervisor(path: &Path, expected: &SupervisorIdentity) -> Result<bool, CliError> {
    let supervisor_path = path.join("supervisor");
    let Some(lease) = MailboxRecord::reader(&supervisor_path)? else {
        return Ok(false);
    };
    let Some(identity) = MailboxRecord::reader(&supervisor_path.join(SUPERVISOR_IDENTITY))? else {
        return Ok(false);
    };
    if !lease.is_owned()? || !identity.is_owned()? {
        return Ok(false);
    }
    let Some(snapshot) = identity.read_for_poll()? else {
        return Ok(false);
    };
    let observed: SupervisorIdentity = serde_json::from_slice(&snapshot)
        .map_err(|_| CliError::state("Invalid mailbox supervisor identity.".into()))?;
    // A replacement may acquire the lease before it publishes its generation.
    // Match the worker's native parent as well as the live lease snapshot.
    Ok(&observed == expected
        && observed.process.is_live()
        && lease.read_for_poll()?.as_deref() == Some(expected.generation.as_bytes())
        && identity.is_owned()?
        && identity.read_for_poll()?.as_deref() == Some(snapshot.as_slice())
        && lease.is_owned()?)
}

pub(super) fn observe_supervision(path: &Path) -> Result<SupervisionStatus, CliError> {
    let managed = path.join("managed");
    if !MailboxRecord::is_owned(path)? || !MailboxRecord::is_owned(&managed)? {
        return Ok(SupervisionStatus::Absent);
    }
    let Some(evidence) = MailboxRecord::reader(&managed.join(WORKER_SUPERVISION))? else {
        return Ok(SupervisionStatus::Unverified);
    };
    if !evidence.is_owned()? {
        return Ok(SupervisionStatus::Unverified);
    }
    let Some(snapshot) = evidence.read_for_poll()? else {
        return Ok(SupervisionStatus::Unverified);
    };
    let witness: WorkerSupervision = serde_json::from_slice(&snapshot)
        .map_err(|_| CliError::state("Invalid mailbox worker supervision evidence.".into()))?;
    let worker_registration = witness.registration;
    let supervisor_live = match &witness.supervisor {
        Some(supervisor) => matches_supervisor(path, supervisor)?,
        None => false,
    };
    let current =
        observe(&managed)?.is_some_and(|worker| worker.registration == worker_registration);
    if !current
        || !MailboxRecord::is_owned(path)?
        || !evidence.is_owned()?
        || evidence.read_for_poll()?.as_deref() != Some(snapshot.as_slice())
    {
        return Ok(SupervisionStatus::Unverified);
    }
    Ok(match witness.supervisor {
        Some(supervisor) if supervisor_live => SupervisionStatus::Supervised {
            worker_registration,
            supervisor_generation: supervisor.generation,
        },
        Some(_) => SupervisionStatus::SupervisorUnavailable {
            worker_registration,
        },
        None => SupervisionStatus::Standalone {
            worker_registration,
        },
    })
}

/// Read the last published worker identity, even after it releases its locks.
pub(super) fn last_registered(managed: &Path) -> Result<Option<WorkerRegistration>, CliError> {
    MailboxRecord::read_current(&managed.join(WORKER))?
        .as_deref()
        .map(WorkerRegistration::read)
        .transpose()
}

#[cfg(target_os = "linux")]
fn loaded_image() -> Option<LoadedImage> {
    use std::os::unix::fs::MetadataExt;

    // The procfs link continues to select the mapped file if its name changes.
    let metadata = std::fs::metadata("/proc/self/exe").ok()?;
    Some(LoadedImage::ExecutableFile {
        device: metadata.dev().to_string(),
        inode: metadata.ino().to_string(),
    })
}

#[cfg(target_os = "macos")]
fn loaded_image() -> Option<LoadedImage> {
    use std::mem::size_of;

    // The public Mach-O header definitions use eight native uint32 words for
    // the 64-bit header, followed by its load commands.
    const MH_MAGIC_64: u32 = 0xfeed_facf;
    const MH_EXECUTE: u32 = 0x2;
    const LC_UUID: u32 = 0x1b;
    const HEADER_SIZE: usize = size_of::<[u32; 8]>();
    const MAX_COMMAND_BYTES: usize = 1024 * 1024;
    unsafe extern "C" {
        fn _dyld_get_image_header(index: u32) -> *const u8;
    }

    // SAFETY: dyld returns the mapped image header or null. Image zero is
    // required below to be the native 64-bit main executable, whose mapping
    // including the header and load commands remains valid for the process.
    let pointer = unsafe { _dyld_get_image_header(0) };
    if pointer.is_null() {
        return None;
    }
    let header = unsafe { pointer.cast::<[u32; 8]>().read_unaligned() };
    if header[0] != MH_MAGIC_64 || header[3] != MH_EXECUTE {
        return None;
    }
    let command_bytes = header[5] as usize;
    if command_bytes > MAX_COMMAND_BYTES || header[4] as usize > command_bytes / 8 {
        return None;
    }
    // SAFETY: the live Mach-O header supplies the length of the adjacent load
    // command area in the same permanent executable mapping.
    let mut commands =
        unsafe { std::slice::from_raw_parts(pointer.add(HEADER_SIZE), command_bytes) };
    for _ in 0..header[4] {
        let command = u32::from_ne_bytes(commands.get(..4)?.try_into().ok()?);
        let size = u32::from_ne_bytes(commands.get(4..8)?.try_into().ok()?) as usize;
        if size < 8 {
            return None;
        }
        let (current, rest) = commands.split_at_checked(size)?;
        if command == LC_UUID && size == 24 {
            let uuid = Uuid::from_slice(&current[8..]).ok()?;
            return Some(LoadedImage::MachOUuid {
                uuid: uuid.to_string(),
            });
        }
        commands = rest;
    }
    None
}
