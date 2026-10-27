use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;
use serde_json::{json, Value};

// Published protocol2 message, independent of the Rust wire representation.
const OFFER: &[u8] = br#"{"protocol":2,"kind":"guest_call","scope_id":"original-scope","sequence":1,"work":"target/private/call-0123","request_bytes":128,"output_tokens":64,"request_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}"#;

fn policy(request: u64, output: u64) -> HostGuestCallPolicy {
    HostGuestCallPolicy::new(
        "target/private/provider.json",
        12345,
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

fn notice_in_python(frame: &[u8]) -> Value {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args(["-I", "-B", "-S", "-c", r#"
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_notice import parse_notice
frame=sys.stdin.buffer.read(4101)
assert len(frame)>=4 and int.from_bytes(frame[:4],'big')==len(frame)-4
notice=parse_notice(frame[4:])
print(json.dumps({'scope_id':notice.scope_id,'sequence':notice.sequence,'disposition':notice.disposition}))
"#])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(frame);
    let output = child.wait_with_output().unwrap();
    sent.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn guest_call_offer_matches_host_policy_and_refuses_untrusted_data() {
    let host = policy(128, 64);
    let value = host.parse_call_offer("original-scope", 1, OFFER).unwrap();
    assert_eq!(value.scope_id(), "original-scope");
    assert_eq!(value.sequence(), 1);
    assert_eq!(value.work(), "target/private/call-0123");
    assert_eq!((value.request_bytes(), value.output_tokens()), (128, 64));
    assert_eq!(value.request_sha256(), "0123456789abcdef".repeat(4));
    for (kind, label) in [
        (GuestCallNoticeKind::Refused, "refused"),
        (GuestCallNoticeKind::Unknown, "unknown"),
    ] {
        let frame = value.notice_frame(kind).unwrap();
        let payload = &frame[4..];
        assert_eq!(
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
            payload.len()
        );
        assert_eq!(
            serde_json::from_slice::<Value>(payload).unwrap(),
            json!({
                "protocol":2,"kind":"guest_call_notice","scope_id":"original-scope",
                "sequence":1,"disposition":label,
            })
        );
        assert_eq!(
            notice_in_python(&frame),
            json!({"scope_id":"original-scope","sequence":1,"disposition":label})
        );
    }
    assert_eq!(
        format!("{:?}", value.clone()),
        "GuestCallOffer { private staged-call labels }"
    );
    assert!(host.parse_call_offer("foreign-scope", 1, OFFER).is_err());
    assert!(host.parse_call_offer("original-scope", 2, OFFER).is_err());
    assert!(policy(127, 64)
        .parse_call_offer("original-scope", 1, OFFER)
        .is_err());
    assert!(policy(128, 63)
        .parse_call_offer("original-scope", 1, OFFER)
        .is_err());

    let original: Value = serde_json::from_slice(OFFER).unwrap();
    for (field, bad) in [
        ("protocol", json!(1)),
        ("protocol", json!(true)),
        ("protocol", json!(2.0)),
        ("kind", json!("ready")),
        ("scope_id", json!(null)),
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
    let mut duplicate = OFFER[..OFFER.len() - 1].to_vec();
    duplicate.extend_from_slice(br#", "sequence":1}"#);
    for malformed in [
        b"".to_vec(),
        b"{}".to_vec(),
        b"[]".to_vec(),
        b"null".to_vec(),
        vec![0xff],
        vec![b' '; 4097],
        duplicate,
        [OFFER, b"{}"].concat(),
        String::from_utf8(OFFER.to_vec())
            .unwrap()
            .replace("128", "NaN")
            .into_bytes(),
    ] {
        assert!(host
            .parse_call_offer("original-scope", 1, &malformed)
            .is_err());
    }
    let loose = policy(3 * 1024 * 1024, 4096);
    let mut boundary = original.clone();
    boundary["scope_id"] = json!("a".repeat(256));
    boundary["sequence"] = json!(i64::MAX);
    boundary["request_bytes"] = json!(2 * 1024 * 1024);
    boundary["output_tokens"] = json!(2048);
    let parse = |v: &Value, scope: &str| {
        loose.parse_call_offer(scope, i64::MAX as u64, &serde_json::to_vec(v).unwrap())
    };
    assert!(parse(&boundary, &"a".repeat(256)).is_ok());
    for (field, bad) in [
        ("request_bytes", json!(2 * 1024 * 1024 + 1)),
        ("output_tokens", json!(2049)),
    ] {
        let mut changed = boundary.clone();
        changed[field] = bad;
        assert!(parse(&changed, &"a".repeat(256)).is_err());
    }
    for scope in ["a".repeat(257), "scope.dot".into(), "".into(), "é".into()] {
        boundary["scope_id"] = json!(scope);
        assert!(parse(&boundary, &scope).is_err());
    }
}
