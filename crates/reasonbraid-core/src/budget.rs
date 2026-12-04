//! The development budget model (`PHASE-0.5.2`; `ROADMAP.md` §14): multi-dimensional
//! ceilings, reservations against them, and the invariant that **no provider dispatch
//! begins without an applicable reservation** (§14.3 step 4, §14.6).
//!
//! # Dimensions are unknown-or-measured, never zero
//!
//! A dimension that a ceiling does not meter is unconstrained (the reservation's own
//! dimension governs); a dimension that is tracked is a hard number. `None` means
//! "not tracked here", never "free" and never "zero" (§14.1).
//!
//! # The arithmetic is total and fallible
//!
//! [`BudgetDimensions::covers`], [`BudgetDimensions::add`], and
//! [`BudgetDimensions::subtract`] are the only operations the engine uses; the server
//! and the node each run them against their own ledgers (the acceptance: denials
//! cross both boundaries). Underflow and non-coverage are typed errors, never
//! saturating arithmetic.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::UtcTimestamp;

/// The dev-profile budget dimensions (§14.1's subset): calls, tokens in/out, and
/// wall-clock. `None` = not tracked (no constraint from THIS side).
// Published as part of a work item's reservation (`PHASE-8.6.5.2`); the schema's
// description is the one below, for a reader without this repository.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "An amount in each budget dimension. A dimension that is null or absent is not tracked."
)]
pub struct BudgetDimensions {
    /// Provider calls.
    #[serde(default)]
    pub calls: Option<u64>,
    /// Tokens sent to the provider.
    #[serde(default)]
    pub input_tokens: Option<u64>,
    /// Tokens the provider returns.
    #[serde(default)]
    pub output_tokens: Option<u64>,
    /// Seconds of wall-clock time.
    #[serde(default)]
    pub wall_clock_seconds: Option<u64>,
}

impl BudgetDimensions {
    /// A reservation must at least cover ONE dispatch.
    pub fn covers_a_dispatch(&self) -> bool {
        self.calls.unwrap_or(0) >= 1
    }

    /// Does `self` cover `requested`? FAIL CLOSED: every dimension `requested` tracks
    /// must be tracked AND covered by `self` — a ceiling that does not meter a
    /// dimension cannot vouch for it (§14.6: never silently exceed the hard ceiling).
    pub fn covers(&self, requested: &BudgetDimensions) -> bool {
        let dim = |mine: Option<u64>, asked: Option<u64>| match asked {
            None => true,
            Some(asked) => mine.is_some_and(|mine| mine >= asked),
        };
        dim(self.calls, requested.calls)
            && dim(self.input_tokens, requested.input_tokens)
            && dim(self.output_tokens, requested.output_tokens)
            && dim(self.wall_clock_seconds, requested.wall_clock_seconds)
    }

    /// `self` with every dimension `meter` does not meter dropped
    /// (`SIGNOFF-REPAIR.4.5.6`). A spend breaker compares the projection
    /// RESTRICTED to its threshold: it is an alarm over the dimensions it names,
    /// while [`BudgetDimensions::covers`] stays fail-closed for a ceiling, which
    /// vouches for every dimension it is asked about.
    pub fn restricted_to(&self, meter: &BudgetDimensions) -> BudgetDimensions {
        BudgetDimensions {
            calls: meter.calls.and(self.calls),
            input_tokens: meter.input_tokens.and(self.input_tokens),
            output_tokens: meter.output_tokens.and(self.output_tokens),
            wall_clock_seconds: meter.wall_clock_seconds.and(self.wall_clock_seconds),
        }
    }

    /// The held-sum of two dimension sets (ledger arithmetic). A dimension whose
    /// sum exceeds `u64` is a typed error, never a wrap and never saturation
    /// (`SIGNOFF-REPAIR.4.5.2`): settled usage is what a node REPORTED, recorded
    /// in full, and a wrapped sum reads small, so a ceiling would lend again.
    /// Fallible for the same reason [`BudgetDimensions::subtract`] is.
    pub fn add(&self, other: &BudgetDimensions) -> Result<BudgetDimensions, BudgetError> {
        fn sum(
            mine: Option<u64>,
            adding: Option<u64>,
            dimension: &'static str,
        ) -> Result<Option<u64>, BudgetError> {
            match (mine, adding) {
                (Some(m), Some(a)) => m.checked_add(a).map(Some).ok_or(BudgetError::Overflow {
                    dimension,
                    held: m,
                    adding: a,
                }),
                (Some(v), None) | (None, Some(v)) => Ok(Some(v)),
                (None, None) => Ok(None),
            }
        }
        Ok(BudgetDimensions {
            calls: sum(self.calls, other.calls, "calls")?,
            input_tokens: sum(self.input_tokens, other.input_tokens, "input_tokens")?,
            output_tokens: sum(self.output_tokens, other.output_tokens, "output_tokens")?,
            wall_clock_seconds: sum(
                self.wall_clock_seconds,
                other.wall_clock_seconds,
                "wall_clock_seconds",
            )?,
        })
    }

    /// Subtract `used` from `self`; any dimension that would underflow is a typed
    /// error (never saturating — an over-release is a bug, not a rounding).
    pub fn subtract(&self, used: &BudgetDimensions) -> Result<BudgetDimensions, BudgetError> {
        fn sub(
            mine: Option<u64>,
            used: Option<u64>,
            dimension: &'static str,
        ) -> Result<Option<u64>, BudgetError> {
            match (mine, used) {
                (_, None) => Ok(mine),
                (Some(m), Some(u)) if m >= u => Ok(Some(m - u)),
                (Some(m), Some(u)) => Err(BudgetError::Underflow {
                    dimension,
                    held: m,
                    used: u,
                }),
                (None, Some(u)) => Err(BudgetError::Underflow {
                    dimension,
                    held: 0,
                    used: u,
                }),
            }
        }
        Ok(BudgetDimensions {
            calls: sub(self.calls, used.calls, "calls")?,
            input_tokens: sub(self.input_tokens, used.input_tokens, "input_tokens")?,
            output_tokens: sub(self.output_tokens, used.output_tokens, "output_tokens")?,
            wall_clock_seconds: sub(
                self.wall_clock_seconds,
                used.wall_clock_seconds,
                "wall_clock_seconds",
            )?,
        })
    }

    /// A dispatched attempt's conservative charge: each dimension the
    /// hold metered and this usage leaves unknown is charged at the held amount,
    /// because *"completed, by an amount nobody measured"* costs the most it was
    /// allowed to, the rule an operator's verdict already applies. A known count
    /// is charged as reported, and a dimension the hold did not meter stays as it
    /// is. A known failed result does not itself prove zero consumption; absent
    /// failed-attempt counts also use this rule. An unknown count used to settle
    /// as nothing spent, handing its whole token hold back on every call.
    pub fn unknown_charged_at(&self, held: &BudgetDimensions) -> BudgetDimensions {
        BudgetDimensions {
            calls: self.calls.or(held.calls),
            input_tokens: self.input_tokens.or(held.input_tokens),
            output_tokens: self.output_tokens.or(held.output_tokens),
            wall_clock_seconds: self.wall_clock_seconds.or(held.wall_clock_seconds),
        }
    }

    /// The usage dimensions of one dispatched attempt: one call, the receipt's
    /// tokens, and the wall-clock seconds it took (`SIGNOFF-REPAIR.4.4.6.1`).
    ///
    /// Wall-clock time is SPENT like the other dimensions: every ledger holds a
    /// ceiling against active reservations plus SETTLED usage. It was always
    /// `None` here, so each settlement handed its reserved time back, and a
    /// ceiling's clock never ran out however long its attempts took.
    pub fn attempt_usage(
        input_tokens: Option<u64>,
        output_tokens: Option<u64>,
        wall_clock_seconds: Option<u64>,
    ) -> BudgetDimensions {
        BudgetDimensions {
            calls: Some(1),
            input_tokens,
            output_tokens,
            wall_clock_seconds,
        }
    }
}

/// A typed budget arithmetic/availability error (mapped to §9.8's
/// `budget_unavailable` at the boundaries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetError {
    /// The ceiling (or local headroom) does not cover the request.
    Unavailable { detail: String },
    /// The reservation reference is not applicable to a dispatch.
    NotApplicable { detail: String },
    /// A settlement/release overruns what was held.
    Underflow {
        dimension: &'static str,
        held: u64,
        used: u64,
    },
    /// A ledger sum exceeds what `u64` can count (`SIGNOFF-REPAIR.4.5.2`).
    Overflow {
        dimension: &'static str,
        held: u64,
        adding: u64,
    },
}

impl std::fmt::Display for BudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BudgetError::Unavailable { detail } => write!(f, "budget unavailable: {detail}"),
            BudgetError::NotApplicable { detail } => {
                write!(f, "reservation not applicable: {detail}")
            }
            BudgetError::Underflow {
                dimension,
                held,
                used,
            } => write!(
                f,
                "budget underflow: {used} {dimension} used from {held} held"
            ),
            BudgetError::Overflow {
                dimension,
                held,
                adding,
            } => write!(
                f,
                "budget overflow: {held} {dimension} plus {adding} exceeds what the ledger can count"
            ),
        }
    }
}

impl std::error::Error for BudgetError {}

/// The server-issued reservation proof a node verifies BEFORE dispatching (§14.3
/// step 4). Development profile: unsigned (workload identity signs these in WP7);
/// the reference is still load-bearing — without it the supervisor refuses dispatch.
///
/// `expires_at` is the issuing ledger's own server-clock instant. A caller must
/// evaluate applicability in that clock domain, using its measured correction
/// when needed. The reference limits a new dispatch; it does not prove that an
/// offered or unknown-outcome allowance was released after the window closed.
/// Potentially consumed holds can remain counted until terminal accounting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    description = "A reservation the server holds for a work item. A node checks that it covers a call and is still held before contacting a provider; the server settles it against the usage the node reports."
)]
pub struct ReservationReference {
    /// The reservation's id.
    pub reservation_id: String,
    /// What it holds.
    pub dimensions: BudgetDimensions,
    /// When the server issued it.
    pub issued_at: UtcTimestamp,
    /// The dispatch window's end. The issuing ledger may retain potentially
    /// consumed or unknown-outcome allowance beyond it until settlement or release.
    pub expires_at: UtcTimestamp,
}

impl ReservationReference {
    /// A dispatch may proceed under this reference only if it names a reservation,
    /// covers at least one call, and its dispatch window is open at `now` — the §14.3 step 4
    /// "applicable reservation" check.
    ///
    /// ⛔ It takes the instant rather than reading a clock, because the caller
    /// already has one and a check that samples its own time cannot be driven to
    /// the boundary by a control.
    pub fn applicable_at(&self, now: UtcTimestamp) -> Result<(), BudgetError> {
        if self.reservation_id.is_empty() {
            return Err(BudgetError::NotApplicable {
                detail: "the reservation has no id".to_string(),
            });
        }
        if !self.dimensions.covers_a_dispatch() {
            return Err(BudgetError::NotApplicable {
                detail: "the reservation covers no dispatch".to_string(),
            });
        }
        // A new dispatch requires expires_at > now: equality is outside the
        // window even when the ledger still retains potentially consumed usage.
        if now >= self.expires_at {
            return Err(BudgetError::NotApplicable {
                detail: format!(
                    "the reservation's dispatch window lapsed at {}",
                    self.expires_at.to_rfc3339()
                ),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dims(calls: Option<u64>, input: Option<u64>, output: Option<u64>) -> BudgetDimensions {
        BudgetDimensions {
            calls,
            input_tokens: input,
            output_tokens: output,
            wall_clock_seconds: None,
        }
    }

    /// Coverage: tracked dimensions must fit; untracked ones impose no constraint.
    #[test]
    fn covers_respects_tracked_and_untracked_dimensions() {
        let ceiling = dims(Some(10), Some(1000), None);
        // FAIL CLOSED: a requested dimension the ceiling does not meter is refused.
        assert!(
            !ceiling.covers(&dims(Some(1), Some(500), Some(50))),
            "an unmetered requested dimension must be refused"
        );
        assert!(ceiling.covers(&dims(Some(1), Some(500), None)));
        assert!(
            !ceiling.covers(&dims(Some(11), Some(1), None)),
            "calls exceed"
        );
        assert!(
            !ceiling.covers(&dims(Some(1), Some(1001), None)),
            "tokens exceed"
        );
        // A request with no tracked dims is covered trivially.
        assert!(ceiling.covers(&dims(None, None, None)));
    }

    /// Ledger arithmetic: unknown + measured stays measured (a held unknown is not
    /// zero), and underflow is an error, never saturation.
    /// A breaker's projection keeps exactly the dimensions its threshold meters
    /// (`SIGNOFF-REPAIR.4.5.6`), each one independently.
    #[test]
    fn restricted_to_keeps_only_the_metered_dimensions() {
        let all = BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2),
            output_tokens: Some(3),
            wall_clock_seconds: Some(4),
        };
        let only = |calls, input, output, wall| BudgetDimensions {
            calls,
            input_tokens: input,
            output_tokens: output,
            wall_clock_seconds: wall,
        };
        assert_eq!(all.restricted_to(&all), all);
        assert_eq!(
            all.restricted_to(&BudgetDimensions::default()),
            BudgetDimensions::default()
        );
        assert_eq!(
            all.restricted_to(&only(Some(9), None, None, None)),
            only(Some(1), None, None, None)
        );
        assert_eq!(
            all.restricted_to(&only(None, Some(9), None, None)),
            only(None, Some(2), None, None)
        );
        assert_eq!(
            all.restricted_to(&only(None, None, Some(9), None)),
            only(None, None, Some(3), None)
        );
        assert_eq!(
            all.restricted_to(&only(None, None, None, Some(9))),
            only(None, None, None, Some(4))
        );
        // A metered dimension the projection lacks stays absent.
        assert_eq!(
            BudgetDimensions::default().restricted_to(&all),
            BudgetDimensions::default()
        );
    }

    #[test]
    fn an_unknown_dimension_is_charged_at_the_hold_and_a_known_one_as_reported() {
        let held = BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2_000),
            output_tokens: Some(2_000),
            wall_clock_seconds: None,
        };
        let reported = BudgetDimensions::attempt_usage(None, Some(7), Some(3));
        assert_eq!(
            reported.unknown_charged_at(&held),
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(2_000),
                output_tokens: Some(7),
                wall_clock_seconds: Some(3),
            },
            "unknown input at the hold; known output, calls and time as reported"
        );
        assert_eq!(
            BudgetDimensions::default().unknown_charged_at(&BudgetDimensions::default()),
            BudgetDimensions::default(),
            "a dimension the hold did not meter stays unknown"
        );
    }

    #[test]
    fn add_and_subtract_are_total_and_fallible() {
        let a = dims(Some(2), Some(100), None);
        let b = dims(Some(3), None, None);
        assert_eq!(a.add(&b).unwrap(), dims(Some(5), Some(100), None));
        // A sum past `u64` is a typed error naming the dimension, never a wrap
        // (`SIGNOFF-REPAIR.4.5.2`); the boundary itself still sums.
        assert_eq!(
            dims(Some(u64::MAX - 1), None, None)
                .add(&dims(Some(1), None, None))
                .unwrap(),
            dims(Some(u64::MAX), None, None)
        );
        assert!(matches!(
            dims(Some(1), Some(u64::MAX), None).add(&dims(Some(1), Some(1), None)),
            Err(BudgetError::Overflow {
                dimension: "input_tokens",
                held: u64::MAX,
                adding: 1,
            })
        ));
        // The operator reads this text in the refusal: it names the dimension
        // and both addends.
        assert_eq!(
            BudgetError::Overflow {
                dimension: "input_tokens",
                held: u64::MAX,
                adding: 1,
            }
            .to_string(),
            format!(
                "budget overflow: {} input_tokens plus 1 exceeds what the ledger can count",
                u64::MAX
            )
        );

        assert_eq!(
            a.subtract(&dims(Some(1), Some(40), None)).unwrap(),
            dims(Some(1), Some(60), None)
        );
        let err = a.subtract(&dims(Some(3), None, None)).unwrap_err();
        assert!(
            matches!(
                err,
                BudgetError::Underflow {
                    dimension: "calls",
                    ..
                }
            ),
            "got: {err}"
        );
        // Subtracting a dimension that was never held fails closed (an over-release
        // is a bug, not a rounding).
        assert!(matches!(
            a.subtract(&dims(None, None, Some(9))),
            Err(BudgetError::Underflow {
                dimension: "output_tokens",
                ..
            })
        ));
    }

    /// The applicability check: a dispatch needs a reservation that covers a call.
    #[test]
    fn a_reservation_must_cover_a_dispatch() {
        let now = UtcTimestamp::now();
        let held_until = now.checked_add_millis(600_000).unwrap();
        let good = ReservationReference {
            reservation_id: "res_1".to_string(),
            dimensions: dims(Some(1), Some(100), None),
            issued_at: now,
            expires_at: held_until,
        };
        assert!(good.applicable_at(now).is_ok());
        assert!(good
            .applicable_at(now.checked_add_millis(-1).unwrap())
            .is_ok());

        let no_calls = ReservationReference {
            reservation_id: "res_2".to_string(),
            dimensions: dims(None, Some(100), None),
            issued_at: now,
            expires_at: held_until,
        };
        assert!(matches!(
            no_calls.applicable_at(now),
            Err(BudgetError::NotApplicable { .. })
        ));

        let no_id = ReservationReference {
            reservation_id: String::new(),
            dimensions: dims(Some(1), None, None),
            issued_at: now,
            expires_at: held_until,
        };
        assert!(matches!(
            no_id.applicable_at(now),
            Err(BudgetError::NotApplicable { .. })
        ));
    }

    /// `SIGNOFF-REPAIR.11.24.1.1.2.2` — the window is the LEDGER's, so the check
    /// must agree with `expires_at > $2` at the boundary itself, not near it.
    #[test]
    fn a_reservation_is_not_applicable_once_its_dispatch_window_has_lapsed() {
        let issued_at = "2026-09-20T08:55:40.449715310Z".parse().unwrap();
        let expires_at = "2026-09-20T09:05:40.449715310Z".parse().unwrap();
        let reference = ReservationReference {
            reservation_id: "res_window".to_string(),
            dimensions: dims(Some(1), Some(100), None),
            issued_at,
            expires_at,
        };
        let json = serde_json::to_value(&reference).unwrap();
        assert_eq!(json["issued_at"], "2026-09-20T08:55:40.449715310Z");
        assert_eq!(json["expires_at"], "2026-09-20T09:05:40.449715310Z");
        assert_eq!(
            serde_json::from_value::<ReservationReference>(json).unwrap(),
            reference
        );
        let schema = serde_json::to_value(schemars::schema_for!(ReservationReference)).unwrap();
        for field in ["issued_at", "expires_at"] {
            assert_eq!(schema["properties"][field]["type"], "string");
            assert_eq!(schema["properties"][field]["format"], "date-time");
        }
        assert!(
            reference
                .applicable_at("2026-09-20T09:05:40.449715309Z".parse().unwrap())
                .is_ok(),
            "a reservation one nanosecond inside its window is applicable"
        );
        // New dispatch requires expires_at > now; equality is outside even
        // when the issuing ledger still retains a potentially consumed hold.
        for (label, at) in [
            ("at the boundary", expires_at),
            (
                "past the boundary",
                expires_at.checked_add_millis(1).unwrap(),
            ),
        ] {
            let refusal = reference.applicable_at(at);
            assert!(
                matches!(refusal, Err(BudgetError::NotApplicable { .. })),
                "{label}: a lapsed dispatch window must refuse the dispatch, got {refusal:?}"
            );
            let BudgetError::NotApplicable { detail } = refusal.unwrap_err() else {
                unreachable!("matched above")
            };
            assert_eq!(
                detail,
                "the reservation's dispatch window lapsed at 2026-09-20T09:05:40.449715310+00:00",
                "{label}"
            );
        }
    }

    /// One attempt's usage: exactly one call plus the measured tokens and time.
    #[test]
    fn attempt_usage_counts_exactly_one_call() {
        let usage = BudgetDimensions::attempt_usage(Some(10), Some(20), Some(3));
        assert_eq!(usage.calls, Some(1));
        assert_eq!(usage.input_tokens, Some(10));
        assert_eq!(usage.output_tokens, Some(20));
        assert_eq!(usage.wall_clock_seconds, Some(3));
    }
}
