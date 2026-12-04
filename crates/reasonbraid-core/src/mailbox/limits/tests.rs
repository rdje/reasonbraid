use serde_json::{json, Value};

use super::*;

fn parts() -> MailboxLimitsParts {
    let issued_at: UtcTimestamp = "2000-01-01T00:00:00Z".parse().unwrap();
    MailboxLimitsParts {
        per_attempt: MailboxResources {
            calls: 1,
            input_tokens: 0,
            output_tokens: 100,
            wall_clock_seconds: 2,
        },
        per_root: MailboxResources {
            calls: 3,
            input_tokens: 0,
            output_tokens: 300,
            wall_clock_seconds: 6,
        },
        max_reply_depth: 2,
        max_concurrent: NonZeroU32::new(2).unwrap(),
        issued_at,
        expires_at: issued_at.checked_add_millis(60_000).unwrap(),
    }
}

fn limits() -> MailboxLimits {
    parts().try_into().unwrap()
}

#[test]
fn ceilings_require_all_whole_dimensions_and_do_not_invent_unlimited_values() {
    let original = parts().per_attempt;
    let wire = serde_json::to_value(original).unwrap();
    assert_eq!(
        MailboxResources::try_from(original.dimensions()).unwrap(),
        original
    );
    for field in [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ] {
        let mut missing = wire.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_value::<MailboxResources>(missing).is_err());
        let mut generic = serde_json::to_value(original.dimensions()).unwrap();
        generic[field] = Value::Null;
        let generic: BudgetDimensions = serde_json::from_value(generic).unwrap();
        assert!(
            matches!(MailboxResources::try_from(generic), Err(MailboxLimitError::MissingDimension { dimension }) if dimension == field)
        );
        for invalid in [Value::Null, json!(-1), json!(1.0), json!("1"), json!(true)] {
            let mut malformed = wire.clone();
            malformed[field] = invalid;
            assert!(serde_json::from_value::<MailboxResources>(malformed).is_err());
        }
        for exact in [0, u64::MAX] {
            let mut finite = wire.clone();
            finite[field] = json!(exact);
            let decoded: MailboxResources = serde_json::from_value(finite.clone()).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), finite);
        }
    }
    let mut forged = wire;
    forged["unlimited"] = json!(true);
    assert!(serde_json::from_value::<MailboxResources>(forged).is_err());
}

#[test]
fn immutable_limits_validate_root_attempt_and_window_through_serde() {
    let original = limits();
    let wire = serde_json::to_value(&original).unwrap();
    assert_eq!(
        serde_json::from_value::<MailboxLimits>(wire.clone()).unwrap(),
        original
    );
    assert_eq!(original.clone().into_parts(), parts());
    for field in [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ] {
        let mut too_large = wire.clone();
        let amount = too_large["per_root"][field].as_u64().unwrap();
        too_large["per_attempt"][field] = json!(amount + 1);
        let raw: MailboxLimitsParts = serde_json::from_value(too_large.clone()).unwrap();
        assert_eq!(
            MailboxLimits::try_from(raw),
            Err(MailboxLimitError::RootTooSmall)
        );
        assert!(serde_json::from_value::<MailboxLimits>(too_large).is_err());
    }
    for (field, expected) in [
        ("calls", MailboxLimitError::NoCall),
        ("wall_clock_seconds", MailboxLimitError::NoWallTime),
    ] {
        let mut invalid = wire.clone();
        invalid["per_attempt"][field] = json!(0);
        let raw: MailboxLimitsParts = serde_json::from_value(invalid.clone()).unwrap();
        assert_eq!(MailboxLimits::try_from(raw), Err(expected));
        assert!(serde_json::from_value::<MailboxLimits>(invalid).is_err());
    }
    for delta in [0, -1_000] {
        let mut raw = parts();
        raw.expires_at = raw.issued_at.checked_add_millis(delta).unwrap();
        let invalid = serde_json::to_value(&raw).unwrap();
        assert_eq!(
            MailboxLimits::try_from(raw),
            Err(MailboxLimitError::InvalidWindow)
        );
        assert!(serde_json::from_value::<MailboxLimits>(invalid).is_err());
    }
    for (field, value) in [
        ("max_concurrent", json!(0)),
        ("max_reply_depth", json!(-1)),
        ("provider", json!("untrusted")),
    ] {
        let mut invalid = wire.clone();
        invalid[field] = value;
        assert!(serde_json::from_value::<MailboxLimits>(invalid).is_err());
    }
}

#[test]
fn issuing_clock_window_is_start_inclusive_and_expiry_exclusive() {
    let value = limits();
    let raw = value.as_parts();
    assert_eq!(
        value.applicable_at("1999-12-31T23:59:59.999999999Z".parse().unwrap()),
        Err(MailboxLimitError::NotYetIssued)
    );
    assert!(value.applicable_at(raw.issued_at).is_ok());
    assert!(value
        .applicable_at("2000-01-01T00:00:59.999999999Z".parse().unwrap())
        .is_ok());
    assert_eq!(
        value.applicable_at(raw.expires_at),
        Err(MailboxLimitError::WindowClosed)
    );
    assert_eq!(
        value.applicable_at(raw.expires_at.checked_add_millis(1_000).unwrap()),
        Err(MailboxLimitError::WindowClosed)
    );
    // No Utc::now sampling: even historical metadata can be inspected/replayed.
}

#[test]
fn reply_depth_and_concurrent_slot_checks_fail_at_exact_bounds_without_wrap() {
    let value = limits();
    assert_eq!(value.next_reply_depth(0), Ok(1));
    assert_eq!(value.next_reply_depth(1), Ok(2));
    assert_eq!(
        value.next_reply_depth(2),
        Err(MailboxLimitError::DepthExceeded)
    );
    assert_eq!(
        value.next_reply_depth(u32::MAX),
        Err(MailboxLimitError::DepthExceeded)
    );
    assert!(value.check_slot(0).is_ok());
    assert!(value.check_slot(1).is_ok());
    assert_eq!(value.check_slot(2), Err(MailboxLimitError::NoSlot));
    assert_eq!(value.check_slot(u32::MAX), Err(MailboxLimitError::NoSlot));
    let mut raw = parts();
    raw.max_reply_depth = 0;
    let disabled: MailboxLimits = raw.clone().try_into().unwrap();
    assert_eq!(
        disabled.next_reply_depth(0),
        Err(MailboxLimitError::DepthExceeded)
    );
    raw.max_reply_depth = u32::MAX;
    raw.max_concurrent = NonZeroU32::new(u32::MAX).unwrap();
    let maximum: MailboxLimits = raw.try_into().unwrap();
    assert_eq!(maximum.next_reply_depth(u32::MAX - 1), Ok(u32::MAX));
    assert!(maximum.check_slot(u32::MAX - 1).is_ok());
    assert_eq!(maximum.check_slot(u32::MAX), Err(MailboxLimitError::NoSlot));
}

#[test]
fn finite_ceiling_projection_keeps_shared_checked_arithmetic_and_closed_schema() {
    let attempt = parts().per_attempt;
    let root = parts().per_root;
    assert!(root.covers(&attempt));
    let held = attempt.dimensions().add(&attempt.dimensions()).unwrap();
    let held = MailboxResources::try_from(held).unwrap();
    assert_eq!(held.calls, 2);
    assert!(root.covers(&held));
    assert_eq!(
        MailboxResources::try_from(held.dimensions().subtract(&attempt.dimensions()).unwrap())
            .unwrap(),
        attempt
    );
    let maximum = MailboxResources {
        calls: u64::MAX,
        input_tokens: u64::MAX,
        output_tokens: u64::MAX,
        wall_clock_seconds: u64::MAX,
    };
    assert!(maximum.dimensions().add(&attempt.dimensions()).is_err());
    assert!(attempt.dimensions().subtract(&root.dimensions()).is_err());
    let schema = serde_json::to_value(schemars::schema_for!(MailboxResources)).unwrap();
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["required"].as_array().unwrap().len(), 4);
    for field in [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ] {
        assert_eq!(schema["properties"][field]["type"], "integer");
        assert_eq!(schema["properties"][field]["minimum"], 0);
    }
    let schema = serde_json::to_value(schemars::schema_for!(MailboxLimitsParts)).unwrap();
    for field in ["issued_at", "expires_at"] {
        assert_eq!(schema["properties"][field]["type"], "string");
        assert_eq!(schema["properties"][field]["format"], "date-time");
    }
}
