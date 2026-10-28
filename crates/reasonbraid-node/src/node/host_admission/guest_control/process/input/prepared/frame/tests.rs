use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;
use serde_json::{json, Value};

fn data(
    profile: &str,
    work: &str,
    scope: &str,
    sequence: u64,
) -> (HostGuestCallPolicy, GuestCallOffer, HostCallHold) {
    let policy = HostGuestCallPolicy::new(
        profile,
        12345,
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(4096),
                output_tokens: Some(64),
                wall_clock_seconds: Some(3),
            },
            128,
            16384,
        )
        .unwrap(),
        3000,
    )
    .unwrap();
    let offer = policy
        .parse_call_offer(
            scope,
            sequence,
            &serde_json::to_vec(&json!({
                "protocol":2,"kind":"guest_call","scope_id":scope,"sequence":sequence,
                "work":work,"request_bytes":128,"output_tokens":64,
                "request_sha256":"a".repeat(64),
            }))
            .unwrap(),
        )
        .unwrap();
    let hold = HostCallHold {
        scope_id: scope.into(),
        call_id: "original-call".into(),
        maximum: policy.maximum(),
    };
    (policy, offer, hold)
}

fn decode_in_python(frame: &[u8]) -> Value {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-I",
            "-B",
            "-S",
            "-c",
            r#"
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_source_fixture_offer import parse_offer
from harness_fixture_worker import parse_offer as legacy
frame=sys.stdin.buffer.read(4101)
assert len(frame)>=4 and int.from_bytes(frame[:4],'big')==len(frame)-4
value=parse_offer(frame[4:])
try: legacy(frame[4:])
except ValueError: pass
else: raise AssertionError('legacy must refuse source data')
print(json.dumps({'scope':value.fixture.scope_id,'call':value.fixture.call_id,
 'profile':value.fixture.profile,'work':value.fixture.work,'port':value.fixture.port,
 'life':value.fixture.lifetime_ms,'sequence':value.call.sequence,
 'request':value.call.request_bytes,'output':value.call.output_tokens,
 'sha256':value.call.request_sha256}))
"#,
        ])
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
fn source_fixture_frame_matches_actual_python_decoder_and_refuses_foreign_or_oversized_data() {
    // Ordinary data helper input; no copied record is promoted to a Node owner.
    let (policy, offer, hold) = data(
        "target/private/provider.json",
        "target/private/call-0123",
        "original-scope",
        1,
    );
    let now = Instant::now();
    let deadline = now + Duration::from_millis(1500);
    let config = source_config(&policy, &offer, deadline, now).unwrap();
    let frame = source_frame(&config, &offer, &hold).unwrap();
    assert!(frame.len() <= 4100);
    assert_eq!(
        decode_in_python(&frame),
        json!({
            "scope":hold.scope_id,"call":hold.call_id,"profile":policy.provider_profile(),
            "work":offer.work(),"port":12345,"life":1500,"sequence":1,
            "request":128,"output":64,"sha256":"a".repeat(64),
        })
    );
    let later = source_config(&policy, &offer, deadline, now + Duration::from_secs(1)).unwrap();
    let later_frame = source_frame(&later, &offer, &hold).unwrap();
    let value: Value = serde_json::from_slice(&later_frame[4..]).unwrap();
    assert_eq!(value["fixture"]["lifetime_ms"], 500);

    // Each is source preparation data for another fresh one-shot producer;
    // no copied hold or ordinal manufactures an original Node/slot grant.
    for sequence in [2, i64::MAX as u64] {
        let (policy, offer, hold) = data(
            "target/private/provider.json",
            "target/private/call-later",
            "original-scope",
            sequence,
        );
        let config = source_config(&policy, &offer, deadline, now).unwrap();
        let frame = source_frame(&config, &offer, &hold).unwrap();
        let decoded = decode_in_python(&frame);
        assert_eq!(decoded["sequence"], sequence);
        assert_eq!(decoded["scope"], hold.scope_id);
        assert_eq!(decoded["call"], hold.call_id);
        assert_eq!(decoded["work"], offer.work());
        assert_eq!(decoded["life"], 1500);
    }

    let mut foreign = hold.clone();
    foreign.scope_id = "foreign-scope".into();
    assert!(source_frame(&config, &offer, &foreign).is_err());
    let wrong_work =
        HostFixtureConfig::new(config.profile(), "target/private/other", 12345, 1500).unwrap();
    assert!(source_frame(&wrong_work, &offer, &hold).is_err());
    foreign = hold.clone();
    foreign.maximum = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(4096),
            output_tokens: Some(63),
            wall_clock_seconds: Some(3),
        },
        127,
        16384,
    )
    .unwrap();
    assert!(source_frame(&config, &offer, &foreign).is_err());
    let too_long = HostFixtureConfig::new(config.profile(), config.work(), 12345, 30000).unwrap();
    assert!(source_frame(&too_long, &offer, &hold).is_err());

    let long_path = |letter: char| {
        std::iter::repeat_n(letter.to_string().repeat(250), 4)
            .collect::<Vec<_>>()
            .join("/")
    };
    let (policy, offer, mut hold) = data(&long_path('p'), &long_path('w'), &"s".repeat(256), 1);
    hold.call_id = "c".repeat(256);
    let config = source_config(&policy, &offer, deadline, now).unwrap();
    assert!(
        source_frame(&config, &offer, &hold).is_err(),
        "whole wrapper shares the fixed 4096-byte bound"
    );
}
