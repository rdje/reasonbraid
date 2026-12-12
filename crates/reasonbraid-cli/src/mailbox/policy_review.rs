//! Host-local review evidence for an exact Codex stop and project task.

use super::{
    role_mailbox,
    session::{
        policy_stop_id, read_review_turn, verify_pairing, Pairing, PolicyStopError, ReviewTurn,
    },
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, PrincipalRef, StateFile};
use reasonbraid_core::{AgentRoleId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewFinding {
    LikelyFalsePositive,
    Inconclusive,
    SupportsStop,
}

pub enum PolicyReviewAction<'a> {
    Observe {
        peer: &'a str,
        turn: &'a str,
        wait_seconds: Option<u16>,
    },
    Status,
    Record {
        case: &'a str,
        finding: ReviewFinding,
        reason: &'a str,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    sequence: u64,
    finding: ReviewFinding,
    reason: String,
    recorded_at_ms: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PriorFinding {
    case_id: String,
    finding: ReviewFinding,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Case {
    case_id: String,
    sequence: u64,
    task: String,
    peer: AgentRoleId,
    thread_id: String,
    #[serde(default, skip_serializing_if = "PolicyStopError::is_legacy")]
    error: PolicyStopError,
    observed_at_ms: i64,
    completed_at_unix_s: Option<i64>,
    prior: Option<PriorFinding>,
    findings: Vec<Finding>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    version: u8,
    sequence: u64,
    #[serde(deserialize_with = "crate::state_store::unique_map")]
    cases: BTreeMap<String, Case>,
}

fn bounded_text(value: &str, max_bytes: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_bytes
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn canonical_uuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value)
}

impl Ledger {
    fn read(bytes: Option<Vec<u8>>) -> Result<Self, CliError> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                version: 1,
                sequence: 0,
                cases: BTreeMap::new(),
            });
        };
        let invalid = || CliError::state("The stored policy review ledger is invalid.".into());
        let ledger: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        let mut by_id = BTreeMap::new();
        let mut sequences = BTreeSet::new();
        if ledger.version != 1
            || ledger.cases.iter().any(|(turn, case)| {
                !canonical_uuid(turn)
                    || !canonical_uuid(&case.thread_id)
                    || !canonical_uuid(&case.case_id)
                    || by_id.insert(case.case_id.as_str(), case).is_some()
                    || case.sequence == 0
                    || case.sequence > ledger.sequence
                    || !sequences.insert(case.sequence)
                    || !bounded_text(&case.task, 128)
                    || case
                        .findings
                        .windows(2)
                        .any(|pair| pair[0].sequence >= pair[1].sequence)
                    || case.findings.iter().any(|finding| {
                        finding.sequence <= case.sequence
                            || finding.sequence > ledger.sequence
                            || !sequences.insert(finding.sequence)
                            || !bounded_text(&finding.reason, 1024)
                    })
            })
        {
            return Err(invalid());
        }
        if ledger.cases.values().any(|case| {
            case.prior.as_ref().is_some_and(|prior| {
                !by_id.get(prior.case_id.as_str()).is_some_and(|previous| {
                    previous.task == case.task
                        && previous.findings.iter().any(|finding| {
                            finding.sequence < case.sequence && finding.finding == prior.finding
                        })
                })
            })
        }) {
            return Err(invalid());
        }
        Ok(ledger)
    }

    fn publish(&self, writer: &MailboxRecord) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self)
            .map_err(|_| CliError::state("Could not encode the policy review ledger.".into()))?;
        writer.publish(&bytes)
    }

    fn next_sequence(&self) -> Result<u64, CliError> {
        self.sequence.checked_add(1).ok_or_else(|| {
            CliError::state("The policy review ledger sequence is exhausted.".into())
        })
    }

    fn prior_finding(&self, task: &str) -> Option<PriorFinding> {
        self.cases
            .values()
            .filter(|case| case.task == task)
            .filter_map(|case| case.findings.last().map(|finding| (case, finding)))
            .max_by_key(|(_, finding)| finding.sequence)
            .map(|(case, finding)| PriorFinding {
                case_id: case.case_id.clone(),
                finding: finding.finding,
            })
    }
}

fn observe(
    path: &Path,
    task: &str,
    turn: &str,
    pairing: &Pairing,
    error: PolicyStopError,
    completed_at_unix_s: Option<i64>,
) -> Result<(Ledger, bool), CliError> {
    let writer = MailboxRecord::open(path)?;
    let mut ledger = Ledger::read(writer.load()?)?;
    if let Some(case) = ledger.cases.get(turn) {
        if case.task != task || case.peer != pairing.role_id || case.thread_id != pairing.thread_id
        {
            return Err(CliError::usage(
                "This turn already has a case under a different task or pairing.".into(),
            ));
        }
        if case.error != error {
            return Err(CliError::state(
                "The typed error for this review case changed.".into(),
            ));
        }
        return Ok((ledger, false));
    }
    let prior = ledger.prior_finding(task);
    let sequence = ledger.next_sequence()?;
    ledger.cases.insert(
        turn.into(),
        Case {
            case_id: Uuid::now_v7().to_string(),
            sequence,
            task: task.into(),
            peer: pairing.role_id,
            thread_id: pairing.thread_id.clone(),
            error,
            observed_at_ms: UtcTimestamp::now().unix_millis(),
            completed_at_unix_s,
            prior,
            findings: Vec::new(),
        },
    );
    ledger.sequence = sequence;
    ledger.publish(&writer)?;
    Ok((ledger, true))
}

fn record(
    path: &Path,
    task: &str,
    case_id: &str,
    finding: ReviewFinding,
    reason: &str,
) -> Result<Ledger, CliError> {
    if !canonical_uuid(case_id) || !bounded_text(reason, 1024) {
        return Err(CliError::usage(
            "Supply a case UUID and a single-line reason of 1 to 1024 bytes.".into(),
        ));
    }
    let writer = MailboxRecord::open(path)?;
    let mut ledger = Ledger::read(writer.load()?)?;
    let sequence = ledger.next_sequence()?;
    let case = ledger
        .cases
        .values_mut()
        .find(|case| case.case_id == case_id && case.task == task)
        .ok_or_else(|| {
            CliError::usage(
                "Choose a case from policy-review status for this project and task.".into(),
            )
        })?;
    if case
        .findings
        .last()
        .is_some_and(|current| current.finding == finding && current.reason == reason)
    {
        return Ok(ledger);
    }
    case.findings.push(Finding {
        sequence,
        finding,
        reason: reason.into(),
        recorded_at_ms: UtcTimestamp::now().unix_millis(),
    });
    ledger.sequence = sequence;
    ledger.publish(&writer)?;
    Ok(ledger)
}

fn review_path(cfg: &Config, api: &ApiClient, observer: &PrincipalRef, project: &str) -> PathBuf {
    let scope = format!(
        "{:x}",
        Sha256::digest(json!([api.base, observer.id, project]).to_string())
    );
    cfg.state_dir.join("policy-reviews").join(scope)
}

#[derive(Serialize)]
pub(super) struct ReviewCaseLink {
    project: String,
    task: String,
    case_id: String,
}

pub(super) fn review_links(
    cfg: &Config,
    api: &ApiClient,
    observer: &PrincipalRef,
    pairing: &Pairing,
    project: &str,
) -> Result<BTreeMap<String, ReviewCaseLink>, CliError> {
    if !bounded_text(project, 128) {
        return Err(CliError::usage(
            "Supply a single-line review project identifier of 1 to 128 bytes.".into(),
        ));
    }
    let path = review_path(cfg, api, observer, project);
    let ledger = Ledger::read(MailboxRecord::read_current(&path)?)?;
    Ok(ledger
        .cases
        .into_iter()
        .filter(|(_, case)| case.peer == pairing.role_id && case.thread_id == pairing.thread_id)
        .map(|(turn, case)| {
            (
                policy_stop_id(api, case.peer, &case.thread_id, &turn),
                ReviewCaseLink {
                    project: project.to_owned(),
                    task: case.task,
                    case_id: case.case_id,
                },
            )
        })
        .collect())
}

fn case_receipt(api: &ApiClient, turn: &str, case: &Case) -> Value {
    let finding = case.findings.last().map(|review| review.finding);
    json!({
        "case_id": case.case_id,
        "stop_id": policy_stop_id(api, case.peer, &case.thread_id, turn),
        "state": if finding.is_some() { "reviewed" } else { "needs_operator_review" },
        "error": case.error,
        "observed_at_ms": case.observed_at_ms,
        "completed_at_unix_s": case.completed_at_unix_s,
        "finding": finding,
        "prior": case.prior,
    })
}

async fn observe_turn(
    pairing: &Pairing,
    turn: &str,
    wait_seconds: Option<u16>,
) -> Result<Option<ReviewTurn>, CliError> {
    let Some(seconds) = wait_seconds else {
        return read_review_turn(pairing, turn).await.map(Some);
    };
    let watch = async {
        loop {
            match read_review_turn(pairing, turn).await? {
                ReviewTurn::NotListed | ReviewTurn::InProgress => {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
                terminal => return Ok(terminal),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(u64::from(seconds)), watch)
        .await
        .ok()
        .transpose()
}

/// Observe or review cases under one saved coordinator's stable project label.
pub async fn run_policy_review(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    project: &str,
    task: &str,
    action: PolicyReviewAction<'_>,
    explicit_server: bool,
) -> Result<String, CliError> {
    if !bounded_text(project, 128) || !bounded_text(task, 128) {
        return Err(CliError::usage(
            "Supply single-line project and task identifiers of 1 to 128 bytes each.".into(),
        ));
    }
    if selected_role.is_some_and(|name| !state.principals.contains_key(name)) {
        return Err(CliError::usage(
            "Choose a saved coordinator role name with --as.".into(),
        ));
    }
    let (api, observer) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = review_path(cfg, &api, &observer, project);
    let reply = match action {
        PolicyReviewAction::Observe {
            peer,
            turn,
            wait_seconds,
        } => {
            if !canonical_uuid(turn) {
                return Err(CliError::usage("Supply the exact Codex turn UUID.".into()));
            }
            let pairing = Pairing::read()?;
            verify_pairing(&api, &observer, peer, &pairing).await?;
            match observe_turn(&pairing, turn, wait_seconds).await? {
                Some(ReviewTurn::PolicyStop(error, completed_at)) => {
                    let (ledger, created) =
                        observe(&path, task, turn, &pairing, error, completed_at)?;
                    json!({"project": project, "task": task, "created": created, "case": case_receipt(&api, turn, &ledger.cases[turn])})
                }
                Some(ReviewTurn::Ended) if wait_seconds.is_some() => {
                    json!({"project": project, "task": task, "created": false, "state": "ended_without_policy_stop"})
                }
                None => {
                    json!({"project": project, "task": task, "created": false, "state": "watch_expired"})
                }
                Some(ReviewTurn::NotListed) => {
                    return Err(CliError::usage(
                        "Choose a turn from the latest 20 turns on the paired session.".into(),
                    ));
                }
                Some(ReviewTurn::InProgress | ReviewTurn::Ended) => {
                    return Err(CliError::usage(
                        "A review case requires a failed turn with a supported typed policy stop."
                            .into(),
                    ));
                }
            }
        }
        PolicyReviewAction::Status => {
            let ledger = Ledger::read(MailboxRecord::read(&path)?)?;
            let mut cases: Vec<_> = ledger
                .cases
                .iter()
                .filter(|(_, case)| case.task == task)
                .collect();
            cases.sort_by_key(|(_, case)| case.sequence);
            let receipts: Vec<_> = cases
                .into_iter()
                .map(|(turn, case)| case_receipt(&api, turn, case))
                .collect();
            json!({"project": project, "task": task, "cases": receipts})
        }
        PolicyReviewAction::Record {
            case,
            finding,
            reason,
        } => {
            let ledger = record(&path, task, case, finding, reason)?;
            let (turn, case) = ledger
                .cases
                .iter()
                .find(|(_, entry)| entry.case_id == case)
                .expect("recorded review case");
            json!({"project": project, "task": task, "case": case_receipt(&api, turn, case)})
        }
    };
    crate::or_json(&reply, true)
}
