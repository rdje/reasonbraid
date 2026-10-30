//! Bounded ancestry data, never live authority, admission or original-host proof.

use std::collections::{HashMap, HashSet};

use reasonbraid_core::TenantId;
use sqlx::{Postgres, Transaction};

use crate::authority::{self, GuardMode};

/// Includes the requested source and the first existing lineage anchor.
const MAX_SOURCES: usize = 1024;

#[derive(Clone, sqlx::FromRow)]
struct Source {
    message_id: String,
    recipient_role: String,
    kind: String,
    reply_to: Option<String>,
    root_message_id: Option<String>,
    input_depth: Option<i64>,
}

/// A routing hint made from actual scoped rows. It must be locked/re-derived;
/// it is neither permission nor a retained original execution owner.
pub(crate) struct Path {
    root: String,
    sources: Vec<Source>,
}

/// Missing lineage data only. No handling or command is implied.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Missing {
    pub message_id: String,
    pub recipient_role: String,
    pub input_depth: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Derived {
    pub input_depth: Option<i64>,
    pub parent_depth: Option<i64>,
    /// Ancestor first, requested input last; excludes the existing anchor.
    pub missing: Vec<Missing>,
}

fn from_rows(input: &str, recipient: &str, rows: Vec<Source>) -> Option<Path> {
    let mut rows: HashMap<_, _> = rows
        .into_iter()
        .map(|row| (row.message_id.clone(), row))
        .collect();
    let mut current = input.to_owned();
    let mut sources = Vec::new();
    // Removing each visited row also makes a cycle fail without another visit.
    for _ in 0..MAX_SOURCES {
        let source = rows.remove(&current)?;
        if sources.is_empty() && source.recipient_role != recipient {
            return None;
        }
        if let Some(root) = &source.root_message_id {
            let valid = if root == &source.message_id {
                source.input_depth == Some(0) && source.kind != "reply" && source.reply_to.is_none()
            } else {
                source.kind == "reply"
                    && source.reply_to.is_some()
                    && source
                        .input_depth
                        .is_none_or(|depth| u32::try_from(depth).is_ok_and(|depth| depth > 0))
            };
            if !valid {
                return None;
            }
            let root = root.clone();
            sources.push(source);
            return Some(Path { root, sources });
        }
        if source.kind != "reply" {
            return None;
        }
        current = source.reply_to.clone()?;
        sources.push(source);
    }
    None
}

/// Read at most MAX_SOURCES actual same-tenant sources. An unrooted original,
/// missing parent, cycle or exhausted bound supplies no new root or permission.
pub(crate) async fn capture_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant: TenantId,
    input: &str,
    recipient: &str,
) -> Result<Option<Path>, sqlx::Error> {
    let mut current = input.to_owned();
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for _ in 0..MAX_SOURCES {
        if !seen.insert(current.clone()) {
            return Ok(None);
        }
        let source: Option<Source> = sqlx::query_as(
            "SELECT m.message_id,m.recipient_role,m.kind,m.reply_to,l.root_message_id,l.input_depth
             FROM role_messages m LEFT JOIN mailbox_message_lineage l
               ON (l.tenant_id,l.message_id,l.recipient_role)=(m.tenant_id,m.message_id,m.recipient_role)
             WHERE m.tenant_id=$1 AND m.message_id=$2",
        ).bind(tenant.to_string()).bind(&current).fetch_optional(&mut **tx).await?;
        let Some(source) = source else {
            return Ok(None);
        };
        let anchored = source.root_message_id.is_some();
        let next = source.reply_to.clone();
        let reply = source.kind == "reply";
        rows.push(source);
        if anchored {
            return Ok(from_rows(input, recipient, rows));
        }
        if !reply {
            return Ok(None);
        }
        let Some(parent) = next else { return Ok(None) };
        current = parent;
    }
    Ok(None)
}

impl Path {
    pub(crate) fn root(&self) -> &str {
        &self.root
    }

    /// Caller takes allocation before this function and no lower source/quota
    /// locks. Acquire the actual shared tenant guard and hinted root, then lock
    /// all captured source rows in key order. Re-derive only from those current
    /// rows: changed ancestry never expands the lock set or switches roots late.
    /// Result is data, with no authorization, metadata writes or commit.
    pub(crate) async fn lock_and_derive_in_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        tenant: TenantId,
    ) -> Result<Option<Derived>, sqlx::Error> {
        authority::transaction::acquire_in_tx(&mut **tx, tenant, GuardMode::Shared).await?;
        let root: Option<String> = sqlx::query_scalar(
            "SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE",
        ).bind(tenant.to_string()).bind(&self.root).fetch_optional(&mut **tx).await?;
        if root.is_none() {
            return Ok(None);
        }
        let ids: Vec<_> = self
            .sources
            .iter()
            .map(|source| source.message_id.clone())
            .collect();
        // A locking SELECT's joined lineage snapshot can predate a source
        // wait even when that owner commits new lineage. Finish ALL source
        // locks first, then read lineage with a new statement snapshot.
        sqlx::query(
            "SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=ANY($2)
             ORDER BY message_id FOR UPDATE",
        )
        .bind(tenant.to_string())
        .bind(&ids)
        .execute(&mut **tx)
        .await?;
        let rows: Vec<Source> = sqlx::query_as(
            "SELECT m.message_id,m.recipient_role,m.kind,m.reply_to,l.root_message_id,l.input_depth
             FROM role_messages m LEFT JOIN mailbox_message_lineage l
               ON (l.tenant_id,l.message_id,l.recipient_role)=(m.tenant_id,m.message_id,m.recipient_role)
             WHERE m.tenant_id=$1 AND m.message_id=ANY($2)
             ORDER BY m.message_id",
        ).bind(tenant.to_string()).bind(ids).fetch_all(&mut **tx).await?;
        let Some(input) = self.sources.first() else {
            return Ok(None);
        };
        let Some(fresh) = from_rows(&input.message_id, &input.recipient_role, rows) else {
            return Ok(None);
        };
        if fresh.root != self.root {
            return Ok(None);
        }
        let Some(anchor) = fresh.sources.last() else {
            return Ok(None);
        };
        let mut depth = anchor.input_depth;
        let mut parent_depth = None;
        let mut missing = Vec::new();
        for source in fresh.sources.iter().rev().skip(1) {
            parent_depth = depth;
            depth = depth
                .and_then(|depth| u32::try_from(depth).ok())
                .and_then(|depth| depth.checked_add(1))
                .map(i64::from);
            missing.push(Missing {
                message_id: source.message_id.clone(),
                recipient_role: source.recipient_role.clone(),
                input_depth: depth,
            });
        }
        Ok(Some(Derived {
            input_depth: depth,
            parent_depth,
            missing,
        }))
    }
}
