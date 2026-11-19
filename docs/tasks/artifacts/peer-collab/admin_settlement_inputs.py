"""Original hand-written R0741 settlement observer and assertion source seams.

The accepted R0743 cleanup contract replaced these source statements. Preserve
this unique authored input while deriving shared setup/tests from R0743. These
are test program inputs, not observed results or an encoded recovery patch.
"""

OBSERVE_FOREIGN = r'''            let queued = matches!(order, SettlementOrder::QueuedWriterFirst);
            if queued {
                let retired = consume_retirement_reply(writer).await;
                writer_finished = Some(true);
                during = snapshot(&fixture).await;
                during_threads =
                    settlement_snapshot(&pool, &administered.tenant, role, &threads).await;
                let released = release_settlement(&pool, held, table).await;
                let result = consume_retirement_reply(admin).await;
                released.expect("settlement holder/trigger consumed before assertions");
                outcome = result.unwrap();
                writer_result = Some(retired.unwrap());
            } else {
                if let Ok(Some(wait)) = &wait {
                    writer_wait = Some(observe(&pool, wait.pid, &[wait.pid], &writer).await);
                }
                writer_finished = Some(writer.is_finished());
                during = snapshot(&fixture).await;
                during_threads =
                    settlement_snapshot(&pool, &administered.tenant, role, &threads).await;
                let released = release_settlement(&pool, held, table).await;
                let result = consume_retirement_reply(admin).await;
                let retired = consume_retirement_reply(writer).await;
                released.expect("settlement holder/trigger consumed before assertions");
                outcome = result.unwrap();
                writer_result = Some(retired.unwrap());
            }
'''

ASSERT_ORIGINAL = r'''    match order {
        SettlementOrder::FreshWriterFirst => {}
        SettlementOrder::QueuedWriterFirst => {
            assert!(during
                .retirements
                .contains(&(administered.tenant.clone(), role.clone())));
            assert!(during_threads.removals.is_empty());
            assert!(after_threads.removals.is_empty(),"fresh settlement must refuse the administrator retired during its claim wait: {after_threads:?}");
        }
        SettlementOrder::EarlierCommandFirst => {
            assert!(during
                .retirements
                .contains(&(administered.tenant.clone(), role.clone())));
            assert!(during_threads.removals.is_empty());
            assert!(
                !writer_finished.unwrap(),
                "B retirement must wait for the earlier admitted A settlement command"
            );
            let wait = writer_wait.unwrap().unwrap().expect("actual B guard wait");
            assert!(
                wait.query.contains("tenant_authority_guards")
                    && wait.blockers.contains(&observed.unwrap().1.pid)
            );
        }
        SettlementOrder::Live | SettlementOrder::SelfRetirement => {
            assert_eq!(
                outcome.body["threads_removed"], 2,
                "pending invitation and accepted seat both settle: {outcome:?}"
            );
            assert_eq!(after_threads.removals.len(), 2);
            assert_eq!(after_threads.idempotency.len(), 2);
            assert!(after_threads
                .participants
                .iter()
                .all(|row| row.1.as_deref() == Some("revoked")));
            for (thread, event, body) in &after_threads.removals {
                assert_eq!(body["actor_principal_id"], *caller);
                assert_eq!(body["removed_principal"], *role);
                assert!(after_threads
                    .idempotency
                    .iter()
                    .any(|row| row.0 == format!("retire:{role}:{thread}")
                        && row.2["event_id"] == *event
                        && row.2["ok"] == true));
            }
            assert_eq!(after.admissions.len(), 3);
            assert!(
                after
                    .admissions
                    .iter()
                    .all(|row| row.1 == "allowed"
                        && row.2.as_deref() == Some(grant.grant_id.as_str()))
            );
        }
    }'''
