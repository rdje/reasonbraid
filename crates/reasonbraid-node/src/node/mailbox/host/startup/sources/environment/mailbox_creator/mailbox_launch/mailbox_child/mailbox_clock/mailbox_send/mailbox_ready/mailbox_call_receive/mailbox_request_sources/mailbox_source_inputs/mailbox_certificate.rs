//! Private certificate FD/bytes only. Header is no X.509/TLS qualification.
use crate::configuration_file::HeldConfiguration;
use std::io;
const HEADER: &[u8] = b"-----BEGIN CERTIFICATE-----";
pub(super) struct HeldMailboxCertificate {
    file: HeldConfiguration,
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "private mailbox certificate source refused",
    )
}
impl HeldMailboxCertificate {
    pub(super) fn open(path: &str, attempts: &str, key_path: &str) -> io::Result<Self> {
        for name in [path, attempts, key_path] {
            crate::configuration_path::relative(name)?;
        }
        // Refuse a configured key/attempts collision before opening any bytes.
        if path == key_path
            || path == attempts
            || path
                .strip_prefix(attempts)
                .is_some_and(|tail| tail.starts_with('/'))
        {
            return Err(refused());
        }
        let file = HeldConfiguration::open_private(path, 4096)?;
        if !file.bytes().starts_with(HEADER) {
            return Err(refused());
        }
        let held = Self { file };
        held.check()?;
        Ok(held)
    }
    pub(super) fn check(&self) -> io::Result<()> {
        self.file.check()
    }
    pub(super) fn bytes(&self) -> &[u8] {
        self.file.bytes()
    }
    pub(super) fn len(&self) -> usize {
        self.file.bytes().len()
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    fn write(path: &std::path::Path, bytes: &[u8]) {
        fs::write(path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    fn setup() -> (Fixture, String) {
        let fixture = Fixture::create("mailbox-certificate-tests", "private").unwrap();
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
        write(&fixture.join("certificate.pem"), HEADER);
        let base = fixture
            .path()
            .strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        (fixture, base)
    }
    fn open(base: &str) -> io::Result<HeldMailboxCertificate> {
        HeldMailboxCertificate::open(
            &format!("{base}/certificate.pem"),
            &format!("{base}/attempts"),
            &format!("{base}/unopened.key"),
        )
    }
    #[test]
    fn private_certificate_holds_exact_file_without_opening_key_or_attempts() {
        let (fixture, base) = setup();
        let held = open(&base).unwrap();
        assert_eq!(held.len(), HEADER.len());
        held.check().unwrap();
        held.check().unwrap();
        assert!(!fixture.join("unopened.key").exists());
        assert!(!fixture.join("attempts").exists());
        println!("mailbox certificate witness: actual held private bounded read-only FD/bytes, repeated current name/stamp/byte checks; no key/attempts opened, header only/no X.509/TLS/Call/source-use permission");
    }
    #[test]
    fn changed_certificate_name_bytes_parent_modes_and_nested_repository_refuse() {
        for fault in 0..4 {
            let (fixture, base) = setup();
            let path = fixture.join("certificate.pem");
            let held = open(&base).unwrap();
            match fault {
                0 => {
                    fs::rename(&path, fixture.join("old.pem")).unwrap();
                    write(&path, HEADER);
                }
                1 => write(&path, b"-----BEGIN CERTIFICATE-----changed"),
                2 => {
                    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o755)).unwrap()
                }
                _ => write(&fixture.join(".git"), b"boundary marker; never inspect"),
            }
            assert!(held.check().is_err(), "certificate fault{fault}");
        }
    }
    #[test]
    fn malformed_overlimit_links_fifo_and_unsafe_file_modes_refuse() {
        for fault in 0..6 {
            let (fixture, base) = setup();
            let path = fixture.join("certificate.pem");
            match fault {
                0 => write(&path, b"not certificate data"),
                1 => {
                    let mut bytes = HEADER.to_vec();
                    bytes.resize(4097, b' ');
                    write(&path, &bytes);
                }
                2 => {
                    fs::rename(&path, fixture.join("other.pem")).unwrap();
                    symlink("other.pem", &path).unwrap();
                }
                3 => fs::hard_link(&path, fixture.join("extra.pem")).unwrap(),
                4 => {
                    fs::remove_file(&path).unwrap();
                    assert!(std::process::Command::new("mkfifo")
                        .args(["-m", "600"])
                        .arg(&path)
                        .status()
                        .unwrap()
                        .success());
                }
                _ => fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap(),
            }
            assert!(open(&base).is_err(), "certificate fault{fault}");
        }
        let (fixture, base) = setup();
        let mut exact = HEADER.to_vec();
        exact.resize(4096, b' ');
        write(&fixture.join("certificate.pem"), &exact);
        assert_eq!(open(&base).unwrap().len(), 4096);
    }
    #[test]
    fn key_or_attempts_collision_refuses_before_any_named_open() {
        let (fixture, base) = setup();
        // Missing colliding names must return our InvalidData before a filesystem
        // NotFound/open. No actual credential is created for this physical check.
        let key = format!("{base}/unopened.key");
        let attempts = format!("{base}/attempts");
        for path in [&key, &attempts, &format!("{attempts}/certificate.pem")] {
            let error = match HeldMailboxCertificate::open(path, &attempts, &key) {
                Ok(_) => panic!("collision accepted"),
                Err(error) => error,
            };
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert_eq!(
                error.to_string(),
                "private mailbox certificate source refused"
            );
        }
        assert!(!fixture.join("unopened.key").exists());
    }
}
