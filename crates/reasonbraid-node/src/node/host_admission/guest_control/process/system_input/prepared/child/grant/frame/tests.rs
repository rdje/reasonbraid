//! Pure wire DATA cannot construct an original source, marker or locked grant.
use super::*;
use serde_json::json;

#[test]
fn system_dispatch_data_keeps_closed_family_original_extents_and_frame_bound() {
    let maximum = crate::HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(256),
            output_tokens: Some(64),
            wall_clock_seconds: Some(3),
        },
        128,
        1024,
    )
    .unwrap();
    let policy =
        HostGuestSystemCallPolicy::new("target/private/provider.json", maximum, 2000).unwrap();
    let offer=policy.parse_call_offer("original-scope",1,&serde_json::to_vec(&json!({
        "protocol":3,"kind":"guest_call","scope_id":"original-scope","sequence":1,
        "work":"target/private/call-1","request_bytes":128,"output_tokens":64,"request_sha256":"a".repeat(64),
    })).unwrap()).unwrap();
    let mut hold = HostCallHold {
        scope_id: "original-scope".into(),
        call_id: "original-call".into(),
        maximum,
    };
    let row = json!({"protocol":2,"kind":"system_ready","scope_id":"original-scope",
        "call_id":"original-call","request_bytes":128,"output_tokens":64,"response_bytes":1024});
    let ready: GuestSystemSourceReady = serde_json::from_value(row.clone()).unwrap();
    let frame = dispatch_frame(&ready, &offer, &hold).unwrap();
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    assert!((1..=HOST_CONTROL_FRAME_BYTES).contains(&(frame.len() - 4)));
    let actual: serde_json::Value = serde_json::from_slice(&frame[4..]).unwrap();
    assert_eq!(
        actual,
        json!({"protocol":2,"kind":"system_dispatch","scope_id":"original-scope",
        "call_id":"original-call","request_bytes":128,"output_tokens":64,"response_bytes":1024})
    );
    assert_eq!(actual.as_object().unwrap().len(), 7);
    for (name, value) in [
        ("protocol", json!(1)),
        ("protocol", json!(true)),
        ("kind", json!("ready")),
        ("scope_id", json!("foreign")),
        ("call_id", json!("foreign")),
        ("request_bytes", json!(0)),
        ("request_bytes", json!(129)),
        ("output_tokens", json!(0)),
        ("output_tokens", json!(63)),
        ("response_bytes", json!(0)),
        ("response_bytes", json!(1025)),
        ("extra", json!(1)),
    ] {
        let mut changed = row.clone();
        changed[name] = value;
        let result = serde_json::from_value::<GuestSystemSourceReady>(changed)
            .map_err(|_| refused())
            .and_then(|ready| dispatch_frame(&ready, &offer, &hold));
        assert!(result.is_err(), "{name}");
    }
    hold.call_id = "x".repeat(HOST_CONTROL_FRAME_BYTES);
    let mut oversized = row;
    oversized["call_id"] = json!(hold.call_id);
    let ready = serde_json::from_value(oversized).unwrap();
    assert!(dispatch_frame(&ready, &offer, &hold).is_err());
}
