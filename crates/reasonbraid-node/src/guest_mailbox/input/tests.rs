use super::*;
use crate::guest_mailbox::{tests::maximum_command, GuestMailboxRun};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::process::{Command, Stdio};

fn framed(row: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(row).unwrap();
    let mut result = (payload.len() as u32).to_be_bytes().to_vec();
    result.extend_from_slice(&payload);
    result
}

#[cfg(test)]
#[test]
fn full_mailbox_input_records_preserve_bytes_and_cross_independent_readers_without_authority() {
    // One complete input exercises producer UTC seconds/millis/micros/nanos
    // together, keeping the full worst-escaped body/reference widths. This
    // calibrates the independent canonical-value reader against actual serde.
    let mut value = serde_json::to_value(maximum_command()).unwrap();
    for pointer in ["/input/created_at", "/root/limits/issued_at"] {
        *value.pointer_mut(pointer).unwrap() = json!("2000-01-01T00:00:00Z");
    }
    value["reservation"]["issued_at"] = json!("2000-01-01T00:00:00.001Z");
    value["reservation"]["expires_at"] = json!("2000-01-01T00:00:00.002001Z");
    for pointer in ["/input/expires_at", "/root/limits/expires_at"] {
        *value.pointer_mut(pointer).unwrap() = json!("2000-01-01T00:00:00.003002001Z");
    }
    let command: reasonbraid_core::MailboxCommandData = serde_json::from_value(value).unwrap();
    let deadline = command.as_parts().reservation.expires_at.into();
    let run = GuestMailboxRun::from_command(&command, deadline).unwrap();
    let mut original = run.encoded_payload().to_vec();
    original.resize(MAX_MAILBOX_RUN_JSON_BYTES, b' ');
    let scope = "s".repeat(256);
    let frames = encode_mailbox_input_frames(&scope, &original).unwrap();
    assert_eq!(MAILBOX_INPUT_MAX_FRAMES, 276);
    assert_eq!(MAILBOX_INPUT_MAX_STREAM_BYTES, 1131600);
    assert_eq!(frames.len(), 276);
    for frame in &frames {
        let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert!(length <= 4096);
        assert_eq!(length, frame.len() - 4);
    }
    let stream = frames.concat();
    assert_eq!(
        decode_mailbox_input_frames(&scope, &stream).unwrap(),
        original
    );
    assert_eq!(
        GuestMailboxRun::from_json_slice(&original, deadline).unwrap(),
        run
    );
    let first: Value = serde_json::from_slice(&frames[0][4..]).unwrap();
    let mut bad = Vec::new();
    for (field, value) in [
        ("protocol", json!(4)),
        ("protocol", json!(true)),
        ("kind", json!("guest_task_input")),
        ("scope_id", json!("private-marker")),
        ("sequence", json!(2)),
        ("sequence", json!(true)),
        ("offset", json!(1)),
        ("total_bytes", json!(0)),
        ("total_bytes", json!(MAX_MAILBOX_RUN_JSON_BYTES + 1)),
        (
            "data_hex",
            json!(&first["data_hex"].as_str().unwrap()[..2999]),
        ),
        ("extra", json!("private-marker")),
    ] {
        let mut row = first.clone();
        row[field] = value;
        let mut candidate = framed(&row);
        candidate.extend_from_slice(&frames[1..].concat());
        bad.push(candidate);
    }
    let mut row = first.clone();
    row["data_hex"] = json!("AA".to_string() + &row["data_hex"].as_str().unwrap()[2..]);
    let mut candidate = framed(&row);
    candidate.extend_from_slice(&frames[1..].concat());
    bad.push(candidate);
    let mut row = first.clone();
    row["data_hex"] = json!("5b".to_string() + &row["data_hex"].as_str().unwrap()[2..]);
    let mut candidate = framed(&row);
    candidate.extend_from_slice(&frames[1..].concat());
    bad.push(candidate);
    let mut payload = b"{\"protocol\":5,".to_vec();
    payload.extend_from_slice(&frames[0][5..]);
    let mut candidate = (payload.len() as u32).to_be_bytes().to_vec();
    candidate.extend_from_slice(&payload);
    candidate.extend_from_slice(&frames[1..].concat());
    bad.push(candidate);
    bad.extend([
        vec![],
        vec![0; 3],
        vec![0; 4],
        vec![0; MAILBOX_INPUT_MAX_STREAM_BYTES + 1],
        stream[..stream.len() - 1].to_vec(),
        frames[1..].concat(),
        frames.iter().rev().cloned().collect::<Vec<_>>().concat(),
        [stream.clone(), frames[0].clone()].concat(),
    ]);
    for candidate in bad {
        let error = decode_mailbox_input_frames(&scope, &candidate).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(!error.to_string().contains("private-marker"));
    }
    for scope in ["", &"s".repeat(257), "bad.scope", "雪"] {
        assert!(encode_mailbox_input_frames(scope, &original).is_err());
        assert!(decode_mailbox_input_frames(scope, &stream).is_err());
    }
    let mut alternate = run.request().payload;
    alternate["command"]["input"]["body"] = json!("small");
    alternate["command"]["input"]["created_at"] = json!("2000-01-01T00:00:00+00:00");
    let alternate = serde_json::to_vec(&alternate).unwrap();
    assert!(GuestMailboxRun::from_json_slice(&alternate, deadline).is_ok());
    assert!(
        encode_mailbox_input_frames(&scope, &alternate).is_err(),
        "records must not silently normalize general serde spellings"
    );
    let mut optional = run.request().payload;
    optional["command"]["input"]["body"] = json!("small");
    optional["command"]["input"]["kind"] = json!("question");
    optional["command"]["root"]["input_depth"] = json!(0);
    optional["command"]["root"]["root_message_id"] =
        optional["command"]["input"]["message_id"].clone();
    optional["command"]["input"]
        .as_object_mut()
        .unwrap()
        .remove("reply_to");
    let optional = serde_json::to_vec(&optional).unwrap();
    assert!(GuestMailboxRun::from_json_slice(&optional, deadline).is_ok());
    assert!(encode_mailbox_input_frames(&scope, &optional).is_err());
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-input-records", "independent-reader")
            .unwrap();
    let path = fixture.join("frames.bin");
    std::fs::write(&path, &stream).unwrap();
    let hash = format!("{:x}", Sha256::digest(&original));
    let output = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-B",
            "-c",
            r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from harness_mailbox_input_wire import MAX_STREAM_BYTES
from test_harness_mailbox_input_wire import cross_input_frames
stream=sys.stdin.buffer.read(MAX_STREAM_BYTES+1)
sys.stdout.buffer.write(cross_input_frames(sys.argv[1],stream,sys.argv[2]))
"#,
            &scope,
            &hash,
        ])
        .stdin(Stdio::from(std::fs::File::open(path).unwrap()))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "independent input control failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        decode_mailbox_input_frames(&scope, &output.stdout).unwrap(),
        original
    );
    println!("mailbox input record witness: complete413136 bytes/276records, each JSON<=4096 plus prefix4; actual Rust->Python exact reconstruction/private held file->Python encoder->Rust reader, alternate JSON bytes unchanged. Wrong scope/legacy family/types/duplicates/order/totals/hex/partial/extra/oversize/invalid complete data refuse; canonical producer values never silently normalized. No socket/Node/startup/VM/source/provider/cut/admission/host/accounting authority");
}
