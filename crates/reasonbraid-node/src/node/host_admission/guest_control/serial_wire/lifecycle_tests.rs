use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn serial_lifecycle_wire_matches_python_and_strict_typed_call_decoder() {
    let mut frames = execution_frame("original-scope").unwrap();
    frames.extend(source_consumed_frame("original-scope", 1).unwrap());
    frames.extend(notice_frame("original-scope", 1, GuestCallNoticeKind::Refused).unwrap());
    frames.extend(notice_frame("original-scope", 1, GuestCallNoticeKind::Unknown).unwrap());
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
import harness_serial_control as serial
import harness_guest_call as legacy
import harness_guest_notice as old_notice
from harness_guest_execution_grant import parse_execution_grant as old_execution
import harness_private_store as store
data=sys.stdin.buffer.read(16401)
parts=[]
while data:
 assert len(data)>=4
 size=int.from_bytes(data[:4],'big')
 assert 0<size<=4096 and len(data)>=4+size
 parts.append(data[4:4+size]);data=data[4+size:]
assert len(parts)==4
assert serial.parse_execution_grant(parts[0])=='original-scope'
consumed=serial.parse_source_consumed(parts[1])
assert consumed.scope_id=='original-scope' and consumed.sequence==1
assert serial.parse_notice(parts[2]).disposition=='refused'
assert serial.parse_notice(parts[3]).disposition=='unknown'
for parse,payload in ((old_execution,parts[0]),(old_notice.parse_notice,parts[2])):
 try: parse(payload)
 except store.Refused: pass
 else: raise AssertionError('legacy accepted serial control')
frame=legacy.encode_offer('original-scope',1,'target/private/call-1',128,64,'a'*64)
sys.stdout.buffer.write(serial._offer_frame(frame))
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(&frames);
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
    let (_, policy) = super::tests::inputs();
    let payload = &output.stdout[4..];
    let offer = policy
        .parse_serial_call_offer("original-scope", 1, payload)
        .unwrap();
    assert_eq!(offer.request_bytes(), 128);
    assert!(policy
        .parse_call_offer("original-scope", 1, payload)
        .is_err());
    let original: serde_json::Value = serde_json::from_slice(payload).unwrap();
    let mut legacy = original.clone();
    legacy["protocol"] = 2.into();
    let old = serde_json::to_vec(&legacy).unwrap();
    assert!(policy.parse_call_offer("original-scope", 1, &old).is_ok());
    assert!(policy
        .parse_serial_call_offer("original-scope", 1, &old)
        .is_err());
    for (key, value) in [
        ("protocol", serde_json::json!(true)),
        ("protocol", serde_json::json!(3.0)),
        ("sequence", serde_json::json!(2)),
        ("request_bytes", serde_json::json!(2097153)),
        ("output_tokens", serde_json::json!(2049)),
        ("work", serde_json::json!("../foreign")),
        ("authorized", serde_json::json!(true)),
    ] {
        let mut changed = original.clone();
        changed[key] = value;
        assert!(policy
            .parse_serial_call_offer("original-scope", 1, &serde_json::to_vec(&changed).unwrap())
            .is_err());
    }
    let mut duplicate = payload[..payload.len() - 1].to_vec();
    duplicate.extend_from_slice(b",\"sequence\":1}");
    assert!(policy
        .parse_serial_call_offer("original-scope", 1, &duplicate)
        .is_err());
}

#[test]
fn serial_lifecycle_wire_encoders_bound_labels_without_renewal_or_receipt_fields() {
    for scope in ["", "bad.dot", &"a".repeat(257)] {
        assert!(execution_frame(scope).is_err());
        assert!(source_consumed_frame(scope, 1).is_err());
        assert!(notice_frame(scope, 1, GuestCallNoticeKind::Unknown).is_err());
    }
    for sequence in [0, u64::MAX] {
        assert!(source_consumed_frame("original-scope", sequence).is_err());
        assert!(notice_frame("original-scope", sequence, GuestCallNoticeKind::Refused).is_err());
    }
    let bytes = source_consumed_frame("original-scope", i64::MAX as u64).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes[4..]).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 4);
    assert_eq!(value["kind"], "source_consumed");
}
