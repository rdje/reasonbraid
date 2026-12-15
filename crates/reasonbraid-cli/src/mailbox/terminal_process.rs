//! Native process identity for host-managed terminal sessions.

use serde::{Deserialize, Serialize};
use std::{io, time::Duration};
use uuid::Uuid;

/// A dedicated native process group remains attached until its departure can be verified.
pub(super) async fn drain_owned_group(
    child: &mut tokio::process::Child,
    group: rustix::process::Pid,
    grace: Duration,
) {
    use rustix::{
        io::Errno,
        process::{kill_process_group, test_kill_process_group, Signal},
    };
    use tokio::time::{sleep, Instant};

    let mut departed = || {
        // Reap the direct child so it does not hold a departing group open.
        let _ = child.try_wait();
        test_kill_process_group(group) == Err(Errno::SRCH)
    };
    // The caller has closed the control input first. Give the group time to
    // leave on its own, then escalate only against the group it created.
    for (signal, duration) in [
        (None, grace),
        (Some(Signal::TERM), Duration::from_secs(2)),
        (Some(Signal::KILL), Duration::from_secs(3)),
    ] {
        if departed() {
            return;
        }
        if let Some(signal) = signal {
            let _ = kill_process_group(group, signal);
        }
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            if departed() {
                return;
            }
            sleep(Duration::from_millis(50)).await;
        }
    }
    // A surviving group must not release its instance attachment. The
    // launcher has its own deadline and reports an unconfirmed shutdown.
    while !departed() {
        sleep(Duration::from_millis(250)).await;
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChildIdentity {
    pid: u32,
    scope: ProcessScope,
    start: ProcessStart,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "platform", rename_all = "snake_case", deny_unknown_fields)]
enum ProcessScope {
    Macos {
        boot: String,
    },
    Linux {
        boot: String,
        namespace_device: u64,
        namespace_inode: u64,
    },
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "platform", rename_all = "snake_case", deny_unknown_fields)]
enum ProcessStart {
    Macos { seconds: u64, microseconds: u64 },
    Linux { ticks: u64 },
}

impl ChildIdentity {
    pub(super) fn capture(pid: u32) -> Option<Self> {
        let scope = process_scope()?;
        let start = process_start(pid).ok().flatten()?;
        (process_scope().as_ref() == Some(&scope)).then_some(Self { pid, scope, start })
    }

    pub(super) fn capture_parent(expected: u32) -> Option<Self> {
        if parent_pid()? != expected {
            return None;
        }
        let identity = Self::capture(expected)?;
        (parent_pid() == Some(expected)).then_some(identity)
    }

    pub(super) fn capture_current_parent() -> Option<Self> {
        Self::capture_parent(parent_pid()?)
    }

    pub(super) fn is_live(&self) -> bool {
        Self::capture(self.pid).as_ref() == Some(self)
    }

    /// The caller holds a lease in a local store confined to this host.
    pub(super) fn relinquished_to(&self, claimant: &Self) -> bool {
        if self == claimant {
            return true;
        }
        let different_boot = match (&self.scope, &claimant.scope) {
            (ProcessScope::Macos { boot: previous }, ProcessScope::Macos { boot: current })
            | (
                ProcessScope::Linux { boot: previous, .. },
                ProcessScope::Linux { boot: current, .. },
            ) => previous != current,
            _ => false,
        };
        different_boot || self.departed()
    }

    pub(super) fn departed(&self) -> bool {
        if self.pid == 0 || process_scope().as_ref() != Some(&self.scope) {
            return false;
        }
        let observed = process_start(self.pid);
        process_scope().as_ref() == Some(&self.scope)
            && observed.is_ok_and(|start| start.as_ref() != Some(&self.start))
    }
}

fn parent_pid() -> Option<u32> {
    let pid = rustix::process::getppid()?;
    u32::try_from(pid.as_raw_nonzero().get()).ok()
}

#[cfg(target_os = "linux")]
fn process_scope() -> Option<ProcessScope> {
    use std::os::unix::fs::MetadataExt;

    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    let namespace = std::fs::metadata("/proc/self/ns/pid").ok()?;
    Some(ProcessScope::Linux {
        boot: Uuid::parse_str(boot.trim()).ok()?.to_string(),
        namespace_device: namespace.dev(),
        namespace_inode: namespace.ino(),
    })
}

#[cfg(target_os = "linux")]
fn process_start(pid: u32) -> io::Result<Option<ProcessStart>> {
    use rustix::{
        io::Errno,
        process::{test_kill_process, Pid},
    };

    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // Procfs can hide an existing PID. The native existence check
            // delivers no signal and must independently report absence.
            if i32::try_from(pid)
                .ok()
                .and_then(Pid::from_raw)
                .is_some_and(|pid| test_kill_process(pid) == Err(Errno::SRCH))
            {
                return Ok(None);
            }
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    // The parenthesized process name can itself contain a closing parenthesis.
    // Field 22 is the kernel start time in ticks.
    let ticks = stat
        .rsplit_once(')')
        .and_then(|(_, fields)| fields.split_ascii_whitespace().nth(19))
        .and_then(|ticks| ticks.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid process start time"))?;
    Ok(Some(ProcessStart::Linux { ticks }))
}

#[cfg(target_os = "macos")]
fn process_scope() -> Option<ProcessScope> {
    use std::{process::Command, sync::OnceLock};

    static BOOT: OnceLock<Option<String>> = OnceLock::new();
    let boot = BOOT.get_or_init(|| {
        let output = Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.bootsessionuuid"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let identifier = std::str::from_utf8(&output.stdout).ok()?;
        Some(Uuid::parse_str(identifier.trim()).ok()?.to_string())
    });
    Some(ProcessScope::Macos {
        boot: boot.as_ref()?.clone(),
    })
}

#[cfg(target_os = "macos")]
fn process_start(pid: u32) -> io::Result<Option<ProcessStart>> {
    use std::mem::{size_of, MaybeUninit};

    // Public proc_bsdinfo layout from the platform SDK. The unused fields
    // are grouped by their size so the returned native start time stays aligned.
    #[repr(C)]
    struct BsdInfo {
        process_flags_and_status: [u32; 3],
        pid: u32,
        parent_and_user_fields: [u32; 8],
        command: [u8; 16],
        name: [u8; 32],
        files_and_terminal_fields: [u32; 6],
        start_seconds: u64,
        start_microseconds: u64,
    }
    const PROC_PIDTBSDINFO: i32 = 3;
    #[link(name = "proc")]
    unsafe extern "C" {
        fn proc_pidinfo(
            pid: i32,
            flavor: i32,
            argument: u64,
            buffer: *mut std::ffi::c_void,
            size: i32,
        ) -> i32;
    }

    let native_pid = i32::try_from(pid)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid native PID"))?;
    let mut info = MaybeUninit::<BsdInfo>::zeroed();
    let size = size_of::<BsdInfo>() as i32;
    // SAFETY: the buffer is the SDK's proc_bsdinfo size and alignment.
    let count = unsafe {
        proc_pidinfo(
            native_pid,
            PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if count == 0 {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error()) {
            Ok(None)
        } else {
            Err(error)
        };
    }
    if count != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incomplete native process identity",
        ));
    }
    // SAFETY: proc_pidinfo returned the full structure and its fields are integers.
    let info = unsafe { info.assume_init() };
    if info.pid != pid || info.start_seconds == 0 || info.start_microseconds >= 1_000_000 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid native process start time",
        ));
    }
    Ok(Some(ProcessStart::Macos {
        seconds: info.start_seconds,
        microseconds: info.start_microseconds,
    }))
}
