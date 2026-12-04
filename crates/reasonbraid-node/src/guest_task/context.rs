//! Opt-in version2 context task DATA. The legacy runtime rejects this envelope.
use super::{
    GUEST_TASK_PROFILE, MAX_TASK_OBJECTIVE_BYTES, MAX_TASK_PAYLOAD_BYTES, MAX_TASK_ROLE_BYTES,
    MAX_TASK_SUBJECT_BYTES,
};
use crate::{ThreadContext, ThreadContextEvent};
use chrono::{DateTime, Utc};
use reasonbraid_adapter::RunRequest;
use reasonbraid_core::{AgentRoleId, EventId, TenantId, ThreadId, WorkItem, WorkKind};
use serde::Serialize;
use serde_json::Value;
use std::io::{self, Write};

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "unsupported bounded guest context task intent",
    )
}
#[derive(Serialize)]
struct Work<'a> {
    kind: &'static str,
    agent_role: &'a str,
    subject: &'a str,
    objective: &'a str,
    target_event_id: Option<&'a str>,
}
#[derive(Serialize)]
struct Context<'a> {
    tenant_id: TenantId,
    thread_id: ThreadId,
    reader_id: AgentRoleId,
    lease_epoch: i64,
    through_version: i64,
    events: &'a [ThreadContextEvent],
}
#[derive(Serialize)]
struct Envelope<'a> {
    kind: &'static str,
    profile: &'static str,
    version: u8,
    work: Work<'a>,
    context: Context<'a>,
}
struct Bytes(Vec<u8>);
impl Write for Bytes {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_TASK_PAYLOAD_BYTES - self.0.len() {
            return Err(refused());
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Bounded cloneable intent and visible context DATA, not an original root or
/// proof of admission, provenance, continued inspection or provider permission.
/// No legacy Task/Worker entry accepts this version2 request. Its future owning
/// integration must bind the actual Node/context origin and original command.
#[derive(Clone)]
pub struct GuestTaskContextRun {
    payload: Value,
    encoded: Vec<u8>,
    deadline: DateTime<Utc>,
    context: ThreadContext,
}
impl std::fmt::Debug for GuestTaskContextRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskContextRun { bounded untrusted content omitted }")
    }
}
impl GuestTaskContextRun {
    pub fn from_work(
        work: &WorkItem,
        context: &ThreadContext,
        deadline: DateTime<Utc>,
    ) -> io::Result<Self> {
        if work.agent_role.len() > MAX_TASK_ROLE_BYTES
            || work.subject.len() > MAX_TASK_SUBJECT_BYTES
            || work.objective.len() > MAX_TASK_OBJECTIVE_BYTES
            || work.agent_role != context.reader_id().to_string()
        {
            return Err(refused());
        }
        let kind = match work.kind {
            WorkKind::Contribute if work.target_event_id.is_none() => "contribute",
            WorkKind::Revise => {
                let target = work.target_event_id.as_deref().ok_or_else(refused)?;
                let id = target.parse::<EventId>().map_err(|_| refused())?;
                if target != id.to_string() {
                    return Err(refused());
                }
                let challenge = context
                    .events()
                    .iter()
                    .find(|e| e.event_id() == id)
                    .ok_or_else(refused)?;
                if challenge.event_type() != "thread.challenge_posted"
                    || challenge
                        .body()
                        .get("content")
                        .and_then(Value::as_str)
                        .is_none()
                {
                    return Err(refused());
                }
                let contribution = challenge
                    .body()
                    .get("target_event_id")
                    .and_then(Value::as_str)
                    .and_then(|id| id.parse::<EventId>().ok())
                    .ok_or_else(refused)?;
                let contribution = context
                    .events()
                    .iter()
                    .find(|e| e.event_id() == contribution)
                    .ok_or_else(refused)?;
                if contribution.event_type() != "thread.contribution_submitted"
                    || contribution
                        .body()
                        .get("content")
                        .and_then(Value::as_str)
                        .is_none()
                {
                    return Err(refused());
                }
                "revise"
            }
            _ => return Err(refused()),
        };
        let envelope = Envelope {
            kind: "guest_task",
            profile: GUEST_TASK_PROFILE,
            version: 2,
            work: Work {
                kind,
                agent_role: &work.agent_role,
                subject: &work.subject,
                objective: &work.objective,
                target_event_id: work.target_event_id.as_deref(),
            },
            context: Context {
                tenant_id: context.tenant_id(),
                thread_id: context.thread_id(),
                reader_id: context.reader_id(),
                lease_epoch: context.lease_epoch(),
                through_version: context.last_version(),
                events: context.events(),
            },
        };
        let mut encoded = Bytes(Vec::new());
        serde_json::to_writer(&mut encoded, &envelope).map_err(|_| refused())?;
        let payload = serde_json::from_slice(&encoded.0).map_err(|_| refused())?;
        Ok(Self {
            payload,
            encoded: encoded.0,
            deadline,
            context: context.clone(),
        })
    }
    pub fn encoded_payload(&self) -> &[u8] {
        &self.encoded
    }
    pub fn deadline(&self) -> DateTime<Utc> {
        self.deadline
    }
    pub fn context(&self) -> &ThreadContext {
        &self.context
    }
    pub fn request(&self) -> RunRequest {
        RunRequest {
            payload: self.payload.clone(),
            deadline: Some(self.deadline.into()),
            budget_hint: None,
        }
    }
    /// Exact work DATA comparison only; reservation/retry metadata and original
    /// journal, context origin, budget and execution custody are not established.
    pub fn matches_work_data(&self, work: &WorkItem) -> bool {
        let kind = match work.kind {
            WorkKind::Contribute => "contribute",
            WorkKind::Revise => "revise",
        };
        let data = &self.payload["work"];
        data["kind"].as_str() == Some(kind)
            && data["agent_role"].as_str() == Some(work.agent_role.as_str())
            && data["subject"].as_str() == Some(work.subject.as_str())
            && data["objective"].as_str() == Some(work.objective.as_str())
            && match work.target_event_id.as_deref() {
                Some(target) => data["target_event_id"].as_str() == Some(target),
                None => data["target_event_id"].is_null(),
            }
    }
}
