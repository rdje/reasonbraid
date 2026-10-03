//! Node-local workload identity storage. Each DER file is replaced privately;
//! pair-level crash consistency is separately owned by `PEER-COLLAB.4.2.2`.

use std::io;
use std::path::Path;

/// Decode the enrollment/rotation wire's hexadecimal DER without indexing UTF-8.
pub fn decode_identity_hex(s: &str) -> Result<Vec<u8>, String> {
    let bytes = s.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err("odd-length hex".to_string());
    }
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16);
            let lo = (pair[1] as char).to_digit(16);
            match (hi, lo) {
                (Some(hi), Some(lo)) => Ok(((hi << 4) | lo) as u8),
                _ => Err("non-hex digit".to_string()),
            }
        })
        .collect()
}

/// Store `cert.der` and `key.der` beside the journal with owner-only permissions.
///
/// Storage is qualified for Linux POSIX permissions and macOS ACL refusal.
/// It requires an operator-owned directory that other users cannot write;
/// on macOS it must have no extended ACL. Symlinks/non-regular destinations
/// are refused; replacements use new
/// inodes rather than truncating potentially hard-linked files. Both files are
/// staged and synced before publication, but the two renames are not a pair-level
/// transaction. An error after the first rename can still leave a mixed pair.
pub fn persist_workload_identity(journal: &Path, cert: &[u8], key: &[u8]) -> io::Result<()> {
    let dir = journal.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "journal has no parent directory",
        )
    })?;
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    persist(dir, cert, key)
}

#[cfg(not(unix))]
fn persist(_dir: &Path, _cert: &[u8], _key: &[u8]) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "protected workload identity storage requires Unix",
    ))
}

#[cfg(unix)]
fn persist(dir: &Path, cert: &[u8], key: &[u8]) -> io::Result<()> {
    use std::fs::File;
    use std::os::unix::fs::MetadataExt;

    use rustix::fs::{open, renameat, Mode, OFlags};

    // Hold the directory for every subsequent operation: changing the pathname
    // during the write must not redirect secret bytes into another directory.
    let dir = File::from(open(
        dir,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let metadata = dir.metadata()?;
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "identity directory must be owned by this user and not writable by group or others",
        ));
    }
    check_no_extended_acl(&dir)?;
    check_destination(&dir, "cert.der")?;
    check_destination(&dir, "key.der")?;
    let cert = StagedFile::new(&dir, cert)?;
    let key = StagedFile::new(&dir, key)?;
    check_destination(&dir, "cert.der")?;
    check_destination(&dir, "key.der")?;
    // A concurrent symlink introduced after the check is replaced by renameat,
    // never followed. No existing inode is opened for writing.
    renameat(&dir, cert.name.as_str(), &dir, "cert.der")?;
    renameat(&dir, key.name.as_str(), &dir, "key.der")?;
    dir.sync_all()
}

#[cfg(unix)]
fn check_destination(dir: &std::fs::File, name: &str) -> io::Result<()> {
    use rustix::fs::{statat, AtFlags, FileType};

    match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("refusing non-regular identity destination {name}"),
        )),
        Err(rustix::io::Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(target_os = "linux")]
fn check_no_extended_acl(_file: &std::fs::File) -> io::Result<()> {
    // POSIX ACL named-user/group permissions are bounded by the group-class
    // mask reflected in mode bits. macOS extended ACLs are a separate layer.
    Ok(())
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn check_no_extended_acl(_file: &std::fs::File) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "identity ACL protection is qualified only for macOS and Linux",
    ))
}

#[cfg(target_os = "macos")]
fn check_no_extended_acl(file: &std::fs::File) -> io::Result<()> {
    use std::ffi::{c_int, c_void};
    use std::os::fd::AsRawFd;

    // Public Darwin sys/acl.h ABI, supplied by the OS C library. Inspect the
    // held descriptor rather than re-opening a replaceable pathname.
    unsafe extern "C" {
        fn acl_get_fd(fd: c_int) -> *mut c_void;
        fn acl_free(acl: *mut c_void) -> c_int;
    }

    // SAFETY: `file` owns a live fd throughout this synchronous call. The API
    // borrows it and returns either null or independently allocated ACL storage.
    let acl = unsafe { acl_get_fd(file.as_raw_fd()) };
    if acl.is_null() {
        let error = io::Error::last_os_error();
        // Darwin reports ENOENT when this live object's extended ACL is absent.
        // Unsupported retrieval and every other error fail closed.
        return if error.kind() == io::ErrorKind::NotFound {
            Ok(())
        } else {
            Err(error)
        };
    }
    // SAFETY: this is the non-null allocation just returned by acl_get_fd,
    // never dereferenced or shared, and released exactly once before any return.
    if unsafe { acl_free(acl) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "identity storage must have no extended ACLs",
    ))
}

#[cfg(unix)]
struct StagedFile<'a> {
    dir: &'a std::fs::File,
    name: String,
}

#[cfg(unix)]
impl<'a> StagedFile<'a> {
    fn new(dir: &'a std::fs::File, bytes: &[u8]) -> io::Result<Self> {
        use std::io::Write;

        use rustix::fs::{fchmod, openat, Mode, OFlags};

        let name = format!(".rb-identity-{}.tmp", uuid::Uuid::now_v7());
        let mode = Mode::RUSR | Mode::WUSR;
        let mut file = std::fs::File::from(openat(
            dir,
            name.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            mode,
        )?);
        let staged = Self { dir, name };
        // Creation never grants another user a bit; chmod restores owner bits
        // even under a restrictive umask, before writing any secret bytes.
        fchmod(&file, mode)?;
        // Also refuse an ACL inherited during creation, before any bytes are
        // written. Do not silently edit the operator's directory permissions.
        check_no_extended_acl(&file)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(staged)
    }
}

#[cfg(unix)]
impl Drop for StagedFile<'_> {
    fn drop(&mut self) {
        // Remove only the exclusively created temporary name. After publication
        // it is absent; a failure before publication leaves no partial DER file.
        let _ = rustix::fs::unlinkat(self.dir, self.name.as_str(), rustix::fs::AtFlags::empty());
    }
}
