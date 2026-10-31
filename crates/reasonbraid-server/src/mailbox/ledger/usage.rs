//! Read-only conservative totals and independent reported observations.

use futures_util::TryStreamExt;
use reasonbraid_core::{MailboxResources, MailboxUsage};
use serde::Serialize;
use sqlx::{Executor, Postgres};

use super::{add, count, counted, malformed, Failure, Row, Totals, HISTORY};

#[derive(Debug, Default, Serialize)]
pub(crate) struct CommandCounts {
    pub total: u64,
    pub holding: u64,
    pub settled: u64,
    pub released: u64,
    pub accounting_missing: u64,
    pub accounting_invalid: u64,
}
#[derive(Debug, Serialize)]
pub(crate) struct Observations {
    pub reported_sum: MailboxResources,
    pub reported_commands: MailboxResources,
    pub unreported_commands: MailboxResources,
}
#[derive(Debug, Serialize)]
pub(crate) struct Summary {
    pub command_counts: CommandCounts,
    pub effective: MailboxResources,
    pub held: MailboxResources,
    pub settled: MailboxResources,
    pub overrun: MailboxResources,
    pub observations: Observations,
}
impl Default for Summary {
    fn default() -> Self {
        let zero = Totals::default().recipient;
        Self {
            command_counts: CommandCounts::default(),
            effective: zero,
            held: zero,
            settled: zero,
            overrun: zero,
            observations: Observations {
                reported_sum: zero,
                reported_commands: zero,
                unreported_commands: zero,
            },
        }
    }
}

/// Same original-history snapshot and conservative classifier as the breaker.
/// No body, credentials or producer authority is read or returned. Observations
/// are untrusted reported DATA: sums count only reported values, and independent
/// reported/unreported counters preserve every dimension's unknown population.
pub(crate) async fn read_in_tx<'e, E>(executor: E, tenant: &str) -> Result<Summary, Failure>
where
    E: Executor<'e, Database = Postgres>,
{
    let mut rows = sqlx::query_as::<_, Row>(HISTORY)
        .bind(tenant.to_owned())
        .bind(Option::<&str>::None)
        .bind(Option::<&str>::None)
        .fetch(executor);
    let mut summary = Summary::default();
    while let Some(row) = rows.try_next().await? {
        let row = counted(row)?;
        let counts = &mut summary.command_counts;
        counts.total = count(counts.total, 1, "mailbox_commands")?;
        counts.accounting_missing = count(
            counts.accounting_missing,
            u64::from(row.accounting_missing),
            "accounting_missing",
        )?;
        counts.accounting_invalid = count(
            counts.accounting_invalid,
            u64::from(row.accounting_invalid),
            "accounting_invalid",
        )?;
        summary.effective = add(summary.effective, row.amount)?;
        if row.released {
            counts.released = count(counts.released, 1, "released_commands")?;
        } else if row.open != 0 {
            counts.holding = count(counts.holding, 1, "holding_commands")?;
            summary.held = add(summary.held, row.amount)?;
        } else {
            counts.settled = count(counts.settled, 1, "settled_commands")?;
            summary.settled = add(summary.settled, row.amount)?;
        }
        // Positive-part difference is the overrun metric only. It never clamps
        // the original amounts, charge or reported values. Incomplete known
        // history retains max(hold,charge), including any actual known overrun.
        summary.overrun = add(
            summary.overrun,
            MailboxResources {
                calls: row.amount.calls.saturating_sub(row.original_held.calls),
                input_tokens: row
                    .amount
                    .input_tokens
                    .saturating_sub(row.original_held.input_tokens),
                output_tokens: row
                    .amount
                    .output_tokens
                    .saturating_sub(row.original_held.output_tokens),
                wall_clock_seconds: row
                    .amount
                    .wall_clock_seconds
                    .saturating_sub(row.original_held.wall_clock_seconds),
            },
        )?;
        let observed: MailboxUsage = match row.observed_usage {
            None => MailboxUsage::default(),
            Some(value) => serde_json::from_value(value).map_err(|_| malformed())?,
        };
        let reported = MailboxResources {
            calls: u64::from(observed.calls.is_some()),
            input_tokens: u64::from(observed.input_tokens.is_some()),
            output_tokens: u64::from(observed.output_tokens.is_some()),
            wall_clock_seconds: u64::from(observed.wall_clock_seconds.is_some()),
        };
        summary.observations.reported_commands =
            add(summary.observations.reported_commands, reported)?;
        summary.observations.unreported_commands = add(
            summary.observations.unreported_commands,
            MailboxResources {
                calls: 1 - reported.calls,
                input_tokens: 1 - reported.input_tokens,
                output_tokens: 1 - reported.output_tokens,
                wall_clock_seconds: 1 - reported.wall_clock_seconds,
            },
        )?;
        // Missing contributes no REPORTED value, while its unreported counter
        // above remains explicit. This is not measured zero or budget credit.
        summary.observations.reported_sum = add(
            summary.observations.reported_sum,
            MailboxResources {
                calls: observed.calls.unwrap_or(0),
                input_tokens: observed.input_tokens.unwrap_or(0),
                output_tokens: observed.output_tokens.unwrap_or(0),
                wall_clock_seconds: observed.wall_clock_seconds.unwrap_or(0),
            },
        )?;
    }
    Ok(summary)
}

#[cfg(test)]
pub(crate) mod tests;
