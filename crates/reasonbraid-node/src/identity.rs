//! Private node-local identity publication with bounded, recoverable pair intent.

use std::io;
use std::path::Path;

const RECORD_MAGIC: &[u8; 8] = b"RBID\0\0\0\x01";
const MAX_DER: usize = 65_536;
const MAX_RECORD: usize = 16 + 2 * MAX_DER;
const PENDING: &str = ".rb-identity-pending";

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn encode_record(cert: &[u8], key: &[u8]) -> io::Result<Vec<u8>> {
    if cert.is_empty() || key.is_empty() || cert.len() > MAX_DER || key.len() > MAX_DER {
        return Err(invalid(
            "identity DER components must contain 1..=65536 bytes",
        ));
    }
    let mut record = Vec::with_capacity(16 + cert.len() + key.len());
    record.extend_from_slice(RECORD_MAGIC);
    record.extend_from_slice(&(cert.len() as u32).to_be_bytes());
    record.extend_from_slice(&(key.len() as u32).to_be_bytes());
    record.extend_from_slice(cert);
    record.extend_from_slice(key);
    Ok(record)
}

fn decode_record(record: &[u8]) -> io::Result<(&[u8], &[u8])> {
    if record.len() < 16 || record.len() > MAX_RECORD || &record[..8] != RECORD_MAGIC {
        return Err(invalid("invalid or unsupported identity recovery record"));
    }
    let cert_len = u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize;
    let key_len = u32::from_be_bytes(record[12..16].try_into().unwrap()) as usize;
    if cert_len == 0
        || key_len == 0
        || cert_len > MAX_DER
        || key_len > MAX_DER
        || record.len() != 16 + cert_len + key_len
    {
        return Err(invalid("invalid identity recovery record lengths"));
    }
    Ok((&record[16..16 + cert_len], &record[16 + cert_len..]))
}

fn parse_identity(cert: &[u8], key: Vec<u8>) -> io::Result<rcgen::KeyPair> {
    let key = rustls_pki_types::PrivateKeyDer::try_from(key)
        .map_err(|_| invalid("invalid workload private key DER"))?;
    let key = rcgen::KeyPair::from_der_and_sign_algo(&key, &rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|_| invalid("invalid workload P-256 private key"))?;
    let (remaining, certificate) = x509_parser::parse_x509_certificate(cert)
        .map_err(|_| invalid("invalid workload certificate DER"))?;
    if !remaining.is_empty()
        || certificate.public_key().subject_public_key.unused_bits != 0
        || certificate.public_key().subject_public_key.data.as_ref() != key.public_key_raw()
    {
        return Err(invalid("workload certificate and private key do not match"));
    }
    Ok(key)
}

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

fn journal_directory(journal: &Path) -> io::Result<&Path> {
    let dir = journal.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "journal has no parent directory",
        )
    })?;
    Ok(if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    })
}

/// Store `cert.der` and `key.der` privately with a durable pair recovery record.
///
/// Storage is qualified for Linux POSIX permissions and macOS ACL refusal.
/// It requires an operator-owned directory that other users cannot write;
/// on macOS it must have no extended ACL. Symlinks/non-regular destinations
/// are refused; replacements use new
/// inodes rather than truncating potentially hard-linked files. A private pending
/// record precedes either publication; the cooperating reader recovers it before
/// loading the pair. Earlier binaries require offline recovery before rollback.
pub fn persist_workload_identity(journal: &Path, cert: &[u8], key: &[u8]) -> io::Result<()> {
    persist(journal_directory(journal)?, cert, key)
}

/// Recover any pending publication, then load private, matching DER material.
/// This checks pair coherence, not issuer trust, validity or enrollment authority.
pub fn load_workload_identity(journal: &Path) -> io::Result<(Vec<u8>, rcgen::KeyPair)> {
    load(journal_directory(journal)?)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn persist(_dir: &Path, _cert: &[u8], _key: &[u8]) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "protected identity storage is qualified only for macOS and Linux",
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn load(_dir: &Path) -> io::Result<(Vec<u8>, rcgen::KeyPair)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "protected identity storage is qualified only for macOS and Linux",
    ))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn open_locked_directory(dir: &Path) -> io::Result<std::fs::File> {
    use std::fs::File;
    use std::os::unix::fs::MetadataExt;

    use rustix::fs::{flock, open, FlockOperation, Mode, OFlags};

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
    // Advisory and nonblocking: only cooperating readers are covered, and a
    // contended or unsupported lock must not stall the async node indefinitely.
    flock(&dir, FlockOperation::NonBlockingLockExclusive)?;
    Ok(dir)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PublishPoint {
    IntentStaged,
    IntentDurable,
    CertificatePublished,
    KeyPublished,
    PairDurable,
    IntentRetired,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn persist(dir: &Path, cert: &[u8], key: &[u8]) -> io::Result<()> {
    persist_with_hook(dir, cert, key, |_| Ok(()))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn persist_with_hook(
    dir: &Path,
    cert: &[u8],
    key: &[u8],
    mut boundary: impl FnMut(PublishPoint) -> io::Result<()>,
) -> io::Result<()> {
    use rustix::fs::{renameat, unlinkat, AtFlags};

    let record = encode_record(cert, key)?;
    parse_identity(cert, key.to_vec())?;
    let dir = open_locked_directory(dir)?;
    recover_pending(&dir)?;
    check_destination(&dir, "cert.der")?;
    check_destination(&dir, "key.der")?;
    check_destination(&dir, PENDING)?;
    let intent = StagedFile::new(&dir, &record)?;
    boundary(PublishPoint::IntentStaged)?;
    renameat(&dir, intent.name.as_str(), &dir, PENDING)?;
    dir.sync_all()?;
    boundary(PublishPoint::IntentDurable)?;
    materialize(&dir, cert, key, &mut boundary)?;
    unlinkat(&dir, PENDING, AtFlags::empty())?;
    boundary(PublishPoint::IntentRetired)?;
    dir.sync_all()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn materialize(
    dir: &std::fs::File,
    cert: &[u8],
    key: &[u8],
    mut boundary: impl FnMut(PublishPoint) -> io::Result<()>,
) -> io::Result<()> {
    use rustix::fs::renameat;

    check_destination(dir, "cert.der")?;
    check_destination(dir, "key.der")?;
    let cert = StagedFile::new(dir, cert)?;
    let key = StagedFile::new(dir, key)?;
    check_destination(dir, "cert.der")?;
    check_destination(dir, "key.der")?;
    // A concurrent symlink introduced after the check is replaced by renameat,
    // never followed. No existing inode is opened for writing.
    renameat(dir, cert.name.as_str(), dir, "cert.der")?;
    boundary(PublishPoint::CertificatePublished)?;
    renameat(dir, key.name.as_str(), dir, "key.der")?;
    boundary(PublishPoint::KeyPublished)?;
    dir.sync_all()?;
    boundary(PublishPoint::PairDurable)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn recover_pending(dir: &std::fs::File) -> io::Result<()> {
    use rustix::fs::{unlinkat, AtFlags};

    let record = match read_private(dir, PENDING, MAX_RECORD) {
        Ok(record) => record,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let (cert, key) = decode_record(&record)?;
    parse_identity(cert, key.to_vec())?;
    materialize(dir, cert, key, |_| Ok(()))?;
    unlinkat(dir, PENDING, AtFlags::empty())?;
    dir.sync_all()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn load(dir: &Path) -> io::Result<(Vec<u8>, rcgen::KeyPair)> {
    let dir = open_locked_directory(dir)?;
    recover_pending(&dir)?;
    let cert = read_private(&dir, "cert.der", MAX_DER)?;
    let key = read_private(&dir, "key.der", MAX_DER)?;
    let key = parse_identity(&cert, key)?;
    Ok((cert, key))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn read_private(dir: &std::fs::File, name: &str, limit: usize) -> io::Result<Vec<u8>> {
    use rustix::fs::{openat, Mode, OFlags};
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;

    // NONBLOCK prevents a concurrently substituted FIFO from blocking at open.
    let file = std::fs::File::from(
        openat(
            dir,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|e| {
            let kind = io::Error::from(e).kind();
            let action = if kind == io::ErrorKind::NotFound {
                "missing"
            } else {
                "could not open"
            };
            io::Error::new(kind, format!("{action} {name}: {e}"))
        })?,
    );
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{name} must be a private regular file owned by this user"),
        ));
    }
    check_no_extended_acl(&file)?;
    if metadata.len() > limit as u64 {
        return Err(invalid("identity file exceeds its size bound"));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(invalid("identity file exceeds its size bound"));
    }
    Ok(bytes)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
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
pub(crate) fn check_no_extended_acl(_file: &std::fs::File) -> io::Result<()> {
    // POSIX ACL named-user/group permissions are bounded by the group-class
    // mask reflected in mode bits. macOS extended ACLs are a separate layer.
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn check_no_extended_acl(file: &std::fs::File) -> io::Result<()> {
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
struct StagedFile<'a> {
    dir: &'a std::fs::File,
    name: String,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for StagedFile<'_> {
    fn drop(&mut self) {
        // Remove only the exclusively created temporary name. After publication
        // it is absent; a failure before publication leaves no partial DER file.
        let _ = rustix::fs::unlinkat(self.dir, self.name.as_str(), rustix::fs::AtFlags::empty());
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::io::{BufRead, Write};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    fn pair() -> (Vec<u8>, Vec<u8>) {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(vec!["synthetic-node.invalid".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        (cert.der().to_vec(), key.serialize_der())
    }

    fn private_file(path: &Path, bytes: &[u8]) {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .unwrap();
        file.write_all(bytes).unwrap();
        file.sync_all().unwrap();
    }

    #[test]
    fn the_record_refuses_versions_lengths_truncation_and_trailing_bytes() {
        let good = encode_record(b"cert", b"key").unwrap();
        assert_eq!(decode_record(&good).unwrap(), (&b"cert"[..], &b"key"[..]));
        let mut version = good.clone();
        version[7] = 2;
        let mut zero = good.clone();
        zero[8..12].copy_from_slice(&0_u32.to_be_bytes());
        let mut oversize = good.clone();
        oversize[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
        let mut extra = good.clone();
        extra.push(0);
        for bad in [
            version,
            zero,
            oversize,
            extra,
            good[..good.len() - 1].to_vec(),
            vec![0; 15],
        ] {
            assert!(decode_record(&bad).is_err());
        }
        assert!(encode_record(b"", b"key").is_err());
        assert!(encode_record(b"cert", &vec![0; MAX_DER + 1]).is_err());
    }

    #[test]
    fn a_corrupt_pending_record_is_preserved_without_stale_fallback() {
        let fixture = Fixture::create("identity-recovery", "corrupt-pending").unwrap();
        let journal = fixture.join("node.db");
        let (cert, key) = pair();
        persist_workload_identity(&journal, &cert, &key).unwrap();
        private_file(&fixture.join(PENDING), b"unsupported or truncated record");
        assert!(load_workload_identity(&journal).is_err());
        assert!(persist_workload_identity(&journal, &cert, &key).is_err());
        assert_eq!(std::fs::read(fixture.join("cert.der")).unwrap(), cert);
        assert_eq!(std::fs::read(fixture.join("key.der")).unwrap(), key);
        assert_eq!(
            std::fs::read(fixture.join(PENDING)).unwrap(),
            b"unsupported or truncated record"
        );
    }

    #[test]
    fn first_enrollment_recovers_only_after_its_complete_intent_is_published() {
        for point in [PublishPoint::IntentStaged, PublishPoint::IntentDurable] {
            let fixture = Fixture::create("identity-recovery", "first-enrollment").unwrap();
            let journal = fixture.join("node.db");
            let (cert, key) = pair();
            let result = persist_with_hook(fixture.path(), &cert, &key, |at| {
                if at == point {
                    Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "controlled interruption",
                    ))
                } else {
                    Ok(())
                }
            });
            assert!(result.is_err());
            assert!(!fixture.join("cert.der").exists());
            assert!(!fixture.join("key.der").exists());
            if point == PublishPoint::IntentStaged {
                assert!(!fixture.join(PENDING).exists());
                assert_eq!(
                    load_workload_identity(&journal).unwrap_err().kind(),
                    io::ErrorKind::NotFound
                );
            } else {
                let loaded = load_workload_identity(&journal).unwrap();
                assert_eq!(loaded.0, cert);
                assert_eq!(loaded.1.serialize_der(), key);
                assert!(!fixture.join(PENDING).exists());
            }
        }
    }

    #[test]
    fn the_reader_refuses_a_mixed_pair_and_unsafe_legacy_permissions() {
        let fixture = Fixture::create("identity-recovery", "legacy-read").unwrap();
        let journal = fixture.join("node.db");
        let (cert, key) = pair();
        let (_, foreign_key) = pair();
        persist_workload_identity(&journal, &cert, &key).unwrap();
        assert!(load_workload_identity(&journal).is_ok());
        assert!(persist_workload_identity(&journal, &cert, &foreign_key).is_err());
        assert!(persist_workload_identity(&journal, b"invalid DER", &key).is_err());
        assert!(persist_workload_identity(&journal, &cert, b"invalid DER").is_err());
        assert_eq!(std::fs::read(fixture.join("cert.der")).unwrap(), cert);
        assert_eq!(std::fs::read(fixture.join("key.der")).unwrap(), key);
        assert!(!fixture.join(PENDING).exists());
        std::fs::write(fixture.join("key.der"), &foreign_key).unwrap();
        assert!(load_workload_identity(&journal)
            .unwrap_err()
            .to_string()
            .contains("do not match"));
        persist_workload_identity(&journal, &cert, &key).unwrap();
        std::fs::set_permissions(
            fixture.join("key.der"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        assert_eq!(
            load_workload_identity(&journal).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn a_redirected_or_nonprivate_pending_record_is_not_read_or_replaced() {
        let fixture = Fixture::create("identity-recovery", "unsafe-pending").unwrap();
        let journal = fixture.join("node.db");
        let (cert, key) = pair();
        persist_workload_identity(&journal, &cert, &key).unwrap();
        let record = encode_record(&cert, &key).unwrap();
        let unrelated = fixture.join("unrelated");
        private_file(&unrelated, &record);
        std::os::unix::fs::symlink(&unrelated, fixture.join(PENDING)).unwrap();
        assert!(load_workload_identity(&journal).is_err());
        assert!(persist_workload_identity(&journal, &cert, &key).is_err());
        assert_eq!(std::fs::read(&unrelated).unwrap(), record);
        std::fs::remove_file(fixture.join(PENDING)).unwrap();
        private_file(&fixture.join(PENDING), &record);
        std::fs::set_permissions(
            fixture.join(PENDING),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        assert_eq!(
            load_workload_identity(&journal).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn cooperating_readers_and_writers_refuse_a_contended_directory() {
        let fixture = Fixture::create("identity-recovery", "lock").unwrap();
        let journal = fixture.join("node.db");
        let (cert, key) = pair();
        persist_workload_identity(&journal, &cert, &key).unwrap();
        let held = open_locked_directory(fixture.path()).unwrap();
        assert_eq!(
            load_workload_identity(&journal).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(
            persist_workload_identity(&journal, &cert, &key)
                .unwrap_err()
                .kind(),
            io::ErrorKind::WouldBlock
        );
        drop(held);
        assert!(load_workload_identity(&journal).is_ok());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pending_record_with_an_extended_read_acl_is_refused_before_recovery() {
        let fixture = Fixture::create("identity-recovery", "pending-acl").unwrap();
        let journal = fixture.join("node.db");
        let (cert, key) = pair();
        persist_workload_identity(&journal, &cert, &key).unwrap();
        private_file(&fixture.join(PENDING), &encode_record(&cert, &key).unwrap());
        let status = std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone allow read"])
            .arg(fixture.join(PENDING))
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(
            std::fs::metadata(fixture.join(PENDING))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            load_workload_identity(&journal).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(persist_workload_identity(&journal, &cert, &key).is_err());
        assert_eq!(std::fs::read(fixture.join("cert.der")).unwrap(), cert);
        assert_eq!(std::fs::read(fixture.join("key.der")).unwrap(), key);
    }

    /// Only the controlling test opts in. This is a test executable hook,
    /// never a runtime flag or provider invocation in the shipped binary.
    #[test]
    #[ignore = "child waits at a publication boundary for its controlling test to kill it"]
    fn identity_publication_child() {
        let relative = std::env::var("RB_TEST_IDENTITY_FIXTURE").expect("controlling fixture");
        let relative = Path::new(&relative);
        assert!(relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_))));
        let dir = reasonbraid_core::repository_root().unwrap().join(relative);
        let cert = std::fs::read(dir.join("new-cert.der")).unwrap();
        let key = std::fs::read(dir.join("new-key.der")).unwrap();
        let point = std::env::var("RB_TEST_IDENTITY_POINT").unwrap();
        persist_with_hook(&dir, &cert, &key, |at| {
            if format!("{at:?}") == point {
                // With one test thread, libtest leaves its status prefix on
                // this line. Frame readiness independently of that prefix.
                println!("\nIDENTITY_BOUNDARY_READY");
                std::io::stdout().flush().unwrap();
                loop {
                    std::thread::park();
                }
            }
            Ok(())
        })
        .unwrap();
        panic!("the selected publication boundary was not reached");
    }

    #[test]
    fn killed_publications_restart_with_one_coherent_identity_at_every_boundary() {
        use std::process::{Command, Stdio};
        use std::sync::mpsc;
        use std::time::Duration;

        let root = reasonbraid_core::repository_root().unwrap();
        for point in [
            PublishPoint::IntentStaged,
            PublishPoint::IntentDurable,
            PublishPoint::CertificatePublished,
            PublishPoint::KeyPublished,
            PublishPoint::PairDurable,
            PublishPoint::IntentRetired,
        ] {
            let fixture = Fixture::create("identity-recovery", "kill").unwrap();
            let journal = fixture.join("node.db");
            let old = pair();
            let new = pair();
            persist_workload_identity(&journal, &old.0, &old.1).unwrap();
            private_file(&fixture.join("new-cert.der"), &new.0);
            private_file(&fixture.join("new-key.der"), &new.1);
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "identity::tests::identity_publication_child",
                    "--ignored",
                    "--nocapture",
                ])
                .current_dir(&root)
                .env(
                    "RB_TEST_IDENTITY_FIXTURE",
                    fixture.path().strip_prefix(&root).unwrap(),
                )
                .env("RB_TEST_IDENTITY_POINT", format!("{point:?}"))
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap();
            let stdout = child.stdout.take().unwrap();
            let (sender, receiver) = mpsc::channel();
            let reader = std::thread::spawn(move || {
                let ready = std::io::BufReader::new(stdout)
                    .lines()
                    .any(|line| line.is_ok_and(|line| line == "IDENTITY_BOUNDARY_READY"));
                let _ = sender.send(ready);
            });
            let ready = receiver.recv_timeout(Duration::from_secs(60));
            // Always terminate and reap before asserting the boundary result.
            let killed = child.kill();
            let status = child.wait().unwrap();
            reader.join().unwrap();
            killed.unwrap();
            assert!(ready.unwrap(), "{point:?}: boundary not reached");
            assert!(!status.success(), "the publisher was killed");
            let expected = if point == PublishPoint::IntentStaged {
                &old
            } else {
                &new
            };
            let loaded = load_workload_identity(&journal).unwrap();
            assert_eq!(loaded.0, expected.0, "{point:?}");
            assert_eq!(loaded.1.serialize_der(), expected.1, "{point:?}");
            assert!(!fixture.join(PENDING).exists());
            assert!(
                load_workload_identity(&journal).is_ok(),
                "recovery is idempotent"
            );
        }
    }
}
