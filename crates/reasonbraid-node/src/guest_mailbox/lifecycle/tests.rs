use crate::{
    decode_mailbox_lifecycle_frame, GuestMailboxLifecycleData, MailboxVmCaptureData,
    MailboxVmOutcomeData, MailboxVmThreadData, MAILBOX_LIFECYCLE_MAX_FRAME_BYTES,
    MAILBOX_LIFECYCLE_MAX_STREAM_BYTES,
};
use serde_json::{json, Value};
use std::io::{self, Write};
use std::process::{Command, Stdio};

fn sample(scope: &str) -> GuestMailboxLifecycleData {
    GuestMailboxLifecycleData {
        scope_id: scope.to_owned(),
        source_sequence: Some(1),
        vm_thread: MailboxVmThreadData::Joined,
        call_flow_completed: true,
        answer_published: true,
        failure_observed: false,
        work_stopped: false,
        capture: Some(MailboxVmCaptureData {
            child_exit: 0,
            outcome: MailboxVmOutcomeData::Completed,
            direct_child_reaped: true,
            group_signals_confirmed: true,
            output_complete: true,
            final_cpu_observed: true,
            input_and_boot_reverified: true,
        }),
    }
}
fn framed(row: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(row).unwrap();
    let mut result = (payload.len() as u32).to_be_bytes().to_vec();
    result.extend_from_slice(&payload);
    result
}
fn refusal(scope: &str, stream: &[u8]) {
    let error = decode_mailbox_lifecycle_frame(scope, stream).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(error.to_string(), "bounded mailbox lifecycle data refused");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn guest_mailbox_lifecycle_closed_records_preserve_independent_asof_observations() {
    let scope = "s".repeat(256);
    let mut cases = vec![sample(&scope)];
    let mut later_fault = sample(&scope);
    later_fault.failure_observed = true;
    later_fault.work_stopped = true;
    cases.push(later_fault);
    for state in [
        MailboxVmThreadData::NotCreated,
        MailboxVmThreadData::NotAttempted,
        MailboxVmThreadData::Joined,
    ] {
        let mut data = sample(&scope);
        data.source_sequence = None;
        data.vm_thread = state;
        data.call_flow_completed = false;
        data.answer_published = false;
        data.capture = None;
        data.failure_observed = true;
        data.work_stopped = true;
        cases.push(data);
    }
    for outcome in [
        MailboxVmOutcomeData::Completed,
        MailboxVmOutcomeData::ChildFailed,
        MailboxVmOutcomeData::Cancelled,
        MailboxVmOutcomeData::Deadline,
        MailboxVmOutcomeData::CpuGuard,
        MailboxVmOutcomeData::FootprintGuard,
        MailboxVmOutcomeData::OutputLimit,
        MailboxVmOutcomeData::OutputIoUnknown,
        MailboxVmOutcomeData::ObservationUnknown,
        MailboxVmOutcomeData::Interrupted,
        MailboxVmOutcomeData::CleanupUnknown,
        MailboxVmOutcomeData::InputOrOutputIdentityUnknown,
    ] {
        let mut data = sample(&scope);
        data.answer_published = false;
        let capture = data.capture.as_mut().unwrap();
        capture.outcome = outcome;
        capture.child_exit = -9;
        capture.output_complete = false;
        capture.final_cpu_observed = false;
        capture.input_and_boot_reverified = false;
        cases.push(data);
    }
    for child_exit in [i32::MIN, i32::MAX] {
        let mut data = sample(&scope);
        data.answer_published = false;
        data.source_sequence = Some(8);
        data.capture.as_mut().unwrap().child_exit = child_exit;
        cases.push(data);
    }
    let mut stream = Vec::new();
    for data in &cases {
        let frame = data.frame().unwrap();
        assert!(frame.len() <= MAILBOX_LIFECYCLE_MAX_STREAM_BYTES);
        assert_eq!(
            decode_mailbox_lifecycle_frame(&scope, &frame).unwrap(),
            *data
        );
        stream.extend_from_slice(&frame);
    }
    // Independent Python reader + canonical re-encoder, with its own fresh
    // project-local empty lookup. Consume actual child output/status before any
    // assertion about pipe writes; no temporary fixture or detached process.
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-B",
            "scripts/project_env.py",
            "python3",
            "-B",
            "-c",
            r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from harness_mailbox_lifecycle_wire import MAX_STREAM_BYTES
from test_harness_mailbox_lifecycle_wire import cross_lifecycle_frames
stream=sys.stdin.buffer.read(32*MAX_STREAM_BYTES+1)
assert len(stream)<=32*MAX_STREAM_BYTES
sys.stdout.buffer.write(cross_lifecycle_frames(sys.argv[1],stream))
"#,
            &scope,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let written = child.stdin.take().unwrap().write_all(&stream);
    let output = child.wait_with_output().unwrap();
    written.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, stream);
    println!("lifecycle DATA witness:19 bounded Rust/Python byte-interchange cases,3 thread states/12 monitor outcomes; full prior answer coexists with later failure/stop, required nulls and partial captures retained. No native original publisher/receiver/join/runtime/accounting proof");
}

#[test]
fn guest_mailbox_lifecycle_refuses_open_fields_wrong_types_missing_nulls_and_impossible_claims() {
    let good = sample("scope").frame().unwrap();
    let original: Value = serde_json::from_slice(&good[4..]).unwrap();
    let mut rows = Vec::new();
    for field in original.as_object().unwrap().keys() {
        let mut row = original.clone();
        row.as_object_mut().unwrap().remove(field);
        rows.push(row);
    }
    for (field, value) in [
        ("protocol", json!(true)),
        ("protocol", json!(5.0)),
        ("protocol", json!(4)),
        ("kind", json!({"guest_mailbox_lifecycle":null})),
        ("kind", json!("guest_task_lifecycle")),
        ("scope_id", json!("")),
        ("scope_id", json!("s".repeat(257))),
        ("scope_id", json!("雪")),
        ("scope_id", json!("scope\n")),
        ("source_sequence", json!(true)),
        ("source_sequence", json!(0)),
        ("source_sequence", json!(9)),
        ("source_sequence", json!(1.0)),
        ("source_sequence", Value::Null),
        ("vm_thread", json!({"joined":null})),
        ("vm_thread", json!("unknown")),
        ("vm_thread", json!("not_attempted")),
        ("capture", Value::Null),
        ("call_flow_completed", json!(false)),
        ("extra", json!("private_marker")),
    ] {
        let mut row = original.clone();
        row[field] = value;
        rows.push(row);
    }
    for field in [
        "call_flow_completed",
        "answer_published",
        "failure_observed",
        "work_stopped",
    ] {
        for value in [json!(0), json!(1), Value::Null, json!("true")] {
            let mut row = original.clone();
            row[field] = value;
            rows.push(row);
        }
    }
    for field in original["capture"].as_object().unwrap().keys() {
        let mut row = original.clone();
        row["capture"].as_object_mut().unwrap().remove(field);
        rows.push(row);
    }
    for (field, value) in [
        ("child_exit", json!(true)),
        ("child_exit", json!(0.0)),
        ("child_exit", json!(2147483648_i64)),
        ("child_exit", json!(-2147483649_i64)),
        ("child_exit", json!(1)),
        ("outcome", json!({"completed":null})),
        ("outcome", json!("private_marker")),
        ("outcome", json!("child_failed")),
        ("extra", json!("private_marker")),
    ] {
        let mut row = original.clone();
        row["capture"][field] = value;
        rows.push(row);
    }
    for field in [
        "direct_child_reaped",
        "group_signals_confirmed",
        "output_complete",
        "final_cpu_observed",
        "input_and_boot_reverified",
    ] {
        for value in [json!(false), json!(1), Value::Null] {
            let mut row = original.clone();
            row["capture"][field] = value;
            rows.push(row);
        }
    }
    for row in &rows {
        refusal("scope", &framed(row));
    }
    let mut empty = sample("scope");
    empty.source_sequence = None;
    empty.capture = None;
    empty.vm_thread = MailboxVmThreadData::NotCreated;
    empty.call_flow_completed = false;
    empty.answer_published = false;
    let value: Value = serde_json::from_slice(&empty.frame().unwrap()[4..]).unwrap();
    for field in ["source_sequence", "capture"] {
        let mut row = value.clone();
        row.as_object_mut().unwrap().remove(field);
        refusal("scope", &framed(&row));
    }
    let too_long = "s".repeat(257);
    for value in ["", too_long.as_str(), "scope\n", "雪"] {
        let mut data = sample(value);
        assert!(data.frame().is_err());
        data.scope_id = "scope".to_owned();
        data.source_sequence = Some(9);
        assert!(data.frame().is_err());
    }
    let mut data = sample("private_marker");
    assert!(!format!("{data:?}").contains("private_marker"));
    data.capture.as_mut().unwrap().direct_child_reaped = false;
    assert!(data.frame().is_err());
    for literal in ["not_created", "not_attempted", "joined"] {
        assert!(serde_json::from_value::<MailboxVmThreadData>(json!({literal:null})).is_err());
    }
}

#[test]
fn guest_mailbox_lifecycle_accepts_exact_bound_and_refuses_incomplete_or_duplicate_frames() {
    assert_eq!(MAILBOX_LIFECYCLE_MAX_FRAME_BYTES, 1024);
    assert_eq!(MAILBOX_LIFECYCLE_MAX_STREAM_BYTES, 1028);
    let good = sample("scope").frame().unwrap();
    let payload = &good[4..];
    let mut duplicate = b"{\"protocol\":5,".to_vec();
    duplicate.extend_from_slice(&payload[1..]);
    let text = std::str::from_utf8(payload).unwrap();
    let nested = text
        .replace("\"child_exit\":0", "\"child_exit\":0,\"child_exit\":0")
        .into_bytes();
    let nonfinite = text
        .replace("\"child_exit\":0", "\"child_exit\":NaN")
        .into_bytes();
    let mut bad = vec![
        vec![],
        vec![0; 3],
        vec![0; 4],
        good[..good.len() - 1].to_vec(),
        [good.clone(), b"x".to_vec()].concat(),
        [good.clone(), good.clone()].concat(),
        vec![255; 4],
        [1025_u32.to_be_bytes().to_vec(), vec![b' '; 1025]].concat(),
    ];
    for raw in [duplicate, nested, nonfinite, vec![255], b"{".to_vec()] {
        bad.push([(raw.len() as u32).to_be_bytes().to_vec(), raw].concat());
    }
    for stream in bad {
        refusal("scope", &stream);
    }
    let mut padded = payload.to_vec();
    padded.resize(1024, b' ');
    refusal(
        "scope",
        &[1025_u32.to_be_bytes().to_vec(), padded.clone(), vec![b' ']].concat(),
    );
    let padded = [1024_u32.to_be_bytes().to_vec(), padded].concat();
    assert_eq!(
        decode_mailbox_lifecycle_frame("scope", &padded).unwrap(),
        sample("scope")
    );
    for scope in ["other", "", "scope\n", "雪"] {
        refusal(scope, &good);
    }
}
