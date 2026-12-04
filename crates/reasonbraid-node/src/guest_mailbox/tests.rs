use super::*;
use crate::test_time::{
    earliest_date, latest_ordinary_date, EARLIEST_SQLITE_DATE, LATEST_SQLITE_DATE,
};
use serde_json::{json, Value};

pub(super) fn maximum_command() -> MailboxCommandData {
    let last = latest_ordinary_date();
    let message_issue = last
        .checked_sub_duration(std::time::Duration::from_nanos(3))
        .unwrap();
    let reservation_issue = last
        .checked_sub_duration(std::time::Duration::from_nanos(2))
        .unwrap();
    let reservation_expiry = last
        .checked_sub_duration(std::time::Duration::from_nanos(1))
        .unwrap();
    serde_json::from_value(json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{"tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff","message_id":"\u{1}".repeat(1024),
            "sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe","recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"reply","body":"\u{1}".repeat(65536),"reply_to":"\u{3}".repeat(1024),
            "created_at":message_issue,"expires_at":last},
        "root":{"root_message_id":"\u{2}".repeat(1024),"input_depth":u32::MAX-1,
            "limits":{"per_attempt":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "max_reply_depth":u32::MAX,"max_concurrent":u32::MAX,"issued_at":message_issue,"expires_at":last}},
        "reservation":{"reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "held":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "issued_at":reservation_issue,"expires_at":reservation_expiry},
        "policy_version":u64::MAX,"authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff","lease_epoch":i64::MAX
    })).unwrap()
}

#[test]
fn full_mailbox_run_and_answer_bounds_preserve_data_and_refuse_selectors_without_authority() {
    assert_eq!(reasonbraid_adapter::SDK_VERSION, "2");
    let command = maximum_command();
    let deadline = command.as_parts().reservation.expires_at;
    let run = GuestMailboxRun::from_command(&command, deadline).unwrap();
    let command_len = serde_json::to_vec(&command).unwrap().len();
    assert_eq!(command_len + 10, MAX_MAILBOX_COMMAND_JSON_BYTES);
    // Independently serialized full command witnesses the entire new envelope.
    assert_eq!(run.encoded_payload().len() - command_len, PREFIX.len() + 1);
    assert_eq!(run.encoded_payload().len() + 10, MAX_MAILBOX_RUN_JSON_BYTES);
    assert!(run.encoded_payload().starts_with(PREFIX));
    assert_eq!(
        GuestMailboxRun::from_json_slice(run.encoded_payload(), deadline).unwrap(),
        run
    );
    let mut padded = run.encoded_payload().to_vec();
    padded.resize(MAX_MAILBOX_RUN_JSON_BYTES, b' ');
    assert_eq!(
        GuestMailboxRun::from_json_slice(&padded, deadline).unwrap(),
        run
    );
    padded.push(0xff);
    assert_eq!(
        GuestMailboxRun::from_json_slice(&padded, deadline),
        Err(GuestMailboxDataError::TooLarge {
            maximum: MAX_MAILBOX_RUN_JSON_BYTES
        })
    );
    let request = run.request();
    assert!(request.budget_hint.is_none());
    assert_eq!(request.deadline, Some(deadline));
    assert_eq!(GuestMailboxRun::try_from(&request).unwrap(), run);
    assert_eq!(
        request.payload["command"]["input"]["body"]
            .as_str()
            .unwrap()
            .len(),
        65536
    );
    assert_eq!(request.payload["profile"], GUEST_MAILBOX_PROFILE);
    assert!(run.matches_command_data(&command));
    for deadline in [
        command.as_parts().reservation.issued_at,
        latest_ordinary_date(),
    ] {
        assert_eq!(
            GuestMailboxRun::from_command(&command, deadline),
            Err(GuestMailboxDataError::InvalidDeadline)
        );
    }
    let mut missing = request.clone();
    missing.deadline = None;
    assert_eq!(
        GuestMailboxRun::try_from(&missing),
        Err(GuestMailboxDataError::InvalidDeadline)
    );
    missing = request.clone();
    missing.budget_hint = Some(json!({"calls":0}));
    assert_eq!(
        GuestMailboxRun::try_from(&missing),
        Err(GuestMailboxDataError::InvalidData)
    );
    for field in [
        "runtime_profile",
        "provider",
        "credential",
        "work",
        "usage",
        "private-invalid-marker",
    ] {
        // A small ordinary envelope makes selector refusal independent of cap.
        let mut value = request.payload.clone();
        value["command"]["input"]["body"] = json!("small");
        value[field] = json!("private-invalid-marker");
        let error =
            GuestMailboxRun::from_json_slice(&serde_json::to_vec(&value).unwrap(), deadline)
                .unwrap_err();
        assert_eq!(error, GuestMailboxDataError::InvalidData);
        assert!(!format!("{error:?} {error}").contains("private-invalid-marker"));
        assert!(std::error::Error::source(&error).is_none());
    }
    for (field, values) in [
        ("kind", vec![json!("guest_task"), Value::Null]),
        (
            "profile",
            vec![json!(crate::GUEST_TASK_PROFILE), Value::Null],
        ),
        ("version", vec![json!(2), json!(1.0), json!(true)]),
    ] {
        for value in values {
            let mut altered = request.clone();
            altered.payload[field] = value;
            assert_eq!(
                GuestMailboxRun::try_from(&altered),
                Err(GuestMailboxDataError::InvalidData)
            );
        }
    }
    for field in ["kind", "profile", "version", "command"] {
        let mut altered = request.clone();
        altered.payload.as_object_mut().unwrap().remove(field);
        assert_eq!(
            GuestMailboxRun::try_from(&altered),
            Err(GuestMailboxDataError::InvalidData)
        );
    }
    let mut oversized = request.clone();
    oversized.payload = json!({"arbitrary":"x".repeat(MAX_MAILBOX_RUN_JSON_BYTES+1)});
    assert_eq!(
        GuestMailboxRun::try_from(&oversized),
        Err(GuestMailboxDataError::TooLarge {
            maximum: MAX_MAILBOX_RUN_JSON_BYTES
        }),
        "SDK Value encoded cap precedes clone/closed-schema decoding"
    );
    let mut nested = json!(null);
    for _ in 0..256 {
        nested = Value::Array(vec![nested]);
    }
    let mut deep = request.clone();
    deep.payload = nested;
    assert_eq!(
        GuestMailboxRun::try_from(&deep),
        Err(GuestMailboxDataError::InvalidData)
    );
    // A flat invalid value exceeds the independent traversal bound without an
    // input-width-sized traversal stack or recursive serialization.
    let mut wide = request.clone();
    wide.payload = Value::Array(vec![Value::Null; MAX_MAILBOX_RUN_JSON_BYTES + 1]);
    assert_eq!(
        GuestMailboxRun::try_from(&wide),
        Err(GuestMailboxDataError::TooLarge {
            maximum: MAX_MAILBOX_RUN_JSON_BYTES
        })
    );
    let mut small = request.payload.clone();
    small["command"]["input"]["body"] = json!("small");
    let small = serde_json::to_vec(&small).unwrap();
    let duplicate = small.strip_suffix(b"}").unwrap();
    let mut duplicate = duplicate.to_vec();
    duplicate.extend_from_slice(b",\"version\":1}");
    assert_eq!(
        GuestMailboxRun::from_json_slice(&duplicate, deadline),
        Err(GuestMailboxDataError::InvalidData)
    );
    let mut exact = request.payload.clone();
    let text = "雪\r\nkeep $(untrusted) literal \"quoted\"\\end";
    exact["command"]["input"]["body"] = json!(text);
    // Structurally valid expired DATA is preserved, never renewed by parsing.
    for pointer in [
        "/command/input/created_at",
        "/command/root/limits/issued_at",
        "/command/reservation/issued_at",
    ] {
        *exact.pointer_mut(pointer).unwrap() = json!("2000-01-01T00:00:00Z");
    }
    for pointer in [
        "/command/input/expires_at",
        "/command/root/limits/expires_at",
        "/command/reservation/expires_at",
    ] {
        *exact.pointer_mut(pointer).unwrap() = json!("2000-01-01T00:01:00Z");
    }
    let old_cut = "2000-01-01T00:00:30Z".parse().unwrap();
    let exact =
        GuestMailboxRun::from_json_slice(&serde_json::to_vec(&exact).unwrap(), old_cut).unwrap();
    assert_eq!(
        exact.command().as_parts().input.as_parts().body.as_str(),
        text
    );
    assert_eq!(exact.deadline(), old_cut);
    assert!(!exact.matches_command_data(&command));
    assert!(!format!("{exact:?}").contains(text));
    for body in ["🙂".repeat(16384), "\u{1}".repeat(65536), text.into()] {
        let answer = GuestMailboxAnswer::from_bytes(body.as_bytes());
        assert!(!format!("{answer:?}").contains(&body));
        let MailboxOutcome::Answer { body: decoded } = answer.into_outcome() else {
            panic!("full valid answer must survive")
        };
        assert_eq!(decoded.as_str(), body);
    }
    for (bytes, reason) in [
        (vec![], MailboxNonpublishableReason::Empty),
        (vec![0xff], MailboxNonpublishableReason::InvalidUtf8),
        (b"a\0b".to_vec(), MailboxNonpublishableReason::ContainsNul),
        (vec![0xff; 65537], MailboxNonpublishableReason::TooLarge),
    ] {
        assert_eq!(
            GuestMailboxAnswer::from_bytes(&bytes).into_outcome(),
            MailboxOutcome::Nonpublishable { reason }
        );
    }
    println!("mailbox run DATA witness: command={} fixed-envelope={} full-run-allowance={} actual-max-reply={} (10-byte conservative gap); full64KiB escaped input/references and answers, exact Unicode/CRLF/expired cut, strict selector/version/deadline/duplicate refusal and raw/SDK preclone caps; named empty/large/NUL/invalid UTF8 output. No runtime/adapter/profile capacity/current admission/owner/provider/completion/usage/accounting proof",MAX_MAILBOX_COMMAND_JSON_BYTES,PREFIX.len()+1,MAX_MAILBOX_RUN_JSON_BYTES,run.encoded_payload().len());
}

// Actual Rust serializer -> independent Python reader -> actual private held file.
// This starts no guest/profile/provider; the only child is the bounded data control.
#[cfg(test)]
#[test]
fn original_rust_mailbox_bytes_cross_independent_python_reader_and_private_file() {
    use std::process::{Command, Stdio};
    let root = reasonbraid_core::repository_root().unwrap();
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-guest-input", "rust-to-python")
            .unwrap();
    assert_eq!(earliest_date().to_rfc3339(), EARLIEST_SQLITE_DATE);
    assert_eq!(latest_ordinary_date().to_rfc3339(), LATEST_SQLITE_DATE);
    for minimum in [false, true] {
        let mut command = maximum_command();
        if minimum {
            let first = earliest_date();
            let mut value = serde_json::to_value(&command).unwrap();
            for pointer in ["/input/created_at", "/root/limits/issued_at"] {
                *value.pointer_mut(pointer).unwrap() = json!(first);
            }
            for pointer in ["/input/expires_at", "/root/limits/expires_at"] {
                *value.pointer_mut(pointer).unwrap() = json!(first
                    .checked_add_duration(std::time::Duration::from_nanos(3))
                    .unwrap());
            }
            value["reservation"]["issued_at"] = json!(first
                .checked_add_duration(std::time::Duration::from_nanos(1))
                .unwrap());
            value["reservation"]["expires_at"] = json!(first
                .checked_add_duration(std::time::Duration::from_nanos(2))
                .unwrap());
            command = serde_json::from_value(value).unwrap();
        }
        let run =
            GuestMailboxRun::from_command(&command, command.as_parts().reservation.expires_at)
                .unwrap();
        let path = fixture.join(if minimum {
            "minimum.json"
        } else {
            "maximum.json"
        });
        std::fs::write(&path, run.encoded_payload()).unwrap();
        let input = std::fs::File::open(path).unwrap();
        let output = Command::new("python3")
            .current_dir(&root)
            .args([
                "-B",
                "-c",
                r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from test_harness_mailbox_input import check_original_input
from harness_mailbox_input import MAX_MAILBOX_BYTES
original = sys.stdin.buffer.read(MAX_MAILBOX_BYTES+1)
check_original_input(original)
print('independent mailbox reader and held private file PASS; bytes='+str(len(original)))
"#,
            ])
            .stdin(Stdio::from(input))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "independent control failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        let witness = std::str::from_utf8(&output.stdout).unwrap();
        assert!(
            witness.starts_with("independent mailbox reader and held private file PASS; bytes=")
        );
        print!("{witness}");
    }
    println!("actual Rust/Python mailbox input witness: full escaped command through independent schema and original private readonly file/FD, exact bytes/cursor/close; public Chrono min/max UTC years and nanoseconds accepted. Only project-local fixtures and Python data-control child, no profile/VM/source/provider/admission/host completion/accounting qualification");
}
