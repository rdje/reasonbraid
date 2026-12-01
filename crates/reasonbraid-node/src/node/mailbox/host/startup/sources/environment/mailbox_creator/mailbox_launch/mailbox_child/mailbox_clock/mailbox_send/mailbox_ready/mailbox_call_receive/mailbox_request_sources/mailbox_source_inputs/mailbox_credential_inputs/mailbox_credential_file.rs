//! Private bounded key FD and bytes; no source or transport permission.
use crate::configuration_file::HeldConfiguration;
use serde::Deserialize;
use std::io;
use std::time::{Duration, Instant};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: String,
    kind: String,
    value: String,
}
pub(super) struct HeldMailboxCredential {
    file: HeldConfiguration,
    cut: Instant,
    // Private only. Neither this parsed value nor raw file bytes are zeroized.
    _value: Vec<u8>,
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "private mailbox credential lease refused",
    )
}
fn remaining(cut: Instant) -> io::Result<()> {
    let remaining = cut
        .checked_duration_since(Instant::now())
        .ok_or_else(refused)?;
    if remaining.is_zero() || remaining > Duration::from_secs(45) {
        return Err(refused());
    }
    Ok(())
}
impl HeldMailboxCredential {
    pub(super) fn open(
        path: &str,
        version: &str,
        canonical_body: &[u8],
        cut: Instant,
    ) -> io::Result<Self> {
        remaining(cut)?;
        if !(1..=128).contains(&version.len())
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            || canonical_body.is_empty()
            || canonical_body.len() > crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES
        {
            return Err(refused());
        }
        let file = HeldConfiguration::open_private(path, 1024)?;
        if file.bytes().iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
            return Err(refused());
        }
        let envelope: Envelope = serde_json::from_slice(file.bytes()).map_err(|_| refused())?;
        if envelope.version != version
            || envelope.kind != "api-key"
            || !(8..=512).contains(&envelope.value.len())
            || !envelope
                .value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+=/-".contains(&b))
            || canonical_body
                .windows(envelope.value.len())
                .any(|bytes| bytes == envelope.value.as_bytes())
        {
            return Err(refused());
        }
        let held = Self {
            file,
            cut,
            _value: envelope.value.into_bytes(),
        };
        held.check()?;
        Ok(held)
    }
    pub(super) fn stdin_pipe(&self) -> io::Result<std::io::PipeReader> {
        use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
        use std::io::Write;
        self.check()?;
        let (reader, mut writer) = std::io::pipe()?;
        // The bounded fixed header fits supported native pipes. Nonblocking
        // writes still refuse rather than waiting if that assumption changes.
        fcntl_setfl(&writer, fcntl_getfl(&writer)? | OFlags::NONBLOCK)?;
        writer.write_all(b"header = \"Authorization: Bearer ")?;
        writer.write_all(&self._value)?;
        writer.write_all(b"\"\n")?;
        drop(writer);
        self.check()?;
        Ok(reader)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        remaining(self.cut)?;
        self.file.check()?;
        remaining(self.cut)
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use serde_json::json;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    const VALUE: &str = "synthetic-mailbox-only";
    fn write(path: &std::path::Path, bytes: &[u8]) {
        fs::write(path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    fn envelope() -> Vec<u8> {
        serde_json::to_vec(&json!({"version":"v1","kind":"api-key","value":VALUE})).unwrap()
    }
    fn setup() -> (Fixture, String) {
        let fixture = Fixture::create("mailbox-credential-tests", "private").unwrap();
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
        write(&fixture.join("credential.json"), &envelope());
        let path = fixture
            .join("credential.json")
            .strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        (fixture, path)
    }
    fn open(path: &str) -> io::Result<HeldMailboxCredential> {
        HeldMailboxCredential::open(path, "v1", b"{}", Instant::now() + Duration::from_secs(5))
    }
    #[test]
    fn actual_private_key_fd_rechecks_original_bytes_name_and_fixed_cut() {
        let (fixture, path) = setup();
        let cut = Instant::now() + Duration::from_secs(5);
        let held = HeldMailboxCredential::open(&path, "v1", b"{}", cut).unwrap();
        held.check().unwrap();
        held.check().unwrap();
        assert_eq!(held.cut, cut);
        let named = fixture.join("credential.json");
        fs::rename(&named, fixture.join("original.json")).unwrap();
        write(&named, &envelope());
        assert!(held.check().is_err());
        println!("mailbox private-key physical witness: actual bounded private held FD/version/schema/repeated bytes/name/fixed cut; same-byte replacement refuses, no original Call/Node/source/transport/paid permission from physical DATA");
    }
    #[test]
    fn private_key_envelope_version_duplicates_types_and_character_bounds_refuse() {
        let (fixture, path) = setup();
        let mut exact = envelope();
        exact.resize(1024, b' ');
        write(&fixture.join("credential.json"), &exact);
        open(&path).unwrap();
        exact.push(b' ');
        write(&fixture.join("credential.json"), &exact);
        assert!(open(&path).is_err());
        write(
            &fixture.join("credential.json"),
            &serde_json::to_vec(&json!(["v1", "api-key", VALUE])).unwrap(),
        );
        assert!(open(&path).is_err(), "credential must be a named object");
        for data in [
            json!({"version":"v2","kind":"api-key","value":VALUE}),
            json!({"version":1,"kind":"api-key","value":VALUE}),
            json!({"version":"v1","kind":"token","value":VALUE}),
            json!({"version":"v1","kind":"api-key","value":"short"}),
            json!({"version":"v1","kind":"api-key","value":"x".repeat(513)}),
            json!({"version":"v1","kind":"api-key","value":"contains:colon"}),
            json!({"version":"v1","kind":"api-key","value":VALUE,"extra":false}),
        ] {
            write(
                &fixture.join("credential.json"),
                &serde_json::to_vec(&data).unwrap(),
            );
            assert!(open(&path).is_err());
        }
        let duplicate = format!(
            "{{\"version\":\"v1\",\"version\":\"v1\",\"kind\":\"api-key\",\"value\":\"{VALUE}\"}}"
        );
        write(&fixture.join("credential.json"), duplicate.as_bytes());
        assert!(open(&path).is_err());
        write(
            &fixture.join("credential.json"),
            &serde_json::to_vec(&json!({"version":"v1","kind":"api-key","value":"x".repeat(512)}))
                .unwrap(),
        );
        open(&path).unwrap();
    }
    #[test]
    fn canonical_reflection_and_expired_or_overlong_cut_refuse_before_use() {
        let (_fixture, path) = setup();
        // Physical canonical-shadow contract only; this creates no original
        // validated request owner. Escaped ASCII cannot hide reflected key data.
        let raw = format!(
            "{{\"text\":\"{}\"}}",
            VALUE
                .bytes()
                .map(|b| format!("\\u{b:04x}"))
                .collect::<String>()
        );
        assert!(!raw
            .as_bytes()
            .windows(VALUE.len())
            .any(|b| b == VALUE.as_bytes()));
        let canonical =
            serde_json::to_vec(&serde_json::from_str::<serde_json::Value>(&raw).unwrap()).unwrap();
        assert!(HeldMailboxCredential::open(
            &path,
            "v1",
            &canonical,
            Instant::now() + Duration::from_secs(5)
        )
        .is_err());
        for cut in [
            Instant::now() - Duration::from_millis(1),
            Instant::now() + Duration::from_secs(46),
        ] {
            let missing = format!("{path}-missing");
            let error = match HeldMailboxCredential::open(&missing, "v1", b"{}", cut) {
                Ok(_) => panic!("invalid cut accepted"),
                Err(error) => error,
            };
            assert_eq!(
                error.to_string(),
                "private mailbox credential lease refused"
            );
        }
        let cut = Instant::now() + Duration::from_millis(100);
        let held = HeldMailboxCredential::open(&path, "v1", b"{}", cut).unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert!(held.check().is_err());
        assert_eq!(held.cut, cut);
    }
    #[test]
    fn private_key_actual_modes_links_fifo_and_mutation_refuse() {
        for fault in 0..6 {
            let (fixture, path) = setup();
            let named = fixture.join("credential.json");
            let held = open(&path).unwrap();
            match fault {
                0 => write(&named, b"changed"),
                1 => {
                    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o755)).unwrap()
                }
                2 => fs::set_permissions(&named, fs::Permissions::from_mode(0o644)).unwrap(),
                3 => fs::hard_link(&named, fixture.join("extra.json")).unwrap(),
                4 => {
                    fs::rename(&named, fixture.join("original.json")).unwrap();
                    symlink("original.json", &named).unwrap();
                }
                _ => {
                    fs::remove_file(&named).unwrap();
                    assert!(std::process::Command::new("mkfifo")
                        .args(["-m", "600"])
                        .arg(&named)
                        .status()
                        .unwrap()
                        .success());
                }
            }
            assert!(held.check().is_err(), "held key fault{fault}");
            assert!(open(&path).is_err(), "new key fault{fault}");
        }
    }
}
