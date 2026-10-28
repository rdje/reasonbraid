use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};

pub(super) fn inputs() -> (HostGuestConfig, HostGuestCallPolicy) {
    let config = HostGuestConfig::new(
        "target/private/runtime.json",
        "target/private/assets",
        12345,
        15000,
    )
    .unwrap();
    let maximum = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(4096),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(10),
        },
        2 * 1024 * 1024,
        16384,
    )
    .unwrap();
    let policy =
        HostGuestCallPolicy::new("target/private/provider.json", 23456, maximum, 10000).unwrap();
    (config, policy)
}

#[test]
fn serial_wire_actual_python_preparation_and_ready_match_without_legacy_fallback() {
    let (config, policy) = inputs();
    let frame = preparation_frame(
        "original-scope",
        &config,
        &policy,
        "target/private/certificate.pem",
        7000,
    )
    .unwrap();
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-I",
            "-B",
            "-S",
            "-c",
            r#"
import sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_serial_broker as serial
import harness_guest_broker as legacy
import harness_guest_worker as guest
import harness_private_store as store
data=sys.stdin.buffer.read(4101)
assert int.from_bytes(data[:4],'big')==len(data)-4
offer=serial.parse_offer(data[4:])
assert offer.guest.scope_id=='original-scope' and offer.guest.lifetime_ms==7000
assert offer.provider.lifetime_ms==7000 and offer.provider.maximum.calls==1
assert offer.provider.maximum.request_bytes==2*1024*1024
for parse in (legacy.parse_offer,guest.parse_offer):
 try: parse(data[4:])
 except store.Refused: pass
 else: raise AssertionError('legacy accepted serial preparation')
sys.stdout.buffer.write(serial.ready_frame(offer.guest.scope_id))
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(&frame);
    let output = child.wait_with_output().unwrap();
    sent.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        u32::from_be_bytes(output.stdout[..4].try_into().unwrap()) as usize,
        output.stdout.len() - 4
    );
    let parsed = parse_readiness(&output.stdout[4..], "original-scope").unwrap();
    assert_eq!(parsed.scope_id(), "original-scope");
    assert!(!format!("{parsed:?}").contains("original-scope"));
    for kind in [
        super::super::frame::ReadyKind::Guest,
        super::super::frame::ReadyKind::Broker,
    ] {
        assert!(super::super::frame::GuestControlReady::parse(
            &output.stdout[4..],
            "original-scope",
            kind
        )
        .is_err());
    }
}

#[test]
fn serial_wire_refuses_foreign_families_selectors_extents_and_renewal_data() {
    let ready =
        json!({"protocol":3,"kind":"guest_serial_broker_ready","scope_id":"original-scope"});
    for (key, value) in [
        ("protocol", json!(2)),
        ("protocol", json!(true)),
        ("protocol", json!(3.0)),
        ("kind", json!("guest_broker_ready")),
        ("scope_id", json!("foreign")),
        ("scope_id", json!(false)),
        ("authorized", json!(true)),
        ("capacity", json!(8)),
    ] {
        let mut changed = ready.clone();
        changed[key] = value;
        assert!(parse_readiness(&serde_json::to_vec(&changed).unwrap(), "original-scope").is_err());
    }
    for key in ["protocol", "kind", "scope_id"] {
        let mut changed = ready.clone();
        changed.as_object_mut().unwrap().remove(key);
        assert!(parse_readiness(&serde_json::to_vec(&changed).unwrap(), "original-scope").is_err());
    }
    for payload in [b"".as_slice(), b"null", b"{}", b"\xff", b"{\"protocol\":3,\"protocol\":3,\"kind\":\"guest_serial_broker_ready\",\"scope_id\":\"original-scope\"}", &[b' ';4097]] {
        assert!(parse_readiness(payload, "original-scope").is_err());
    }
    let (config, policy) = inputs();
    for scope in ["", "bad.dot", &"a".repeat(257)] {
        assert!(preparation_frame(
            scope,
            &config,
            &policy,
            "target/private/certificate.pem",
            7000
        )
        .is_err());
    }
    for certificate in ["/absolute", "../foreign", "target/private/provider.json"] {
        assert!(preparation_frame("original-scope", &config, &policy, certificate, 7000).is_err());
    }
    for remaining in [0, 15001, u64::MAX] {
        assert!(preparation_frame(
            "original-scope",
            &config,
            &policy,
            "target/private/certificate.pem",
            remaining
        )
        .is_err());
    }
}
