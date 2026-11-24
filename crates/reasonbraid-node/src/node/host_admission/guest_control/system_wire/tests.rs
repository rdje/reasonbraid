use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};

fn inputs() -> (HostGuestConfig, HostGuestSystemCallPolicy) {
    let mut config = HostGuestConfig::new(
        "target/private/runtime.json",
        "target/private/artifacts",
        12345,
        15000,
    )
    .unwrap();
    config.select_task_input().unwrap();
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
        HostGuestSystemCallPolicy::new("target/private/provider.json", maximum, 10000).unwrap();
    (config, policy)
}

#[test]
fn system_wire_roundtrips_actual_python_without_fixture_policy_or_selector() {
    let (config, policy) = inputs();
    let frame = preparation_frame("original-scope", &config, &policy, 7000).unwrap();
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    // -I ignores PYTHONPYCACHEPREFIX. Preserve the canonical launcher's fresh
    // lookup explicitly; -B suppresses writes but cannot prevent stale reads.
    let prefix = std::env::var_os("PYTHONPYCACHEPREFIX")
        .expect("canonical project_env private Python lookup required");
    let mut cache_argument = std::ffi::OsString::from("pycache_prefix=");
    cache_argument.push(prefix);
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args(["-I", "-B", "-S", "-X"])
        .arg(cache_argument)
        .args([
            "-c",
            r#"
import sys,json
from pathlib import Path
assert sys.pycache_prefix is not None
lookup=Path(sys.pycache_prefix)
lookup.relative_to(Path.cwd())
assert lookup.is_dir() and not any(lookup.iterdir())
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_system_broker_wire as system
import harness_guest_task_wire as task
import harness_serial_broker as serial
import harness_guest_broker as broker
import harness_guest_worker as guest
import harness_private_store as store
data=sys.stdin.buffer.read(4101)
assert int.from_bytes(data[:4],'big')==len(data)-4
value=json.loads(data[4:])
assert set(value['provider'])=={'profile','lifetime_ms','maximum'}
offer=system.parse_offer(data[4:])
assert offer.guest.scope_id=='original-scope' and offer.guest.lifetime_ms==7000
assert offer.provider.lifetime_ms==7000 and offer.provider.maximum.calls==1
assert offer.provider.maximum.request_bytes==2*1024*1024
for parse in (task.parse_offer,serial.parse_offer,broker.parse_offer,guest.parse_offer):
 try:parse(data[4:])
 except store.Refused:pass
 else:raise AssertionError('fixture parser accepted system preparation')
sys.stdout.buffer.write(system.ready_frame(offer.guest.scope_id))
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
    assert_eq!(
        parse_readiness(&output.stdout[4..], "original-scope")
            .unwrap()
            .scope_id(),
        "original-scope"
    );
    for kind in [
        ReadyKind::Guest,
        ReadyKind::Broker,
        ReadyKind::SerialBroker,
        ReadyKind::TaskBroker,
    ] {
        assert!(GuestControlReady::parse(&output.stdout[4..], "original-scope", kind).is_err());
    }
}

#[test]
fn system_wire_refuses_wrong_source_configuration_or_renewed_duration() {
    let (config, policy) = inputs();
    for scope in ["", "foreign.scope", &"s".repeat(257)] {
        assert!(preparation_frame(scope, &config, &policy, 7000).is_err());
    }
    for remaining in [0, 15001, u64::MAX] {
        assert!(preparation_frame("original-scope", &config, &policy, remaining).is_err());
    }
    let ordinary = HostGuestConfig::new("target/runtime", "target/artifacts", 1, 15000).unwrap();
    assert!(preparation_frame("original-scope", &ordinary, &policy, 7000).is_err());
    let mut short = HostGuestConfig::new("target/runtime", "target/artifacts", 1, 1000).unwrap();
    short.select_task_input().unwrap();
    assert!(preparation_frame("original-scope", &short, &policy, 500).is_err());
    for remaining in [1, 15000] {
        let frame = preparation_frame("original-scope", &config, &policy, remaining).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&frame[4..]).unwrap();
        assert_eq!(
            value["provider"]["lifetime_ms"],
            policy.lifetime_ms().min(remaining)
        );
        assert_eq!(value["lifetime_ms"], remaining);
    }
}

#[test]
fn system_wire_readiness_is_closed_typed_and_scope_bound() {
    let ready =
        json!({"protocol":5,"kind":"guest_system_task_broker_ready","scope_id":"original-scope"});
    parse_readiness(&serde_json::to_vec(&ready).unwrap(), "original-scope").unwrap();
    for (key, value) in [
        ("protocol", json!(4)),
        ("protocol", json!(true)),
        ("protocol", json!(5.0)),
        ("kind", json!("guest_task_broker_ready")),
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
    let duplicate = br#"{"protocol":5,"protocol":5,"kind":"guest_system_task_broker_ready","scope_id":"original-scope"}"#;
    for payload in [
        b"".as_slice(),
        b"null",
        b"{}",
        b"\xff",
        duplicate,
        &[b' '; HOST_CONTROL_FRAME_BYTES + 1],
    ] {
        assert!(parse_readiness(payload, "original-scope").is_err());
    }
}
