//! Closed serial3 system Call DATA; original channel/slot/call custody is separate.
use std::io;

use super::{parse_call_family, GuestCallOffer};
use crate::HostGuestSystemCallPolicy;

/// Validated system proposal labels only; cloning supplies no original receipt.
/// The shared serial3 wire does not distinguish fixture/system source origin.
/// No fixture notice API, source conversion, Node hold or dispatch grant is exposed.
#[derive(Clone)]
pub struct GuestSystemCallOffer {
    inner: GuestCallOffer,
}

impl std::fmt::Debug for GuestSystemCallOffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemCallOffer { private system call labels }")
    }
}

impl GuestSystemCallOffer {
    pub fn scope_id(&self) -> &str {
        self.inner.scope_id()
    }
    pub fn sequence(&self) -> u64 {
        self.inner.sequence()
    }
    pub fn work(&self) -> &str {
        self.inner.work()
    }
    pub fn request_bytes(&self) -> u64 {
        self.inner.request_bytes()
    }
    pub fn output_tokens(&self) -> u64 {
        self.inner.output_tokens()
    }
    pub fn request_sha256(&self) -> &str {
        self.inner.request_sha256()
    }
}

impl HostGuestSystemCallPolicy {
    /// Decode only bounded closed serial3 payload DATA, without its length prefix.
    /// Expected scope/sequence are comparisons, not original Task/slot/replay proof.
    /// No fixture policy is constructed. This opens nothing, receives no channel
    /// and reserves/grants no source, call, provider or execution authority.
    pub fn parse_call_offer(
        &self,
        expected_scope: &str,
        expected_sequence: u64,
        payload: &[u8],
    ) -> io::Result<GuestSystemCallOffer> {
        parse_call_family(
            self.maximum(),
            expected_scope,
            expected_sequence,
            payload,
            3,
        )
        .map(|inner| GuestSystemCallOffer { inner })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HostBudgetLimits, HostGuestCallPolicy};
    use reasonbraid_core::BudgetDimensions;
    use serde_json::{json, Value};
    use std::process::{Command, Stdio};

    fn policy(request: u64, output: u64) -> HostGuestSystemCallPolicy {
        HostGuestSystemCallPolicy::new(
            "target/private/provider.json",
            HostBudgetLimits::new(
                BudgetDimensions {
                    calls: Some(1),
                    input_tokens: Some(4096),
                    output_tokens: Some(output),
                    wall_clock_seconds: Some(3),
                },
                request,
                16384,
            )
            .unwrap(),
            3000,
        )
        .unwrap()
    }

    fn offer() -> Value {
        json!({"protocol":3,"kind":"guest_call","scope_id":"original-scope",
            "sequence":1,"work":"target/private/call-0123","request_bytes":128,
            "output_tokens":64,"request_sha256":"0123456789abcdef".repeat(4)})
    }

    #[test]
    fn system_call_data_matches_actual_current_python_serial_frame() {
        let prefix = std::env::var_os("PYTHONPYCACHEPREFIX")
            .expect("canonical project_env private Python lookup required");
        let mut cache_argument = std::ffi::OsString::from("pycache_prefix=");
        cache_argument.push(prefix);
        let child = Command::new("python3")
            .current_dir(reasonbraid_core::repository_root().unwrap())
            .args(["-I", "-B", "-S", "-X"])
            .arg(cache_argument)
            .args([
                "-c",
                r#"
import json,sys
from pathlib import Path
assert sys.pycache_prefix is not None
lookup=Path(sys.pycache_prefix)
lookup.relative_to(Path.cwd())
assert lookup.is_dir() and not any(lookup.iterdir())
assert lookup.stat().st_mode & 0o077 == 0
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_serial_control import _offer_frame, parse_offer
# Published internal staged-call DATA. This pure wrapping is also used by the
# system broker; no original Call/input or source owner is manufactured here.
value={'protocol':2,'kind':'guest_call','scope_id':'original-scope','sequence':1,
       'work':'target/private/call-0123','request_bytes':128,'output_tokens':64,
       'request_sha256':'0123456789abcdef'*4}
payload=json.dumps(value,separators=(',',':')).encode()
frame=_offer_frame(len(payload).to_bytes(4,'big')+payload)
assert parse_offer(frame[4:]).sequence==1
sys.stdout.buffer.write(frame)
"#,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let frame = output.stdout;
        assert!(frame.len() > 4);
        assert_eq!(
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
            frame.len() - 4
        );
        let parsed = policy(128, 64)
            .parse_call_offer("original-scope", 1, &frame[4..])
            .unwrap();
        assert_eq!(parsed.scope_id(), "original-scope");
        assert_eq!(parsed.sequence(), 1);
        assert_eq!(parsed.work(), "target/private/call-0123");
        assert_eq!(parsed.request_bytes(), 128);
        assert_eq!(parsed.output_tokens(), 64);
        assert_eq!(parsed.request_sha256(), "0123456789abcdef".repeat(4));
        assert_eq!(
            format!("{:?}", parsed.clone()),
            "GuestSystemCallOffer { private system call labels }"
        );
    }

    #[test]
    fn system_call_data_refuses_wrong_family_labels_types_fields_and_bounds() {
        let host = policy(128, 64);
        let original = offer();
        let bytes = serde_json::to_vec(&original).unwrap();
        assert!(host.parse_call_offer("foreign-scope", 1, &bytes).is_err());
        assert!(host.parse_call_offer("original-scope", 2, &bytes).is_err());
        assert!(policy(127, 64)
            .parse_call_offer("original-scope", 1, &bytes)
            .is_err());
        assert!(policy(128, 63)
            .parse_call_offer("original-scope", 1, &bytes)
            .is_err());
        for scope in [String::new(), "s".repeat(257), "foreign space".to_owned()] {
            let mut changed = original.clone();
            changed["scope_id"] = json!(scope);
            assert!(host
                .parse_call_offer(&scope, 1, &serde_json::to_vec(&changed).unwrap())
                .is_err());
        }
        for sequence in [0, i64::MAX as u64 + 1, u64::MAX] {
            let mut changed = original.clone();
            changed["sequence"] = json!(sequence);
            assert!(host
                .parse_call_offer(
                    "original-scope",
                    sequence,
                    &serde_json::to_vec(&changed).unwrap()
                )
                .is_err());
        }
        let mut boundary = original.clone();
        let scope = "s".repeat(256);
        boundary["scope_id"] = json!(scope);
        boundary["sequence"] = json!(i64::MAX);
        assert!(host
            .parse_call_offer(
                &scope,
                i64::MAX as u64,
                &serde_json::to_vec(&boundary).unwrap()
            )
            .is_ok());
        for (field, bad) in [
            ("protocol", json!(2)),
            ("protocol", json!(5)),
            ("protocol", json!(true)),
            ("protocol", json!(3.0)),
            ("kind", json!("ready")),
            ("scope_id", json!(null)),
            ("scope_id", json!("")),
            ("scope_id", json!("s".repeat(257))),
            ("scope_id", json!("foreign space")),
            ("sequence", json!(0)),
            ("sequence", json!(-1)),
            ("sequence", json!(true)),
            ("sequence", json!(1.0)),
            ("sequence", json!(u64::MAX)),
            ("work", json!("../foreign")),
            ("work", json!("/absolute")),
            ("work", json!("a//b")),
            ("work", json!("a/.git/b")),
            ("work", json!("é")),
            ("request_bytes", json!(0)),
            ("request_bytes", json!(129)),
            ("request_bytes", json!(true)),
            ("output_tokens", json!(0)),
            ("output_tokens", json!(65)),
            ("output_tokens", json!(true)),
            ("request_sha256", json!("A".repeat(64))),
            ("request_sha256", json!("0".repeat(63))),
            ("request_sha256", json!(null)),
            ("endpoint", json!("https://foreign.invalid")),
            ("fd", json!(3)),
            ("port", json!(12345)),
            ("certificate", json!("target/ca.pem")),
            ("profile", json!("target/other-profile")),
            ("usage", json!({"calls":1})),
            ("authorized", json!(true)),
        ] {
            let mut changed = original.clone();
            changed[field] = bad;
            assert!(
                host.parse_call_offer("original-scope", 1, &serde_json::to_vec(&changed).unwrap())
                    .is_err(),
                "{field}"
            );
        }
        for field in original.as_object().unwrap().keys() {
            let mut changed = original.clone();
            changed.as_object_mut().unwrap().remove(field);
            assert!(
                host.parse_call_offer("original-scope", 1, &serde_json::to_vec(&changed).unwrap())
                    .is_err(),
                "missing {field}"
            );
        }
        let mut duplicate = bytes.clone();
        duplicate.pop();
        duplicate.extend_from_slice(b",\"sequence\":1}");
        for invalid in [Vec::new(), b"null".to_vec(), duplicate, vec![b' '; 4097]] {
            assert!(host
                .parse_call_offer("original-scope", 1, &invalid)
                .is_err());
        }
        let wide = policy(4 * 1024 * 1024, 4096);
        for (field, bad) in [
            ("request_bytes", json!(2 * 1024 * 1024 + 1)),
            ("output_tokens", json!(2049)),
        ] {
            let mut changed = original.clone();
            changed[field] = bad;
            assert!(wide
                .parse_call_offer("original-scope", 1, &serde_json::to_vec(&changed).unwrap())
                .is_err());
        }
    }

    #[test]
    fn system_call_shared_validation_preserves_fixture_two_and_serial_three() {
        let system = policy(128, 64);
        let fixture =
            HostGuestCallPolicy::new(system.provider_profile(), 12345, system.maximum(), 3000)
                .unwrap();
        let wire3 = serde_json::to_vec(&offer()).unwrap();
        let mut old = offer();
        old["protocol"] = json!(2);
        let wire2 = serde_json::to_vec(&old).unwrap();
        assert!(fixture
            .parse_call_offer("original-scope", 1, &wire2)
            .is_ok());
        assert!(fixture
            .parse_call_offer("original-scope", 1, &wire3)
            .is_err());
        assert!(fixture
            .parse_serial_call_offer("original-scope", 1, &wire3)
            .is_ok());
        assert!(fixture
            .parse_serial_call_offer("original-scope", 1, &wire2)
            .is_err());
        assert!(system.parse_call_offer("original-scope", 1, &wire3).is_ok());
        assert!(system
            .parse_call_offer("original-scope", 1, &wire2)
            .is_err());
        // Wire3 labels are deliberately shared, not evidence of source origin.
        let mut excess = old;
        excess["request_bytes"] = json!(129);
        assert!(fixture
            .parse_call_offer("original-scope", 1, &serde_json::to_vec(&excess).unwrap())
            .is_err());
    }
}
