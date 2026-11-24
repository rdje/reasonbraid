use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;

#[test]
fn system_receipt_slots_keep_typed_data_unresolved_and_original_membership() {
    // Original resource/data storage only: no Node root, installed child,
    // channel receipt, source completion or admission capability is fabricated.
    let channels = SerialChannels::create(Some(2)).unwrap();
    let calls = SerialCallStates::from_channels(&channels).unwrap();
    assert!(calls.untouched().unwrap());
    let state = calls.current().unwrap();
    let policy = HostGuestSystemCallPolicy::new(
        "target/private/provider.json",
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(20),
                output_tokens: Some(20),
                wall_clock_seconds: Some(3),
            },
            128,
            128,
        )
        .unwrap(),
        1000,
    )
    .unwrap();
    let offer = policy
        .parse_call_offer(
            "original-scope",
            1,
            &serde_json::to_vec(&serde_json::json!({"protocol":3,"kind":"guest_call",
            "scope_id":"original-scope","sequence":1,"work":"target/private/system-call",
            "request_bytes":64,"output_tokens":16,"request_sha256":"a".repeat(64)}))
            .unwrap(),
        )
        .unwrap();
    state.system_offer.set(offer).unwrap();
    let stored = state.system_offer.get().unwrap();
    assert!(!calls.untouched().unwrap());
    assert!(
        calls.receive_position().is_err(),
        "unresolved system source forbids another read"
    );
    assert!(calls.last_offer().is_none());
    assert!(std::ptr::eq(calls.last_system_offer().unwrap(), stored));
    assert!(std::ptr::eq(calls.current().unwrap(), state));
    assert!(state.system_offer.set(stored.clone()).is_err());
    let foreign = GuestCallState::first();
    foreign.system_offer.set(stored.clone()).unwrap();
    assert!(
        !calls.owns(&foreign),
        "copied labels cannot become original membership"
    );
    assert!(calls.owns(state));
    channels.check_sources().unwrap();
}

#[test]
fn serial_call_contexts_keep_frozen_offers_and_original_pool_membership() {
    // Resource/data composition only: no actual Node root, installed child,
    // receiver adoption, source completion, admission or spending capability.
    let mut channels = SerialChannels::create(Some(2)).unwrap();
    let calls = SerialCallStates::from_channels(&channels).unwrap();
    assert_eq!(calls.capacity(), 2);
    assert!(calls.untouched().unwrap());
    let (initial, consumed) = calls.receive_position().unwrap();
    assert!(std::ptr::eq(initial.unwrap(), calls.current().unwrap()));
    assert_eq!(consumed, 0);
    let receive = calls.receive.try_lock().unwrap();
    assert!(
        calls.receive.try_lock().is_err(),
        "one original reader at a time"
    );
    drop(receive);
    let policy = HostGuestCallPolicy::new(
        "target/private/provider.json",
        12345,
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(20),
                output_tokens: Some(20),
                wall_clock_seconds: Some(3),
            },
            128,
            128,
        )
        .unwrap(),
        1000,
    )
    .unwrap();
    let parse = |sequence: u64| {
        policy
            .parse_serial_call_offer(
                "original-scope",
                sequence,
                &serde_json::to_vec(&serde_json::json!({
                    "protocol":3,"kind":"guest_call","scope_id":"original-scope",
                    "sequence":sequence,"work":format!("target/private/call-{sequence}"),
                    "request_bytes":64,"output_tokens":16,"request_sha256":"a".repeat(64),
                }))
                .unwrap(),
            )
            .unwrap()
    };
    let first = &calls.slots[0];
    first.offer.set(parse(1)).unwrap();
    assert!(!calls.untouched().unwrap());
    assert!(
        calls.receive_position().is_err(),
        "unresolved source forbids another read"
    );
    let old_offer = first.offer.get().unwrap();
    let second = &calls.slots[1];
    second.offer.set(parse(2)).unwrap();
    assert!(calls.owns(first) && calls.owns(second));
    assert!(!std::ptr::eq(first, second));
    assert!(std::ptr::eq(first.offer.get().unwrap(), old_offer));
    assert_eq!(old_offer.sequence(), 1);
    assert_eq!(calls.last_offer().unwrap().sequence(), 2);
    assert!(std::ptr::eq(calls.current().unwrap(), first));
    let foreign = GuestCallState::first();
    foreign.offer.set(old_offer.clone()).unwrap();
    assert!(
        !calls.owns(&foreign),
        "equal copied data is not actual membership"
    );
    assert!(first.offer.set(parse(1)).is_err());
    assert!(std::ptr::eq(first.offer.get().unwrap(), old_offer));

    // Publish to the actual held, UNINSTALLED builder endpoint, as in the
    // sender's resource controls. Local publication proves no Child/adoption.
    let held_stdin = channels.take_stdin().unwrap();
    channels
        .publish(Instant::now() + Duration::from_secs(1))
        .unwrap();
    let original_first = channels.take_producer(first.sequence).unwrap();
    let original_second = channels.take_producer(second.sequence).unwrap();
    original_first.check().unwrap();
    original_second.check().unwrap();
    assert!(channels.take_producer(first.sequence).is_err());
    assert!(channels.take_producer(second.sequence).is_err());
    // Moving endpoint owners is not a successful source transition: current
    // stays first, with both original contexts/offer leases still retained.
    assert!(std::ptr::eq(calls.current().unwrap(), first));
    assert!(std::ptr::eq(first.offer.get().unwrap(), old_offer));
    channels.check_sources().unwrap();
    channels.cancel().unwrap();
    assert!(channels.take_producer(1).is_err());
    drop((original_first, original_second, held_stdin));
}
