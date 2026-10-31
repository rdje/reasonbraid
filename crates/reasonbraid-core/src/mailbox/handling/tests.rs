use serde_json::json;

use super::*;
use MailboxHandlingState::*;
use MailboxHandlingTransition::*;

fn held() -> MailboxResources {
    MailboxResources {
        calls: 3,
        input_tokens: 100,
        output_tokens: 200,
        wall_clock_seconds: 10,
    }
}

fn reasons() -> [MailboxNoReplyReason; 9] {
    use MailboxNoReplyReason::*;
    [
        KnownFailure,
        Nonpublishable,
        InputExpired,
        AuthorityRevoked,
        PolicyChanged,
        RoleRetired,
        ReplyRefused,
        InputAcknowledged,
        ReplyQuotaUnavailable,
    ]
}

fn events() -> [MailboxHandlingTransition; 6] {
    [
        Expose,
        RecordReceipt,
        MarkUnknown,
        CommitAnswer,
        CommitNoReply {
            reason: MailboxNoReplyReason::InputExpired,
        },
        ReleaseUnexposed,
    ]
}

#[test]
fn exposure_receipt_and_known_completion_are_separate_checked_boundaries() {
    let offered = Reserved {}.apply(Expose).unwrap();
    assert_eq!(offered, Offered {});
    let received = offered.apply(RecordReceipt).unwrap();
    assert_eq!(received, Received {});
    assert!(!received.is_closed_for_ordinary_handling());
    assert_eq!(
        received.accounting_decision(&held(), &BudgetDimensions::default()),
        MailboxAccountingDecision::RetainFullHold
    );
    assert_eq!(received.apply(CommitAnswer).unwrap(), Answered {});
    // A report may arrive before its transport receipt; it still needs all
    // original/guarded premises, not a fictional provider-started server state.
    assert_eq!(Offered {}.apply(CommitAnswer).unwrap(), Answered {});
    for source in [Offered {}, Received {}] {
        for reason in reasons() {
            assert_eq!(
                source.apply(CommitNoReply { reason }).unwrap(),
                ClosedNoReply { reason }
            );
        }
    }
    for event in [
        RecordReceipt,
        MarkUnknown,
        CommitAnswer,
        CommitNoReply {
            reason: MailboxNoReplyReason::KnownFailure,
        },
    ] {
        assert!(Reserved {}.apply(event).is_err());
    }
    assert!(Received {}.apply(Expose).is_err());
    assert!(
        Received {}.apply(RecordReceipt).is_err(),
        "exact replay belongs to its saved receipt"
    );
}

#[test]
fn unknown_and_other_closed_outcomes_have_no_ordinary_retry_or_refund_edge() {
    for source in [Offered {}, Received {}] {
        assert_eq!(source.apply(MarkUnknown).unwrap(), OutcomeUnknown {});
    }
    for closed in [
        OutcomeUnknown {},
        Answered {},
        ClosedNoReply {
            reason: MailboxNoReplyReason::KnownFailure,
        },
        ReleasedUnexposed {},
    ] {
        assert!(closed.is_closed_for_ordinary_handling());
        for event in events() {
            let error = closed.apply(event).unwrap_err();
            assert_eq!(error.aggregate, "MailboxHandling");
            assert_eq!(error.from, closed.as_str());
            assert_eq!(error.event, event.as_str());
        }
    }
    assert_eq!(
        Reserved {}.apply(ReleaseUnexposed).unwrap(),
        ReleasedUnexposed {}
    );
    assert_eq!(
        ReleasedUnexposed {}.accounting_decision(&held(), &BudgetDimensions::default()),
        MailboxAccountingDecision::ReleaseUnexposed
    );
    for exposed in [Offered {}, Received {}, OutcomeUnknown {}] {
        assert!(exposed.apply(ReleaseUnexposed).is_err());
    }
}

#[test]
fn every_open_or_unknown_state_retains_full_original_hold_despite_reported_counts() {
    for state in [Reserved {}, Offered {}, Received {}, OutcomeUnknown {}] {
        for reported in [
            BudgetDimensions::default(),
            BudgetDimensions {
                calls: Some(0),
                input_tokens: Some(0),
                output_tokens: Some(0),
                wall_clock_seconds: Some(0),
            },
            BudgetDimensions {
                calls: Some(1),
                input_tokens: None,
                output_tokens: Some(0),
                wall_clock_seconds: None,
            },
            BudgetDimensions {
                calls: Some(u64::MAX),
                input_tokens: Some(u64::MAX),
                output_tokens: None,
                wall_clock_seconds: None,
            },
        ] {
            assert_eq!(
                state.accounting_decision(&held(), &reported),
                MailboxAccountingDecision::RetainFullHold
            );
        }
    }
    // The decision does not discard reported observations or convert them into
    // settled usage; the caller must preserve the original report separately.
}

#[test]
fn known_reply_and_no_reply_settle_missing_zero_and_overrun_counts_conservatively() {
    let mut known = vec![Answered {}];
    known.extend(reasons().map(|reason| ClosedNoReply { reason }));
    for state in known {
        assert_eq!(
            state.accounting_decision(&held(), &BudgetDimensions::default()),
            MailboxAccountingDecision::SettleKnown {
                charged: held().dimensions()
            }
        );
        let reported = BudgetDimensions {
            calls: Some(0),
            input_tokens: None,
            output_tokens: Some(250),
            wall_clock_seconds: Some(2),
        };
        let expected = BudgetDimensions {
            calls: Some(0),
            input_tokens: Some(100),
            output_tokens: Some(250),
            wall_clock_seconds: Some(2),
        };
        assert_eq!(
            state.accounting_decision(&held(), &reported),
            MailboxAccountingDecision::SettleKnown { charged: expected }
        );
        let max = BudgetDimensions {
            calls: Some(u64::MAX),
            input_tokens: Some(u64::MAX),
            output_tokens: Some(u64::MAX),
            wall_clock_seconds: Some(u64::MAX),
        };
        let MailboxAccountingDecision::SettleKnown { charged } =
            state.accounting_decision(&held(), &max)
        else {
            panic!("known settlement")
        };
        assert_eq!(charged, max);
        assert!(
            charged.add(&held().dimensions()).is_err(),
            "aggregate must not wrap after an observable overrun"
        );
    }
}

#[test]
fn persisted_state_and_named_no_reply_reasons_are_closed_data_not_wire_permits() {
    assert_eq!(
        serde_json::from_value::<MailboxHandlingState>(json!({
            "state":"closed_no_reply", "reason":"reply_quota_unavailable"
        }))
        .unwrap(),
        ClosedNoReply {
            reason: MailboxNoReplyReason::ReplyQuotaUnavailable
        }
    );
    let mut states = vec![
        Reserved {},
        Offered {},
        Received {},
        OutcomeUnknown {},
        Answered {},
        ReleasedUnexposed {},
    ];
    states.extend(reasons().map(|reason| ClosedNoReply { reason }));
    for state in states {
        let wire = serde_json::to_value(state).unwrap();
        assert_eq!(wire["state"], state.as_str());
        assert_eq!(
            serde_json::from_value::<MailboxHandlingState>(wire.clone()).unwrap(),
            state
        );
        let mut forged = wire;
        forged["reservation_id"] = json!("caller chosen");
        assert!(serde_json::from_value::<MailboxHandlingState>(forged).is_err());
    }
    for malformed in [
        json!({"state":"retry"}),
        json!({"state":"closed_no_reply"}),
        json!({"state":"closed_no_reply","reason":"unknown diagnostic"}),
        json!({"state":"outcome_unknown","reason":"known_failure"}),
        json!({"state":"answered","body":"forged reply"}),
    ] {
        assert!(serde_json::from_value::<MailboxHandlingState>(malformed).is_err());
    }
}
