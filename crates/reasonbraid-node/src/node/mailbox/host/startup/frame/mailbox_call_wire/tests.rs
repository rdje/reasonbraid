use super::*;
use reasonbraid_core::fixture::Fixture;
use serde_json::json;
use std::process::{Command, Stdio};

pub(in crate::node::mailbox::host::startup::frame) async fn assert_original_call_wire(
    startup: &PreparedMailboxHostStartup,
    fixture: &Fixture,
    writer: &sqlx::SqlitePool,
) {
    let cut = startup.monotonic_deadline();
    let scope = &startup.host.context.scope;
    let input_sha = format!(
        "{:x}",
        Sha256::digest(startup.host.context.run.encoded_payload())
    );
    let value = json!({"protocol":5,"kind":"guest_mailbox_call","scope_id":scope,
        "sequence":1,"work":"target/private-mailbox/call-1","request_bytes":123,
        "output_tokens":1,"request_sha256":"a".repeat(64),"input_sha256":input_sha});
    let raw = serde_json::to_vec(&value).unwrap();
    let path = fixture.join("call-wire.json");
    std::fs::write(&path, &raw).unwrap();
    let output = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-B",
            "-c",
            r#"
import sys
sys.path.insert(0,'scripts')
from harness_mailbox_call_wire import MAX_FRAME_BYTES, call_frame, parse_call
from harness_inference_broker import strict_json
raw=sys.stdin.buffer.read(MAX_FRAME_BYTES+1)
parse_call(raw)
sys.stdout.buffer.write(call_frame(strict_json(raw)))
"#,
        ])
        .stdin(Stdio::from(std::fs::File::open(path).unwrap()))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "independent Call DATA codec: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        u32::from_be_bytes(output.stdout[..4].try_into().unwrap()) as usize,
        output.stdout.len() - 4
    );
    let data = startup
        .parse_call_offer(1, &output.stdout[4..])
        .await
        .unwrap();
    assert_eq!(data.scope_id(), scope);
    assert_eq!(data.sequence(), 1);
    assert_eq!(data.work(), value["work"].as_str().unwrap());
    assert_eq!(data.request_bytes(), 123);
    assert_eq!(data.output_tokens(), 1);
    assert_eq!(data.request_sha256(), "a".repeat(64));
    assert_eq!(data.input_sha256(), input_sha);
    assert!(!format!("{data:?}").contains("target/"));
    let mut maximum = raw.clone();
    maximum.resize(HOST_CONTROL_FRAME_BYTES, b' ');
    startup.parse_call_offer(1, &maximum).await.unwrap();
    for (field, bad) in [
        ("protocol", json!(3)),
        ("protocol", json!(true)),
        ("protocol", json!(5.0)),
        ("kind", json!("guest_call")),
        ("kind", json!("guest_mailbox_ready")),
        ("scope_id", json!("foreign_scope")),
        ("sequence", json!(0)),
        ("sequence", json!(2)),
        ("request_bytes", json!(0)),
        ("request_bytes", json!(2 * 1024 * 1024 + 1)),
        ("output_tokens", json!(0)),
        ("output_tokens", json!(11)),
        ("output_tokens", json!(2049)),
        ("request_sha256", json!("A".repeat(64))),
        ("request_sha256", json!("a".repeat(63))),
        ("input_sha256", json!("b".repeat(64))),
        ("work", json!("../foreign")),
        ("work", json!("target/.git/x")),
        ("credential", json!("private-marker")),
    ] {
        let mut changed = value.clone();
        changed[field] = bad;
        assert!(
            matches!(
                startup
                    .parse_call_offer(1, &serde_json::to_vec(&changed).unwrap())
                    .await,
                Err(MailboxHostError::StartupData)
            ),
            "{field}"
        );
    }
    for field in value.as_object().unwrap().keys() {
        let mut changed = value.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert!(
            matches!(
                startup
                    .parse_call_offer(1, &serde_json::to_vec(&changed).unwrap())
                    .await,
                Err(MailboxHostError::StartupData)
            ),
            "missing {field}"
        );
    }
    for field in ["sequence", "request_bytes", "output_tokens"] {
        for bad in [json!(true), json!(1.0), json!("1"), json!(null)] {
            let mut changed = value.clone();
            changed[field] = bad;
            assert!(startup
                .parse_call_offer(1, &serde_json::to_vec(&changed).unwrap())
                .await
                .is_err());
        }
    }
    let text = String::from_utf8(raw.clone()).unwrap();
    for bad in [
        text.replace("\"protocol\":5", "\"protocol\":5,\"protocol\":5")
            .into_bytes(),
        text.replace("\"protocol\":5", "\"protocol\":5,\"\\u0070rotocol\":5")
            .into_bytes(),
        text.replace("\"sequence\":1", "\"sequence\":NaN")
            .into_bytes(),
        vec![0xff],
        Vec::new(),
        vec![b' '; HOST_CONTROL_FRAME_BYTES + 1],
    ] {
        assert!(startup.parse_call_offer(1, &bad).await.is_err());
    }
    for sequence in [0, 2, 9, u64::MAX] {
        assert!(startup.parse_call_offer(sequence, &raw).await.is_err());
    }
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(startup.parse_call_offer(1, &raw));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    block.rollback().await.unwrap();
    startup.parse_call_offer(1, &raw).await.unwrap();
    assert_eq!(startup.monotonic_deadline(), cut);
    println!("mailbox Call DATA witness: actual original-bound Rust labels -> independent Python closed codec -> original Rust scope/full input SHA/call/output caps; legacy/foreign/changed-input/types/duplicate/path/extent refusals and canceled current SQL check pass with unchanged first cut. Repeated parses claim no native receive/file/source/credential/VM/provider/paid/accounting authority");
}
