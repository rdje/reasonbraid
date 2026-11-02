use super::*;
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
fn full_mailbox_answer_and_named_invalid_data_cross_independent_readers_without_completion_proof() {
    let scope = "s".repeat(256);
    let source = i64::MAX as u64;
    let full = "a".to_string() + &"🙂".repeat(16383) + "xxx";
    assert_eq!(full.len(), 65536);
    let answer = GuestMailboxAnswer::from_bytes(full.as_bytes());
    let frames = answer.frames(&scope, source).unwrap();
    let stream = frames.concat();
    assert_eq!(frames.len(), 44);
    assert_eq!(MAILBOX_ANSWER_MAX_FRAMES, 44);
    assert_eq!(MAILBOX_ANSWER_MAX_STREAM_BYTES, 180400);
    for frame in &frames {
        let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert!(length <= 4096);
        assert_eq!(length, frame.len() - 4);
    }
    assert!(
        std::str::from_utf8(&full.as_bytes()[..1500]).is_err(),
        "fixture must split a UTF8 scalar at the first chunk"
    );
    assert_eq!(
        decode_mailbox_answer_frames(&scope, source, &stream).unwrap(),
        answer
    );
    let first: Value = serde_json::from_slice(&frames[0][4..]).unwrap();
    let mut bad = Vec::new();
    for (field, value) in [
        ("protocol", json!(4)),
        ("protocol", json!(true)),
        ("kind", json!("guest_task_answer")),
        ("scope_id", json!("private-marker")),
        ("source_sequence", json!(source - 1)),
        ("source_sequence", json!(true)),
        ("chunk_sequence", json!(2)),
        ("offset", json!(1)),
        ("total_bytes", json!(0)),
        ("total_bytes", json!(65537)),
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
    for prefix in ["AA", "00", "ff"] {
        let mut row = first.clone();
        row["data_hex"] = json!(prefix.to_owned() + &row["data_hex"].as_str().unwrap()[2..]);
        let mut candidate = framed(&row);
        candidate.extend_from_slice(&frames[1..].concat());
        bad.push(candidate);
    }
    let mut duplicate = b"{\"protocol\":5,".to_vec();
    duplicate.extend_from_slice(&frames[0][5..]);
    let mut candidate = (duplicate.len() as u32).to_be_bytes().to_vec();
    candidate.extend_from_slice(&duplicate);
    candidate.extend_from_slice(&frames[1..].concat());
    bad.push(candidate);
    let named = GuestMailboxAnswer::from_bytes(b"")
        .frames(&scope, source)
        .unwrap()
        .concat();
    bad.extend([
        vec![],
        vec![0; 3],
        vec![0; 4],
        vec![0; MAILBOX_ANSWER_MAX_STREAM_BYTES + 1],
        stream[..stream.len() - 1].to_vec(),
        frames[1..].concat(),
        frames.iter().rev().cloned().collect::<Vec<_>>().concat(),
        [stream.clone(), named.clone()].concat(),
        [frames[0].clone(), named.clone()].concat(),
        [named.clone(), named.clone()].concat(),
    ]);
    let mut row: Value = serde_json::from_slice(&named[4..]).unwrap();
    row["reason"] = json!("private-marker");
    bad.push(framed(&row));
    let mut row: Value = serde_json::from_slice(&named[4..]).unwrap();
    row["data_hex"] = json!("");
    bad.push(framed(&row));
    for candidate in bad {
        let error = decode_mailbox_answer_frames(&scope, source, &candidate).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(!error.to_string().contains("private-marker"));
    }
    for (scope, source) in [
        ("", 1),
        ("bad.scope", 1),
        ("雪", 1),
        ("scope", 0),
        ("scope", i64::MAX as u64 + 1),
    ] {
        assert!(answer.frames(scope, source).is_err());
        assert!(decode_mailbox_answer_frames(scope, source, &stream).is_err());
    }
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-answer-records", "independent-reader")
            .unwrap();
    let cases = [
        full.into_bytes(),
        vec![],
        vec![0xff],
        b"a\0b".to_vec(),
        vec![1; 65537],
    ];
    for (index, bytes) in cases.iter().enumerate() {
        let data = GuestMailboxAnswer::from_bytes(bytes);
        let frames = data.frames(&scope, source).unwrap();
        if index > 0 {
            assert_eq!(frames.len(), 1);
            let row: Value = serde_json::from_slice(&frames[0][4..]).unwrap();
            assert!(row.get("data_hex").is_none());
        }
        let expected = match &data {
            GuestMailboxAnswer::Answer(_) => format!("{:x}", Sha256::digest(bytes)),
            GuestMailboxAnswer::Nonpublishable(reason) => serde_json::to_value(reason)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string(),
        };
        let path = fixture.join(format!("answer-{index}.bin"));
        std::fs::write(&path, frames.concat()).unwrap();
        let output = Command::new("python3")
            .current_dir(reasonbraid_core::repository_root().unwrap())
            .args([
                "-B",
                "-c",
                r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from harness_mailbox_answer_wire import MAX_STREAM_BYTES
from test_harness_mailbox_answer_wire import cross_answer_frames
stream=sys.stdin.buffer.read(MAX_STREAM_BYTES+1)
sys.stdout.buffer.write(cross_answer_frames(sys.argv[1],int(sys.argv[2]),stream,sys.argv[3]))
"#,
                &scope,
                &source.to_string(),
                &expected,
            ])
            .stdin(Stdio::from(std::fs::File::open(path).unwrap()))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "independent answer control failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        assert_eq!(
            decode_mailbox_answer_frames(&scope, source, &output.stdout).unwrap(),
            data
        );
    }
    let exact = GuestMailboxAnswer::from_bytes(" \r\n雪\r\n ".as_bytes());
    assert_eq!(
        decode_mailbox_answer_frames(
            &scope,
            source,
            &exact.frames(&scope, source).unwrap().concat()
        )
        .unwrap(),
        exact
    );
    println!("mailbox answer record witness: exact64KiB/44chunks/JSON4096+4/stream180400, split UTF8 valid after complete assembly; actual Rust->independent Python->Rust full answer and four named nonpublishable data cases, invalid raw content omitted. Missing/partial/extra/malformed/invalid complete Answer claims refuse without invented empty/known result. No channel/source/startup/provider/current permission/actual completion/usage/cleanup/accounting proof");
}
