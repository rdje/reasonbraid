//! Test fixtures issue site authority only through the deployment-controlled service.
use std::time::Duration;

use reasonbraid_core::{GrantSubject, UtcTimestamp};
use reasonbraid_server::site_authority::{self as site, Action, Reason, Scope};
use sqlx::PgPool;

/// Every site capability. Each test binary compiles this module separately, so
/// a suite that provisions one named action rather than the whole set leaves
/// this unreferenced in its own crate.
#[allow(dead_code)]
pub const ALL: &[Action] = &[
    Action::RegistryInspect,
    Action::AdapterAllow,
    Action::AdapterRevoke,
    Action::RegionDeclare,
    Action::RegionPair,
    Action::RegionUnpair,
    Action::HostPlace,
    Action::EvidenceExpire,
    Action::WorkflowRegister,
    Action::PolicyRegister,
];

pub async fn provision(pool: &PgPool, principal: &str, actions: &[Action]) -> (String, String) {
    let subject = if principal.starts_with("hpr_") {
        GrantSubject::Human(principal.parse().unwrap())
    } else {
        GrantSubject::Role(principal.parse().unwrap())
    };
    let now = UtcTimestamp::now();
    let scope = Scope {
        actions: actions.to_vec(),
        valid_from: now
            .checked_sub_duration(Duration::from_secs(2 * 60 * 60))
            .unwrap(),
        expires_at: now
            .checked_add_duration(Duration::from_secs(4 * 60 * 60))
            .unwrap(),
    };
    let reason = Reason::new("explicit operator-issued HTTP test authority").unwrap();
    let boundary = site::issue_boundary(pool, &scope, &reason).await.unwrap();
    let boundary_id = boundary.result["boundary_id"].as_str().unwrap().to_owned();
    let grant = site::issue_grant(pool, &boundary_id, &subject, &scope, &reason)
        .await
        .unwrap();
    (
        boundary_id,
        grant.result["grant_id"].as_str().unwrap().to_owned(),
    )
}
