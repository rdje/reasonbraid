//! Periodic, connection-scoped reminders for older unopened mail.

use std::{collections::HashMap, sync::OnceLock, time::Duration};

use futures_util::{stream, StreamExt};
use reasonbraid_core::UtcTimestamp;
use sqlx::PgPool;
use tokio::{sync::broadcast, task::JoinHandle, time::Instant};

use crate::{app::MailboxReminderAge, db, messages};

use super::{checks, start_check, ControlApiError, Notice, HEARTBEAT};

const CONCURRENT_CHECKS: usize = 8;

#[derive(Default)]
pub(super) struct Schedule(OnceLock<JoinHandle<()>>);

impl Schedule {
    pub fn start(
        &self,
        pool: &PgPool,
        checks: &checks::Registry,
        notices: &broadcast::Sender<Notice>,
        age: MailboxReminderAge,
    ) {
        self.0
            .get_or_init(|| tokio::spawn(run(pool.clone(), checks.clone(), notices.clone(), age)));
    }
}

impl Drop for Schedule {
    fn drop(&mut self) {
        if let Some(task) = self.0.get() {
            task.abort();
        }
    }
}

async fn run(
    pool: PgPool,
    checks: checks::Registry,
    notices: broadcast::Sender<Notice>,
    age: MailboxReminderAge,
) {
    let mut scans = tokio::time::interval(HEARTBEAT);
    scans.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut remind_after = HashMap::new();
    loop {
        tokio::select! {
            _ = pool.close_event() => return,
            _ = scans.tick() => {}
        }
        if scan(&pool, &checks, &notices, age, &mut remind_after)
            .await
            .is_err()
        {
            eprintln!("mailbox events: unread reminder scan failed; will retry");
        }
    }
}

async fn scan(
    pool: &PgPool,
    checks: &checks::Registry,
    notices: &broadcast::Sender<Notice>,
    age: MailboxReminderAge,
    remind_after: &mut HashMap<(String, String), Instant>,
) -> Result<(), ControlApiError> {
    let now = Instant::now();
    remind_after.retain(|_, until| *until > now);
    let mut recipients = checks.recipients()?;
    recipients.retain(|recipient| !remind_after.contains_key(recipient));
    if recipients.is_empty() {
        return Ok(());
    }

    let cutoff = sqlx::query_scalar("SELECT now() - make_interval(secs => $1)")
        .bind(f64::from(age.0.get()))
        .fetch_one(pool)
        .await?;
    let cutoff = db::decode_utc_timestamp(cutoff, "unopened_before")?;
    let attempts = stream::iter(recipients)
        .map(|recipient| async move {
            let (tenant, role) = &recipient;
            let sent = remind(pool, checks, notices, tenant, role, cutoff).await;
            (recipient, sent)
        })
        .buffer_unordered(CONCURRENT_CHECKS);
    tokio::pin!(attempts);

    let repeat = Duration::from_secs(u64::from(age.0.get()));
    while let Some((recipient, sent)) = attempts.next().await {
        match sent {
            Ok(true) => {
                remind_after.insert(recipient, Instant::now() + repeat);
            }
            Ok(false) => {}
            Err(_) => eprintln!("mailbox events: unread reminder check failed; will retry"),
        }
    }
    Ok(())
}

async fn remind(
    pool: &PgPool,
    checks: &checks::Registry,
    notices: &broadcast::Sender<Notice>,
    tenant: &str,
    role: &str,
    cutoff: UtcTimestamp,
) -> Result<bool, ControlApiError> {
    if !has_unopened_mail(pool, tenant, role, cutoff).await? {
        return Ok(false);
    }
    let checks::Start::Pending(check) = start_check(checks, notices, tenant, role)? else {
        return Ok(false);
    };
    let connection_id = check.connection;
    if check.wait().await != checks::Outcome::Responsive
        || !has_unopened_mail(pool, tenant, role, cutoff).await?
        || !checks.is_connected(connection_id)?
    {
        return Ok(false);
    }
    Ok(notices
        .send(Notice::UnreadReminder {
            connection_id,
            unopened_before: cutoff,
        })
        .is_ok())
}

async fn has_unopened_mail(
    pool: &PgPool,
    tenant: &str,
    role: &str,
    cutoff: UtcTimestamp,
) -> Result<bool, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let rows = messages::page(
        &mut connection,
        messages::Side::Mailbox,
        tenant,
        role,
        None,
        1,
        Some(cutoff),
    )
    .await?;
    Ok(!rows.is_empty())
}
