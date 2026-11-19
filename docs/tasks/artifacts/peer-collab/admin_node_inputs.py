"""Unique original authored R0747 combined-program source inputs.

R0748 and later fixtures specialize individual verbs and replace the original
combined request dispatch, target setup and cross-family assertions. Preserve
these hand-written test statements; shared helpers and run logic derive from
R0748. No diff, observation, generated source snapshot or proof is retained.
"""

BUDGETS = r'''// Explicit stored-fixture ceiling and request dimensions. The expected fresh
// reservation matches the reviewed administrative replay policy at the named
// original; these values do not expose or import private server modules.
const FIXTURE_CEILING: BudgetDimensions = BudgetDimensions {
    calls: Some(3),
    input_tokens: Some(6_000),
    output_tokens: Some(6_000),
    wall_clock_seconds: Some(360),
};
const EXPECTED_REPLAY_RESERVATION: BudgetDimensions = BudgetDimensions {
    calls: Some(1),
    input_tokens: Some(2_000),
    output_tokens: Some(2_000),
    wall_clock_seconds: Some(120),
};
'''

VERBS = r'''#[derive(Clone, Copy, Debug)]
enum Verb {
    TokenIssue,
    NodeRevoke,
    Quarantine,
    PlainReplay,
    DuplicateReplay,
    Prune,
    Adjudicate,
}

impl Verb {
    fn kind(self) -> &'static str {
        match self {
            Self::TokenIssue => "node_enroll_token_issue",
            Self::NodeRevoke => "node_revoke",
            Self::Quarantine => "node_command_quarantine",
            Self::PlainReplay => "node_command_replay",
            Self::DuplicateReplay => "node_command_replay_possible_duplicate",
            Self::Prune => "node_inbox_prune",
            Self::Adjudicate => "node_attempt_adjudicate",
        }
    }
    fn mode(self) -> GuardMode {
        if matches!(self, Self::NodeRevoke) {
            GuardMode::Exclusive
        } else {
            GuardMode::Shared
        }
    }
    fn request(self, a: &World, target: &Target) -> (&'static str, Value) {
        let body = json!({"tenant_id":a.tenant,"node_id":target.node});
        match self {
            Self::TokenIssue => (
                "/v1/nodes/enroll-tokens",
                json!({"tenant_id":a.tenant,"node_id":target.node,"host_claim":"controlled.example","ttl_seconds":1800}),
            ),
            Self::NodeRevoke => (
                "/v1/nodes/revoke",
                json!({"tenant_id":a.tenant,"node_id":target.node,"reason":"controlled node certificate revocation"}),
            ),
            Self::Quarantine => (
                "/v1/nodes/quarantine",
                json!({"tenant_id":a.tenant,"node_id":target.node,"command_id":target.command,"reason":"controlled inbox quarantine"}),
            ),
            Self::PlainReplay => (
                "/v1/nodes/replay",
                json!({"tenant_id":a.tenant,"node_id":target.node,"command_id":target.command}),
            ),
            Self::DuplicateReplay => (
                "/v1/nodes/replay",
                json!({"tenant_id":a.tenant,"node_id":target.node,"command_id":target.command,"allow_possible_duplicate":true,"reason":"controlled possible-duplicate fixture authorization"}),
            ),
            Self::Prune => ("/v1/nodes/inbox/prune", {
                let mut body = body;
                body["min_age_seconds"] = json!(60);
                body
            }),
            Self::Adjudicate => (
                "/v1/admin/nodes/ambiguous-attempts/adjudicate",
                json!({"tenant_id":a.tenant,"node_id":target.node,"attempt_id":target.attempt,"verdict":"failed_known","reason":"controlled stored-attempt verdict"}),
            ),
        }
    }
}

'''

TARGET_SETUP = r'''struct Target {
    node: String,
    command: String,
    retained_command: String,
    thread: String,
    attempt: String,
    original_reservation: Option<String>,
}

/// The enrollment/handshake/journal workflows have separate ordinary suites.
/// This fixture supplies their valid stored target state, then administers it
/// only through public HTTP. It performs no provider call and makes no claim
/// that a real node reported the simulated unknown outcome or open attempt.
async fn prepare_target(pool: &PgPool, a: &World, verb: Verb) -> Target {
    let mut target = Target {
        node: reasonbraid_core::NodeId::new().to_string(),
        command: format!("work_{}", uuid::Uuid::now_v7()),
        retained_command: format!("work_{}", uuid::Uuid::now_v7()),
        thread: reasonbraid_core::ThreadId::new().to_string(),
        attempt: format!("patt_{}", uuid::Uuid::now_v7()),
        original_reservation: None,
    };
    if matches!(verb, Verb::TokenIssue) {
        return target; // Token issuance intentionally precedes node enrollment.
    }
    let host = reasonbraid_core::HostId::new().to_string();
    sqlx::query("INSERT INTO hosts(host_id,tenant_id,name) VALUES($1,$2,$3)")
        .bind(&host)
        .bind(&a.tenant)
        .bind("controlled.example")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO nodes(node_id,host_id,tenant_id) VALUES($1,$2,$3)")
        .bind(&target.node)
        .bind(&host)
        .bind(&a.tenant)
        .execute(pool)
        .await
        .unwrap();
    if matches!(verb, Verb::NodeRevoke) {
        let ca = reasonbraid_server::ca::ensure_server_ca(pool)
            .await
            .unwrap();
        let leaf = reasonbraid_server::ca::issue_node_leaf(&ca, &target.node, "controlled.example")
            .unwrap();
        let fingerprint = reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der);
        sqlx::query("INSERT INTO node_certificates(cert_fingerprint,node_id,cert_der,key_der,issued_at,expires_at) VALUES($1,$2,$3,$4,clock_timestamp(),clock_timestamp()+interval '1 hour')")
            .bind(fingerprint).bind(&target.node).bind(leaf.cert_der).bind(leaf.key_der)
            .execute(pool).await.unwrap();
    } else if matches!(verb, Verb::Adjudicate) {
        sqlx::query("INSERT INTO node_ambiguous_attempts(node_id,attempt_id,operation_id,reason,first_reported_at,last_reported_at,report_count) VALUES($1,$2,$3,'controlled unknown outcome',clock_timestamp(),clock_timestamp(),1)")
            .bind(&target.node).bind(&target.attempt).bind(&target.command)
            .execute(pool).await.unwrap();
    } else {
        let ca = Arc::new(
            reasonbraid_server::ca::ensure_server_ca(pool)
                .await
                .unwrap(),
        );
        let state = reasonbraid_server::NodeChannelState::new(pool.clone(), ca);
        let mut payload = json!({"operation":"contribute","command_id":target.command});
        if matches!(verb, Verb::DuplicateReplay) {
            let ceiling = format!("ceil_{}", uuid::Uuid::now_v7());
            reasonbraid_server::create_ceiling(
                pool,
                &ceiling,
                &a.tenant,
                &target.thread,
                &FIXTURE_CEILING,
            )
            .await
            .unwrap();
            let now: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
                .fetch_one(pool)
                .await
                .unwrap();
            let reservation = reasonbraid_server::create_reservation(
                pool,
                &ceiling,
                &a.tenant,
                &target.thread,
                &EXPECTED_REPLAY_RESERVATION,
                chrono::Duration::minutes(10),
                now,
            )
            .await
            .unwrap();
            target.original_reservation = Some(reservation.reference.reservation_id.clone());
            payload["reservation"] = serde_json::to_value(reservation.reference).unwrap();
            // Exact simulated report state; the original remains held even past
            // its ordinary expiry. The controlled replay must buy a NEW hold.
            sqlx::query("UPDATE budget_reservations SET outcome_unknown_at=$2,outcome_unknown_node_id=$3,outcome_unknown_attempt_id=$4 WHERE reservation_id=$1")
                .bind(target.original_reservation.as_ref().unwrap()).bind(now).bind(&target.node).bind(&target.attempt)
                .execute(pool).await.unwrap();
        }
        state
            .enqueue(
                &target.node,
                &target.command,
                &a.tenant,
                &target.thread,
                &payload,
            )
            .await
            .unwrap();
        match verb {
            Verb::PlainReplay | Verb::DuplicateReplay => {
                let reason = if matches!(verb, Verb::DuplicateReplay) {
                    "dead-lettered: retry_requires_authorization"
                } else {
                    "controlled quarantine"
                };
                sqlx::query("UPDATE node_inbox SET quarantined_at=clock_timestamp(),quarantine_reason=$3 WHERE node_id=$1 AND command_id=$2")
                    .bind(&target.node).bind(&target.command).bind(reason)
                    .execute(pool).await.unwrap();
            }
            Verb::Prune => {
                sqlx::query("UPDATE node_inbox SET acknowledged_at=clock_timestamp()-interval '2 minutes' WHERE node_id=$1 AND command_id=$2")
                    .bind(&target.node).bind(&target.command).execute(pool).await.unwrap();
                state
                    .enqueue(
                        &target.node,
                        &target.retained_command,
                        &a.tenant,
                        &target.thread,
                        &json!({"operation":"contribute","command_id":target.retained_command}),
                    )
                    .await
                    .unwrap();
                sqlx::query("UPDATE node_inbox SET acknowledged_at=clock_timestamp()-interval '2 minutes',quarantined_at=clock_timestamp()-interval '2 minutes',quarantine_reason='retained quarantine evidence' WHERE node_id=$1 AND command_id=$2")
                    .bind(&target.node).bind(&target.retained_command).execute(pool).await.unwrap();
            }
            _ => {}
        }
    }
    target
}

'''

DOMAIN_ROWS = r'''    let target = json!({
        "nodes":rows(pool,"SELECT to_jsonb(n) FROM nodes n WHERE node_id=$1",&t.node).await?,
        "tokens":rows(pool,"SELECT to_jsonb(t) FROM node_enrollment_tokens t WHERE node_id=$1 ORDER BY token_id",&t.node).await?,
        "certificates":rows(pool,"SELECT to_jsonb(c) FROM node_certificates c WHERE node_id=$1 ORDER BY cert_fingerprint",&t.node).await?,
        "inbox":rows(pool,"SELECT to_jsonb(i) FROM node_inbox i WHERE node_id=$1 ORDER BY command_id",&t.node).await?,
        "cursor":rows(pool,"SELECT to_jsonb(c) FROM node_inbox_cursors c WHERE node_id=$1",&t.node).await?,
        "attempts":rows(pool,"SELECT to_jsonb(a) FROM node_ambiguous_attempts a WHERE node_id=$1 ORDER BY attempt_id",&t.node).await?,
        "ceilings":rows(pool,"SELECT to_jsonb(c) FROM budget_ceilings c WHERE thread_id=$1 ORDER BY ceiling_id",&t.thread).await?,
        "reservations":rows(pool,"SELECT to_jsonb(r) FROM budget_reservations r WHERE thread_id=$1 ORDER BY reservation_id",&t.thread).await?,
    });
'''

CHECKS = r'''fn check_applied(verb: Verb, t: &Target, before: &Snapshot, after: &Snapshot, reply: &Reply) {
    let record = &after.admissions[0];
    let effect = &after.effects[0];
    assert_eq!(effect["operation"]["node_id"], t.node);
    assert_eq!(before.target["nodes"], after.target["nodes"]);
    assert_eq!(before.target["ceilings"], after.target["ceilings"]);
    match verb {
        Verb::TokenIssue => {
            let token = only_row(&after.target, "tokens");
            assert!(before.target["tokens"].as_array().unwrap().is_empty());
            assert_eq!(token["token_id"], reply.2["token_id"]);
            assert_eq!(token["nonce"], reply.2["nonce"]);
            assert_eq!(token["issued_under"], record["record_id"]);
            assert_eq!(token["host_claim"], "controlled.example");
            assert_eq!(token["tenant_id"], record["tenant_id"]);
            assert!(token["used_at"].is_null() && token["superseded_at"].is_null());
            assert!(effect["submitted_reason"].is_null());
        }
        Verb::NodeRevoke => {
            let mut old = only_row(&before.target, "certificates").clone();
            let new = only_row(&after.target, "certificates");
            assert!(old["revoked_at"].is_null() && new["revoked_at"].is_string());
            assert_eq!(new["revoked_at"], record["decided_at"]);
            old["revoked_at"] = new["revoked_at"].clone();
            assert_eq!(&old, new);
            assert_eq!(reply.2["revoked_certificates"], 1);
        }
        Verb::Quarantine => {
            let mut old = only_row(&before.target, "inbox").clone();
            let new = only_row(&after.target, "inbox");
            assert!(old["quarantined_at"].is_null() && new["quarantined_at"].is_string());
            assert_eq!(new["quarantined_at"], record["decided_at"]);
            assert_eq!(new["quarantine_reason"], "controlled inbox quarantine");
            old["quarantined_at"] = new["quarantined_at"].clone();
            old["quarantine_reason"] = new["quarantine_reason"].clone();
            assert_eq!(&old, new);
        }
        Verb::PlainReplay | Verb::DuplicateReplay => {
            let old = only_row(&before.target, "inbox");
            let new = only_row(&after.target, "inbox");
            assert!(!old["quarantined_at"].is_null());
            assert!(new["quarantined_at"].is_null() && new["quarantine_reason"].is_null());
            assert!(new["cursor"].as_i64().unwrap() > old["cursor"].as_i64().unwrap());
            assert_eq!(new["decided_at"], record["decided_at"]);
            assert_eq!(
                only_row(&after.target, "cursor")["high_water"],
                new["cursor"]
            );
            for key in [
                "node_id",
                "command_id",
                "tenant_id",
                "thread_id",
                "authz_ref",
                "acknowledged_at",
                "offered_at",
            ] {
                assert_eq!(old[key], new[key], "{key}");
            }
            assert_eq!(
                new["revocation_epoch"],
                epoch_of(after, new["tenant_id"].as_str().unwrap())
            );
            if matches!(verb, Verb::DuplicateReplay) {
                let original = t.original_reservation.as_ref().unwrap();
                let fresh = reply.2["reservation_id"].as_str().unwrap();
                assert_ne!(fresh, original);
                assert_eq!(new["payload"]["allow_possible_duplicate"], true);
                assert_eq!(new["payload"]["reservation"]["reservation_id"], fresh);
                let rows = after.target["reservations"].as_array().unwrap();
                assert_eq!(rows.len(), 2);
                let retained = rows
                    .iter()
                    .find(|r| r["reservation_id"] == *original)
                    .unwrap();
                assert_eq!(retained, only_row(&before.target, "reservations"));
                let fresh = rows.iter().find(|r| r["reservation_id"] == fresh).unwrap();
                assert_eq!(fresh["status"], "active");
                assert_eq!(fresh["tenant_id"], record["tenant_id"]);
                assert_eq!(fresh["thread_id"], t.thread);
                assert_eq!(fresh["ceiling_id"], retained["ceiling_id"]);
                assert_eq!(
                    fresh["dimensions"],
                    serde_json::to_value(EXPECTED_REPLAY_RESERVATION).unwrap()
                );
            } else {
                assert_eq!(old["payload"], new["payload"]);
                assert!(effect["submitted_reason"].is_null());
            }
        }
        Verb::Prune => {
            let old = before.target["inbox"].as_array().unwrap();
            assert_eq!(old.len(), 2);
            let retained = only_row(&after.target, "inbox");
            assert_eq!(retained["command_id"], t.retained_command);
            assert_eq!(
                retained,
                old.iter()
                    .find(|r| r["command_id"] == t.retained_command)
                    .unwrap()
            );
            assert_eq!(reply.2["deleted"], 1);
            assert_eq!(reply.2["deleted_delivered"], 1);
            assert_eq!(reply.2["deleted_expired"], 0);
            assert_eq!(reply.2["deleted_revoked"], 0);
            assert_eq!(reply.2["before"], 2);
            assert_eq!(reply.2["after"], 1);
            assert_eq!(before.target["cursor"], after.target["cursor"]);
            assert!(effect["submitted_reason"].is_null());
        }
        Verb::Adjudicate => {
            let mut old = only_row(&before.target, "attempts").clone();
            let new = only_row(&after.target, "attempts");
            assert!(old["operator_verdict"].is_null());
            assert_eq!(new["operator_verdict"], "failed_known");
            assert_eq!(new["operator_record"], record["record_id"]);
            assert_eq!(new["adjudicated_at"], record["decided_at"]);
            assert!(new["closed_at"].is_null());
            assert_eq!(reply.2["applied_by_node"], false);
            for key in [
                "operator_verdict",
                "operator_record",
                "operator_reason",
                "adjudicated_at",
            ] {
                old[key] = new[key].clone();
            }
            assert_eq!(&old, new);
            assert_eq!(effect["operation"]["attempt_id"], t.attempt);
        }
    }
    if matches!(
        verb,
        Verb::Quarantine | Verb::PlainReplay | Verb::DuplicateReplay
    ) {
        assert_eq!(effect["operation"]["command_id"], t.command);
    }
    for field in [
        "tokens",
        "certificates",
        "inbox",
        "cursor",
        "attempts",
        "reservations",
    ] {
        let changed = match verb {
            Verb::TokenIssue => field == "tokens",
            Verb::NodeRevoke => field == "certificates",
            Verb::Quarantine | Verb::Prune => field == "inbox",
            Verb::PlainReplay => matches!(field, "inbox" | "cursor"),
            Verb::DuplicateReplay => matches!(field, "inbox" | "cursor" | "reservations"),
            Verb::Adjudicate => field == "attempts",
        };
        if !changed {
            assert_eq!(
                before.target[field], after.target[field],
                "unaffected {field}"
            );
        }
    }
}

'''
