use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;

#[test]
fn source_fixture_preparation_contains_time_and_derives_only_policy_and_call_data() {
    let started = Instant::now();
    let work = started + Duration::from_millis(1500);
    let deadline = preparation_deadline(started, work, 3000).unwrap();
    assert_eq!(deadline, work);
    assert_eq!(
        preparation_deadline(started, started + Duration::from_secs(30), 3000).unwrap(),
        started + Duration::from_secs(3)
    );
    for life in [0, 30001, u64::MAX] {
        assert!(preparation_deadline(started, work, life).is_err());
    }
    assert_eq!(remaining_ms(deadline, started).unwrap(), 1500);
    assert_eq!(
        remaining_ms(deadline, started + Duration::from_micros(1001)).unwrap(),
        1498,
        "fractional milliseconds are discarded, never added"
    );
    assert_eq!(
        remaining_ms(deadline, deadline - Duration::from_millis(1)).unwrap(),
        1
    );
    for now in [
        deadline - Duration::from_nanos(1),
        deadline,
        deadline + Duration::from_secs(1),
    ] {
        assert!(remaining_ms(deadline, now).is_err());
    }

    // Pure policy/call data helper controls, not original Node input authority.
    let policy = HostGuestCallPolicy::new(
        "target/private/provider.json",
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
    let parse = |sequence: u64, work: &str| {
        policy
            .parse_call_offer(
                "original-scope",
                sequence,
                &serde_json::to_vec(&serde_json::json!({
                    "protocol":2,"kind":"guest_call","scope_id":"original-scope",
                    "sequence":sequence,"work":work,"request_bytes":128,
                    "output_tokens":64,"request_sha256":"a".repeat(64),
                }))
                .unwrap(),
            )
            .unwrap()
    };
    let offer = parse(1, "target/private/call-0123");
    let config = source_config(&policy, &offer, deadline, started).unwrap();
    assert_eq!(config.profile(), policy.provider_profile());
    assert_eq!(config.work(), offer.work());
    assert_eq!(config.port(), policy.fixture_port());
    assert_eq!(config.lifetime_ms(), 1500);
    let later = source_config(&policy, &offer, deadline, started + Duration::from_secs(1)).unwrap();
    assert_eq!(later.lifetime_ms(), 500);
    assert_eq!(config.lifetime_ms(), 1500, "old config remains data only");
    assert!(source_config(&policy, &offer, deadline, deadline).is_err());
    for sequence in [2, i64::MAX as u64] {
        let later_call =
            source_config(&policy, &parse(sequence, offer.work()), deadline, started).unwrap();
        assert_eq!(later_call.profile(), config.profile());
        assert_eq!(later_call.work(), config.work());
        assert_eq!(later_call.lifetime_ms(), config.lifetime_ms());
    }
    assert!(source_config(
        &policy,
        &parse(1, policy.provider_profile()),
        deadline,
        started
    )
    .is_err());
}
