//! Inspection of recorded measurements, separate from conservative charge.
use reasonbraid_core::BudgetDimensions;
use serde::Serialize;

use super::{corrupt, read_scope, HostBudgetError, HostCallEvent, Journal};

/// Independent totals from one consistent read of the latest saved call facts.
/// Unknown remains None. This is an as-of view, not proof a producer has stopped,
/// authenticated a receipt, or obtained permission to dispatch/report work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HostMeasuredUsage {
    pub calls: Option<u64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    /// Sum of measured inner call durations, not the whole turn's elapsed time.
    /// The supervisor separately measures startup, execution and cleanup.
    pub call_wall_clock_seconds: Option<u64>,
    pub request_bytes: Option<u64>,
    pub response_bytes: Option<u64>,
}

impl HostMeasuredUsage {
    /// Convert observed host totals to the four turn-accounting dimensions,
    /// using separately measured whole-turn elapsed time. Inner-call duration
    /// and byte counts are not substituted for it. This pure data conversion
    /// validates neither receipt origin, scope closure nor producer cleanup.
    pub fn turn_dimensions(&self, whole_turn_seconds: u64) -> BudgetDimensions {
        BudgetDimensions {
            calls: self.calls,
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            wall_clock_seconds: Some(whole_turn_seconds),
        }
    }
}

impl Journal {
    /// Sum recorded measurements without substituting reserved maxima. A
    /// missing dimension on any call leaves that total unknown; known partial
    /// sums are still checked for overflow. Empty recorded work totals zero,
    /// which does not prove a running issuer cannot open another call later.
    pub async fn host_budget_measured(
        &self,
        scope_id: &str,
    ) -> Result<HostMeasuredUsage, HostBudgetError> {
        let mut tx = self.pool.begin().await?;
        read_scope(&mut tx, scope_id).await?;
        let rows = sqlx::query_as::<_, (i64, Option<String>, Option<String>)>(
            "SELECT h.boundary_tracked,f.kind,f.event_json FROM host_call_holds h \
             LEFT JOIN host_call_facts f ON f.call_id=h.call_id AND \
             f.seq=(SELECT MAX(seq) FROM host_call_facts WHERE call_id=h.call_id) \
             WHERE h.scope_id=? ORDER BY h.call_id",
        )
        .bind(scope_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut sums = [0u64; 6];
        let mut known = [true; 6];
        for (tracked, kind, encoded) in rows {
            let measured = if tracked == 1 {
                if let Some(encoded) = encoded {
                    let event: HostCallEvent = serde_json::from_str(&encoded).map_err(corrupt)?;
                    if kind.as_deref() != Some(event.kind()) {
                        return Err(corrupt("host fact kind disagrees with its body").into());
                    }
                    match event {
                        HostCallEvent::Unused { .. } => [Some(0); 6],
                        HostCallEvent::Completed { usage }
                        | HostCallEvent::FailedKnown { usage, .. } => [
                            Some(1),
                            usage.input_tokens,
                            usage.output_tokens,
                            usage.wall_clock_seconds,
                            usage.request_bytes,
                            usage.response_bytes,
                        ],
                        HostCallEvent::Dispatch | HostCallEvent::OutcomeUnknown { .. } => [None; 6],
                    }
                } else {
                    [None; 6]
                }
            } else {
                // Missing new-schema evidence cannot prove an older call unused.
                [None; 6]
            };
            for (index, value) in measured.into_iter().enumerate() {
                if let Some(value) = value {
                    sums[index] =
                        sums[index]
                            .checked_add(value)
                            .ok_or(HostBudgetError::Refused(
                                "aggregate measured host usage exceeds u64 range",
                            ))?;
                } else {
                    known[index] = false;
                }
            }
        }
        let totals = std::array::from_fn::<_, 6, _>(|index| known[index].then_some(sums[index]));
        tx.commit().await?;
        Ok(HostMeasuredUsage {
            calls: totals[0],
            input_tokens: totals[1],
            output_tokens: totals[2],
            call_wall_clock_seconds: totals[3],
            request_bytes: totals[4],
            response_bytes: totals[5],
        })
    }
}
