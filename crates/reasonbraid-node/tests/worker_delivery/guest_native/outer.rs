//! Native original owners plus independent trusted-host fixture-goal proof.
//! The goal is exact POST acceptance at our owned sink, not guest/model success.
use super::*;
use reasonbraid_node::{ActiveHostTurn, HostTurnOutcome, UncertainHostTurn};

pub(super) fn mode(clock: Option<&str>) -> Option<bool> {
    match clock {
        Some("outer-known") => Some(false),
        Some("outer-late") => Some(true),
        _ => None,
    }
}

pub(super) fn host_goal(state: &Value, digest: &str) -> bool {
    let Some(requests) = state["requests"].as_array() else {
        return false;
    };
    if state["threads_consumed"] != true || state["handler_errors"] != 0 || requests.len() != 1 {
        return false;
    }
    let request = &requests[0];
    request["method"] == "POST"
        && request["tls"] == "TLSv1.3"
        && request["body_sha256"] == digest
        && request["credential_in_body"] == false
        && [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ]
        .iter()
        .all(|key| request[key] == true)
}

enum Owner {
    Active(ActiveHostTurn),
    Uncertain(UncertainHostTurn),
}

pub(super) struct Pending {
    owner: Owner,
    scope: String,
    attempt: String,
    minimum_seconds: u64,
}
impl Pending {
    pub(super) async fn prepare(
        active: ActiveHostTurn,
        late: bool,
        node: &Node,
        local: &LocalBudget,
        reservation: &BudgetDimensions,
    ) -> Self {
        let scope = active.scope().scope_id.clone();
        let attempt = active.scope().attempt_id.clone();
        let elapsed = active.elapsed();
        let mut minimum_seconds = elapsed.as_secs() + u64::from(elapsed.subsec_nanos() != 0);
        let owner = if late {
            let mut uncertain = active
                .prepare_uncertainty("independent host fixture-goal observation outstanding".into())
                .unwrap();
            uncertain.record().await.unwrap();
            let first = node.journal().attempt_summary(&attempt).await.unwrap();
            assert_eq!(first.status, "outcome_unknown");
            let evidence: Value = serde_json::from_str(first.evidence.as_ref().unwrap()).unwrap();
            assert_eq!(evidence["host_scope_id"], scope);
            assert_eq!(
                evidence["reason"],
                "independent host fixture-goal observation outstanding"
            );
            assert_eq!(local.consumed().await, *reservation);
            assert!(node.journal().pending_events().await.unwrap().is_empty());
            assert!(node
                .journal()
                .host_turn_finalization(&scope)
                .await
                .unwrap()
                .is_none());
            // A known native inner call/clean exit does not settle an unverified
            // outer goal. This actual wait must remain in the original clock.
            tokio::time::sleep(Duration::from_millis(1100)).await;
            minimum_seconds += 1;
            uncertain.record().await.unwrap();
            let repeated = node.journal().attempt_summary(&attempt).await.unwrap();
            assert_eq!(repeated.evidence, first.evidence);
            assert_eq!(repeated.updated_at, first.updated_at);
            assert_eq!(
                node.journal()
                    .attempt_history(&attempt)
                    .await
                    .unwrap()
                    .iter()
                    .filter(|entry| entry.to_status == "outcome_unknown")
                    .count(),
                1
            );
            Owner::Uncertain(uncertain)
        } else {
            Owner::Active(active)
        };
        Self {
            owner,
            scope,
            attempt,
            minimum_seconds,
        }
    }

    pub(super) async fn resolve(self, node: &Node, local: &LocalBudget) {
        // Called only after actual original source/guest/VM/TLS cleanup and
        // independent trusted sink validation. No console text is an outcome.
        let outcome = HostTurnOutcome::Completed {
            content: "trusted host verified exactly one original canonical TLS POST".into(),
        };
        let late = matches!(&self.owner, Owner::Uncertain(_));
        let mut finishing = match self.owner {
            Owner::Active(active) => active.prepare_finish(outcome).unwrap(),
            Owner::Uncertain(uncertain) => uncertain.prepare_resolution(outcome).unwrap(),
        };
        assert!(finishing.whole_turn_seconds() >= self.minimum_seconds.max(1));
        assert!(!finishing.locally_settled() && finishing.receipt().is_none());
        if late {
            let before = node.journal().attempt_summary(&self.attempt).await.unwrap();
            let held = local.consumed().await;
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            sqlx::query("CREATE TRIGGER reject_native_outer_link BEFORE INSERT ON host_turn_finalizations BEGIN SELECT RAISE(FAIL,'labeled native outer terminal fault'); END")
                .execute(&db).await.unwrap();
            assert!(finishing.finish().await.is_err());
            assert!(!finishing.locally_settled() && finishing.receipt().is_none());
            assert_eq!(local.consumed().await, held);
            assert!(node
                .journal()
                .host_turn_finalization(&self.scope)
                .await
                .unwrap()
                .is_none());
            assert!(node.journal().pending_events().await.unwrap().is_empty());
            let after = node.journal().attempt_summary(&self.attempt).await.unwrap();
            assert_eq!(after.status, before.status);
            assert_eq!(after.evidence, before.evidence);
            assert_eq!(after.updated_at, before.updated_at);
            sqlx::query("DROP TRIGGER reject_native_outer_link")
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
        let first = finishing.finish().await.unwrap().clone();
        assert!(finishing.locally_settled());
        assert_eq!(first.scope_id(), self.scope);
        assert_eq!(first.attempt_id(), self.attempt);
        assert_eq!(first.measured().calls, Some(1));
        assert_eq!(first.measured().input_tokens, Some(1));
        assert_eq!(first.measured().output_tokens, Some(1));
        assert_eq!(
            first.measured().wall_clock_seconds,
            Some(finishing.whole_turn_seconds())
        );
        let stored = node
            .journal()
            .host_turn_finalization(&self.scope)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.event().event_id, first.event().event_id);
        assert_eq!(stored.event().payload, first.event().payload);
        assert_eq!(local.consumed().await, stored.charge());
        assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
        let history = node.journal().attempt_history(&self.attempt).await.unwrap();
        let last = history.last().unwrap();
        assert_eq!(last.to_status, "completed");
        assert_eq!(
            last.from_status,
            if late {
                "outcome_unknown"
            } else {
                "dispatched"
            }
        );
        let before = local.consumed().await;
        let repeated = finishing.finish().await.unwrap();
        assert_eq!(repeated.event().event_id, first.event().event_id);
        assert_eq!(repeated.recorded_at(), first.recorded_at());
        assert_eq!(local.consumed().await, before);
        assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
        assert_eq!(
            node.journal()
                .attempt_history(&self.attempt)
                .await
                .unwrap()
                .len(),
            history.len()
        );
        println!("native original outer late={late}: actual Completed inner1/1/1, independent host TLS-POST fixture goal after source/VM/TLS cleanup, original seconds={}, one durable terminal/event then original local settlement once; no guest/model goal or real-provider claim", first.whole_turn_seconds());
    }
}

#[test]
fn host_goal_refuses_wrong_body_or_unconsumed_sink() {
    let state = json!({"threads_consumed":true,"handler_errors":0,"requests":[{
        "method":"POST","tls":"TLSv1.3","body_sha256":"original",
        "credential_in_body":false,"path_matches":true,"host_matches":true,
        "content_type_matches":true,"authorization_matches":true}]});
    assert!(host_goal(&state, "original"));
    assert!(!host_goal(&state, "different"));
    let mut invalid = state.clone();
    invalid["threads_consumed"] = json!(false);
    assert!(!host_goal(&invalid, "original"));
    let mut invalid = state;
    invalid["requests"][0]["authorization_matches"] = json!(false);
    assert!(!host_goal(&invalid, "original"));
}

#[tokio::test]
#[ignore = "actual original VM/source/TLS and independent trusted-host fixture-goal known/late proof; calibrated runtime required"]
async fn bound_native_outer_known_and_late_resolution() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if super::outer::mode(Some(&mode)).is_some() => native_exchange(Some(&mode)).await,
        Err(_) => {
            for mode in ["outer-known", "outer-late"] {
                native_clock_arm(
                    "outer::bound_native_outer_known_and_late_resolution",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed original outer proof arm required"),
    }
}

pub(super) async fn refuse_unresolved(
    uncertain: UncertainHostTurn,
    node: &Node,
    local: &LocalBudget,
    reservation: &BudgetDimensions,
    scope: &str,
    attempt: &str,
) {
    let first = node.journal().attempt_summary(attempt).await.unwrap();
    assert_eq!(first.status, "outcome_unknown");
    let history = node.journal().attempt_history(attempt).await.unwrap();
    let mut finishing = uncertain
        .prepare_resolution(HostTurnOutcome::FailedKnown {
            reason: "trusted host deliberately stopped its local fixture goal".into(),
        })
        .unwrap();
    let seconds = finishing.whole_turn_seconds();
    for _ in 0..2 {
        let error = finishing.finish().await.unwrap_err();
        assert!(error.to_string().contains("host calls remain unresolved"));
        assert!(!finishing.locally_settled() && finishing.receipt().is_none());
        assert_eq!(finishing.whole_turn_seconds(), seconds);
        assert_eq!(local.consumed().await, *reservation);
        assert!(node
            .journal()
            .host_turn_finalization(scope)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        let after = node.journal().attempt_summary(attempt).await.unwrap();
        assert_eq!(after.status, first.status);
        assert_eq!(after.evidence, first.evidence);
        assert_eq!(after.updated_at, first.updated_at);
        assert_eq!(
            node.journal().attempt_history(attempt).await.unwrap(),
            history
        );
        let data = node
            .journal()
            .host_turn_accounting(scope, seconds)
            .await
            .unwrap();
        assert_eq!(data.measured().calls, None);
        assert_eq!(data.measured().input_tokens, None);
        assert_eq!(data.measured().output_tokens, None);
        assert_eq!(data.charge().calls, reservation.calls);
        assert_eq!(data.charge().input_tokens, reservation.input_tokens);
        assert_eq!(data.charge().output_tokens, reservation.output_tokens);
    }
    drop(finishing);
    assert_eq!(local.consumed().await, *reservation);
    assert!(node
        .journal()
        .host_turn_finalization(scope)
        .await
        .unwrap()
        .is_none());
    println!("native actual held POST/inner Unknown after exact source/guest/QEMU/TLS cleanup: same original known-failure finisher twice refuses unresolved calls, first evidence/time/history and full Root retained through drop; no synthetic late usage or terminal");
}

#[tokio::test]
#[ignore = "actual held-POST cancellation and original unresolved inner call prevent outer settlement after native cleanup"]
async fn bound_native_outer_unknown_inner_refuses_known_terminal() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("outer-unresolved") => native_exchange(Some("outer-unresolved")).await,
        Err(_) => native_clock_arm(
            "outer::bound_native_outer_unknown_inner_refuses_known_terminal",
            "outer-unresolved",
            false,
            ClockChild::Guest,
        ),
        Ok(_) => panic!("fixed original unresolved outer arm required"),
    }
}
