//! Shared conservative tenant/recipient/root amounts under caller coordination.

use futures_util::TryStreamExt;
use reasonbraid_core::{BudgetError, MailboxResources};
use serde_json::Value;
use sqlx::{Postgres, Transaction};

#[derive(Debug)]
pub(crate) enum Failure {
    Storage(sqlx::Error),
    Overflow(BudgetError),
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Totals {
    pub recipient: MailboxResources,
    pub root: MailboxResources,
    pub recipient_open: u64,
    pub root_open: u64,
}

impl Default for Totals {
    fn default() -> Self {
        let zero = MailboxResources {
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            wall_clock_seconds: 0,
        };
        Self {
            recipient: zero,
            root: zero,
            recipient_open: 0,
            root_open: 0,
        }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    recipient_role: String,
    root_message_id: Option<String>,
    parents_present: bool,
    held: Value,
    effective_dimensions: Option<Value>,
    state: Option<String>,
    accounting_valid: bool,
    terminal_complete: bool,
    observed_usage: Option<Value>,
}

fn malformed() -> Failure {
    Failure::Storage(sqlx::Error::Protocol(
        "stored mailbox ledger is incomplete or malformed".into(),
    ))
}

fn finite(value: Value) -> Result<MailboxResources, Failure> {
    serde_json::from_value(value).map_err(|_| malformed())
}

fn add(total: MailboxResources, amount: MailboxResources) -> Result<MailboxResources, Failure> {
    let sum = total
        .dimensions()
        .add(&amount.dimensions())
        .map_err(Failure::Overflow)?;
    MailboxResources::try_from(sum).map_err(|_| malformed())
}

fn count(held: u64, adding: u64, dimension: &'static str) -> Result<u64, Failure> {
    held.checked_add(adding)
        .ok_or(Failure::Overflow(BudgetError::Overflow {
            dimension,
            held,
            adding,
        }))
}

// A null recipient selects the whole tenant; a scoped read retains the prior
// recipient/root union and global orphan detection. Never inner-join away a hold.
const HISTORY: &str = "SELECT c.recipient_role,l.root_message_id,
                (l.message_id IS NOT NULL AND h.input_message_id IS NOT NULL
                 AND history_root.root_message_id IS NOT NULL
                 AND source_message.message_id IS NOT NULL
                 AND captured_policy.policy_version IS NOT NULL) AS parents_present,
                c.held,e.effective_dimensions,e.state,
                COALESCE(e.accounting_valid,FALSE) AS accounting_valid,a.observed_usage,
                EXISTS (
                    SELECT 1 FROM mailbox_report_receipts r
                    WHERE r.tenant_id=c.tenant_id AND r.command_id=c.command_id
                      AND r.input_message_id=c.input_message_id
                      AND r.recipient_role=c.recipient_role AND r.node_id=c.node_id
                      AND r.completion_status=e.state AND r.attempt_id=a.attempt_id
                      AND r.accepted_at>=a.closed_at
                      AND (e.state='closed_no_reply' OR (e.state='answered' AND EXISTS (
                          SELECT 1 FROM mailbox_answers answer
                          WHERE answer.tenant_id=c.tenant_id
                            AND answer.input_message_id=c.input_message_id
                            AND answer.recipient_role=c.recipient_role
                            AND answer.report_event_id=r.event_id
                            AND answer.reply_message_id=r.reply_message_id
                            AND answer.reply_recipient_role=r.reply_recipient_role
                      )))
                ) AS terminal_complete
         FROM mailbox_commands c
         LEFT JOIN mailbox_handlings h
           ON (h.tenant_id,h.input_message_id,h.recipient_role)=
              (c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_message_lineage l
           ON (l.tenant_id,l.message_id,l.recipient_role)=
              (c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_roots history_root
           ON (history_root.tenant_id,history_root.root_message_id)=(l.tenant_id,l.root_message_id)
         LEFT JOIN role_messages source_message
           ON (source_message.tenant_id,source_message.message_id,source_message.recipient_role)=
              (c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_policy_versions captured_policy
           ON (captured_policy.tenant_id,captured_policy.recipient_role,captured_policy.policy_version)=
              (c.tenant_id,c.recipient_role,c.policy_version)
         LEFT JOIN mailbox_command_accounting a
           ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         LEFT JOIN mailbox_accounting_effective e
           ON (e.tenant_id,e.command_id)=(c.tenant_id,c.command_id)
         WHERE c.tenant_id=$1
           AND ($2::text IS NULL OR c.recipient_role=$2 OR l.root_message_id=$3
                OR l.message_id IS NULL OR h.input_message_id IS NULL
                OR history_root.root_message_id IS NULL OR source_message.message_id IS NULL
                OR captured_policy.policy_version IS NULL)";

struct Counted {
    recipient: String,
    root: String,
    amount: MailboxResources,
    open: u64,
    released: bool,
    original_held: MailboxResources,
    observed_usage: Option<Value>,
    accounting_missing: bool,
    accounting_invalid: bool,
}
fn counted(row: Row) -> Result<Counted, Failure> {
    if !row.parents_present {
        return Err(malformed());
    }
    let root = row.root_message_id.ok_or_else(malformed)?;
    let held = finite(row.held)?;
    let released = row.accounting_valid && row.state.as_deref() == Some("released_unexposed");
    let known = row.accounting_valid
        && matches!(row.state.as_deref(), Some("answered" | "closed_no_reply"));
    let complete = known && row.terminal_complete;
    let amount = if released {
        Totals::default().recipient
    } else if known {
        let charged = finite(row.effective_dimensions.ok_or_else(malformed)?)?;
        if complete {
            charged
        } else {
            // Missing required terminal children cannot refund any hold,
            // and cannot erase a larger structurally valid known charge.
            MailboxResources {
                calls: held.calls.max(charged.calls),
                input_tokens: held.input_tokens.max(charged.input_tokens),
                output_tokens: held.output_tokens.max(charged.output_tokens),
                wall_clock_seconds: held.wall_clock_seconds.max(charged.wall_clock_seconds),
            }
        }
    } else {
        held
    };
    let open = u64::from(!released && !complete);
    Ok(Counted {
        recipient: row.recipient_role,
        root,
        amount,
        open,
        released,
        original_held: held,
        observed_usage: row.observed_usage,
        accounting_missing: row.state.is_none(),
        accounting_invalid: !row.accounting_valid && row.state.is_some(),
    })
}

/// Tenant amount for the shared spend breaker/inspection. Caller retains the
/// actual tenant coordination and, for admission, its already acquired breaker
/// latch. This reads DATA, never permission or original execution ownership.
/// Unknown/open/missing accounting retains full hold, including after expiry;
/// known incomplete terminal children retain max(original hold, known charge).
/// Raw observations remain distinct from frozen effective accounting.
pub(crate) async fn tenant_total_in_tx<'e, E>(
    executor: E,
    tenant: &str,
) -> Result<MailboxResources, Failure>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let mut rows = sqlx::query_as::<_, Row>(HISTORY)
        .bind(tenant.to_owned())
        .bind(Option::<&str>::None)
        .bind(Option::<&str>::None)
        .fetch(executor);
    let mut total = Totals::default().recipient;
    while let Some(row) = rows.try_next().await? {
        total = add(total, counted(row)?.amount)?;
    }
    Ok(total)
}

/// Read every actual immutable command relevant to either ledger, across all
/// recipient policy versions. Missing/invalid accounting never disappears from
/// the sum. Known structural accounting needs its terminal receipt (and answer
/// child when answered) before receiving credit. These are historical ledger
/// facts, not live authority or original host proof.
pub(super) async fn totals(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &str,
    recipient: &str,
    root: &str,
) -> Result<Totals, Failure> {
    let mut rows = sqlx::query_as::<_, Row>(HISTORY)
        .bind(tenant)
        .bind(Some(recipient))
        .bind(Some(root))
        .fetch(&mut **tx);
    let mut totals = Totals::default();
    while let Some(row) = rows.try_next().await? {
        let row = counted(row)?;
        if row.recipient == recipient {
            totals.recipient = add(totals.recipient, row.amount)?;
            totals.recipient_open = count(totals.recipient_open, row.open, "recipient_open")?;
        }
        if row.root == root {
            totals.root = add(totals.root, row.amount)?;
            totals.root_open = count(totals.root_open, row.open, "root_open")?;
        }
    }
    Ok(totals)
}

pub(crate) mod usage;
