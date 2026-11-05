//! Keep unrelated parent descriptors out of fixed macOS stdio-only children.
//!
//! An OS library can open a file without CLOEXEC while another thread spawns.
//! Mark only the forked child's copies; never close or change the parent's
//! descriptors. The unchanged Python inventory still refuses unexpected handles.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

// Bound syscall count before allowing exec. The observed host limit is 4096.
// Unsupported larger/unbounded limits fail before executing the fixed program.
const MAX_DESCRIPTOR_BOUND: i64 = 1 << 20;

pub(super) fn configure(command: &mut Command) -> io::Result<()> {
    // Existing descriptors may exceed a subsequently lowered soft limit. Keep
    // their upper bound as well. This parent-side inventory reads names only;
    // no descriptor number here authorizes a close or a change in the parent.
    let mut observed = 3;
    for entry in std::fs::read_dir("/dev/fd")? {
        let name = entry?.file_name();
        let descriptor: i64 = name
            .to_str()
            .and_then(|name| name.parse().ok())
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        observed = observed.max(
            descriptor
                .checked_add(1)
                .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?,
        );
    }
    descriptor_bound(3, observed)?;

    // SAFETY: after fork this closure uses integer operations and only the
    // async-signal-safe sysconf/fcntl APIs. OS errors use allocation-free raw
    // error values. It acquires no locks, allocates nothing and runs no directory
    // iteration. Stdio 0/1/2 and Rust's CLOEXEC exec-error pipe remain usable.
    unsafe {
        command.pre_exec(move || {
            let limit = libc::sysconf(libc::_SC_OPEN_MAX);
            let bound = descriptor_bound(limit, observed)?;
            for descriptor in 3..bound {
                mark_close_on_exec(descriptor)?;
            }
            Ok(())
        });
    }
    Ok(())
}

fn descriptor_bound(limit: i64, observed: i64) -> io::Result<libc::c_int> {
    let bound = limit.max(observed);
    if limit < 3 || observed < 3 || bound > MAX_DESCRIPTOR_BOUND {
        return Err(io::Error::from_raw_os_error(libc::EINVAL));
    }
    Ok(bound as libc::c_int)
}

fn mark_close_on_exec(descriptor: libc::c_int) -> io::Result<()> {
    let flags = loop {
        // SAFETY: fcntl accepts a raw integer, including a closed slot; GETFD
        // takes no pointer. EBADF is expected for empty slots in this child.
        let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
        if flags >= 0 {
            break flags;
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error() {
            Some(libc::EINTR) => continue,
            Some(libc::EBADF) => return Ok(()),
            _ => return Err(error),
        }
    };
    if flags & libc::FD_CLOEXEC != 0 {
        return Ok(());
    }
    loop {
        // SAFETY: SETFD's third argument is an integer flag word, not a pointer.
        // Only this post-fork descriptor table changes; file status flags and
        // the parent's descriptor flags are untouched. Exec performs the close.
        if unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags | libc::FD_CLOEXEC) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EINTR) {
            return Err(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_covers_lowered_limits_and_refuses_unbounded_work() {
        assert_eq!(descriptor_bound(4096, 200).unwrap(), 4096);
        assert_eq!(descriptor_bound(128, 513).unwrap(), 513);
        for (limit, observed) in [(-1, 3), (2, 3), (3, 2), (1 << 21, 3), (3, 1 << 21)] {
            assert_eq!(
                descriptor_bound(limit, observed)
                    .unwrap_err()
                    .raw_os_error(),
                Some(libc::EINVAL)
            );
        }
    }
}
