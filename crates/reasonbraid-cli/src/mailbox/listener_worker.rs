//! Report the image of the worker that holds this managed registration.

use crate::{state_store::MailboxRecord, CliError};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
use std::path::Path;
use uuid::Uuid;

const WORKER: &str = "worker";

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

/// Publish before taking the managed lock and keep this lock for the run.
pub(super) fn publish(managed: &Path) -> Result<Option<MailboxRecord>, CliError> {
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
    Ok(Some(record))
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
