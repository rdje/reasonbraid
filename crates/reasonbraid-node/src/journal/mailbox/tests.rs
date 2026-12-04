use super::*;
use serde_json::json;

fn maximum_command() -> MailboxCommandData {
    let last = DateTime::<Utc>::MAX_UTC;
    let value = json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{
            "tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "message_id":"\u{1}".repeat(1024),
            "sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe",
            "recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"reply","body":"\u{1}".repeat(65536),"reply_to":"\u{3}".repeat(1024),
            "created_at":last-chrono::TimeDelta::nanoseconds(3),"expires_at":last
        },
        "root":{
            "root_message_id":"\u{2}".repeat(1024),"input_depth":u32::MAX-1,
            "limits":{
                "per_attempt":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "max_reply_depth":u32::MAX,"max_concurrent":u32::MAX,
                "issued_at":last-chrono::TimeDelta::nanoseconds(3),"expires_at":last
            }
        },
        "reservation":{
            "reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "held":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "issued_at":last-chrono::TimeDelta::nanoseconds(2),"expires_at":last-chrono::TimeDelta::nanoseconds(1)
        },
        "policy_version":u64::MAX,
        "authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "lease_epoch":i64::MAX
    });
    serde_json::from_value(value).unwrap()
}

#[tokio::test]
async fn mailbox_data_is_durable_immutable_scoped_and_never_thread_work() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-journal", "records").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let health = journal.health().await.unwrap();
    assert_eq!(health.user_version, 20);
    assert_eq!(health.journal_mode, "wal");
    assert_eq!(health.synchronous, "FULL");
    assert_eq!(health.foreign_keys, 1);
    let schema: String =
        sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE name='mailbox_commands'")
            .fetch_one(&journal.pool)
            .await
            .unwrap();
    assert!(schema.contains(&format!("<= {}", MAX_MAILBOX_COMMAND_JSON_BYTES)));
    let command = maximum_command();
    let p = command.as_parts();
    let context = MailboxClaimContext {
        tenant_id: p.input.as_parts().tenant_id,
        recipient_role: p.input.as_parts().recipient_role,
        node_id: "nod_ffffffff-ffff-7fff-8fff-ffffffffffff".into(),
        lease_epoch: p.lease_epoch,
    };
    let key = RequestId::new();
    let at = Utc::now();
    assert!(sqlx::query("INSERT INTO mailbox_claims(request_id,tenant_id,recipient_role,node_id,lease_epoch,channel_version,created_at) VALUES(NULL,?,?,?,?,9,?)")
        .bind(context.tenant_id.to_string()).bind(context.recipient_role.to_string()).bind(&context.node_id)
        .bind(context.lease_epoch).bind(at.to_rfc3339()).execute(&journal.pool).await.is_err(),
        "SQLite text primary identifiers must explicitly reject NULL");
    assert!(sqlx::query("INSERT INTO mailbox_transport_receipts(command_id,exposed_at,received_at,recorded_at) VALUES(NULL,?,?,?)")
        .bind(at.to_rfc3339()).bind(at.to_rfc3339()).bind(at.to_rfc3339()).execute(&journal.pool).await.is_err());
    let thread_before = journal.counts().await.unwrap();
    assert!(journal.mailbox_claim(key).await.unwrap().is_none());
    assert!(matches!(
        journal
            .record_mailbox_transport_receipt(p.command_id, at.into(), at.into(), at.into())
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert_eq!(
        journal
            .prepare_mailbox_claim(key, &context, at.into())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let pending = journal.mailbox_claim(key).await.unwrap().unwrap();
    assert!(pending.command_id.is_none());
    assert_eq!(
        journal
            .prepare_mailbox_claim(key, &context, (at + chrono::Duration::days(1)).into())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(journal.mailbox_claim(key).await.unwrap().unwrap(), pending);
    let mut wrong = context.clone();
    wrong.lease_epoch -= 1;
    assert!(matches!(
        journal.prepare_mailbox_claim(key, &wrong, at.into()).await,
        Err(MailboxJournalError::Conflict)
    ));
    wrong.lease_epoch = 0;
    assert!(matches!(
        journal
            .prepare_mailbox_claim(RequestId::new(), &wrong, at.into())
            .await,
        Err(MailboxJournalError::InvalidContext)
    ));

    sqlx::query("CREATE TRIGGER owned_mailbox_data_fault BEFORE INSERT ON mailbox_commands BEGIN SELECT RAISE(ABORT,'owned mailbox data storage fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal
            .record_mailbox_original(key, &command, at.into())
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal.mailbox_claim(key).await.unwrap().unwrap(),
        pending,
        "claim marker rolls back with body insertion"
    );
    assert!(journal
        .mailbox_command(p.command_id)
        .await
        .unwrap()
        .is_none());
    sqlx::query("DROP TRIGGER owned_mailbox_data_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    let recorded_at = at + chrono::TimeDelta::milliseconds(1_234);
    assert_eq!(
        journal
            .record_mailbox_original(key, &command, recorded_at.into())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let stored = journal
        .mailbox_command(p.command_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.command, command);
    let instant = UtcTimestamp::from(at);
    assert_eq!(stored.claim.created_at, instant);
    assert_eq!(stored.recorded_at, UtcTimestamp::from(recorded_at));
    let dates: (String, String) = sqlx::query_as(
        "SELECT c.created_at,b.recorded_at FROM mailbox_claims c JOIN mailbox_commands b ON c.request_id=b.request_id WHERE b.command_id=?",
    )
    .bind(p.command_id.to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(dates, (at.to_rfc3339(), recorded_at.to_rfc3339()));
    assert!(!format!("{stored:?}").contains("body"));
    assert!(
        journal
            .mailbox_transport_receipt(p.command_id)
            .await
            .unwrap()
            .is_none(),
        "no guessed exposure timestamp"
    );
    let reader = Journal::open_readonly(&path).await.unwrap();
    assert_eq!(
        reader.mailbox_command(p.command_id).await.unwrap().unwrap(),
        stored,
        "second connection observes complete body before transport acknowledgment"
    );
    assert_eq!(
        journal
            .record_mailbox_original(key, &command, (at + chrono::Duration::days(2)).into())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal
            .mailbox_command(p.command_id)
            .await
            .unwrap()
            .unwrap(),
        stored
    );
    let mut changed = command.clone().into_parts();
    let mut input = changed.input.into_parts();
    input.body = reasonbraid_core::MailboxBody::new("changed participant body").unwrap();
    changed.input = input.try_into().unwrap();
    let changed: MailboxCommandData = changed.try_into().unwrap();
    assert!(matches!(
        journal
            .record_mailbox_original(key, &changed, at.into())
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let another = RequestId::new();
    // Keep an independently encoded prior-format claim in the conflict check.
    sqlx::query("INSERT INTO mailbox_claims(request_id,tenant_id,recipient_role,node_id,lease_epoch,channel_version,created_at) VALUES(?,?,?,?,?,9,?)")
        .bind(another.to_string())
        .bind(context.tenant_id.to_string())
        .bind(context.recipient_role.to_string())
        .bind(&context.node_id)
        .bind(context.lease_epoch)
        .bind(at.to_rfc3339())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal
            .record_mailbox_original(another, &command, at.into())
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let legacy_claim = journal.mailbox_claim(another).await.unwrap().unwrap();
    assert_eq!(legacy_claim.created_at, instant);
    assert!(legacy_claim.command_id.is_none());
    let (exposed, received) = (
        p.reservation.issued_at,
        UtcTimestamp::from(DateTime::<Utc>::MAX_UTC),
    );
    for (bad_exposure, bad_receipt) in [
        (p.reservation.expires_at, received),
        (exposed, exposed.checked_add_millis(-1).unwrap()),
    ] {
        assert!(matches!(
            journal
                .record_mailbox_transport_receipt(
                    p.command_id,
                    bad_exposure,
                    bad_receipt,
                    at.into()
                )
                .await,
            Err(MailboxJournalError::Conflict)
        ));
    }
    assert_eq!(
        journal
            .record_mailbox_transport_receipt(p.command_id, exposed, received, at.into())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let receipt = journal
        .mailbox_transport_receipt(p.command_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        receipt.received_at, received,
        "late receipt is not a new dispatch window"
    );
    let previous_encoding = (
        DateTime::<Utc>::from(exposed).to_rfc3339(),
        DateTime::<Utc>::from(received).to_rfc3339(),
        at.to_rfc3339(),
    );
    let stored_encoding: (String, String, String) = sqlx::query_as(
        "SELECT exposed_at,received_at,recorded_at FROM mailbox_transport_receipts WHERE command_id=?",
    )
    .bind(p.command_id.to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(stored_encoding, previous_encoding);
    assert_eq!(
        journal
            .record_mailbox_transport_receipt(
                p.command_id,
                exposed,
                received,
                (at + chrono::Duration::days(3)).into()
            )
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal
            .mailbox_transport_receipt(p.command_id)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    assert!(matches!(
        journal
            .record_mailbox_transport_receipt(
                p.command_id,
                exposed,
                p.reservation.expires_at,
                at.into()
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let readonly_key = RequestId::new();
    assert!(matches!(
        reader
            .prepare_mailbox_claim(readonly_key, &context, at.into())
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert!(journal.mailbox_claim(readonly_key).await.unwrap().is_none());
    assert_eq!(
        reader.mailbox_command(p.command_id).await.unwrap().unwrap(),
        stored
    );
    assert!(
        sqlx::query("UPDATE mailbox_commands SET recorded_at='changed' WHERE command_id=?")
            .bind(p.command_id.to_string())
            .execute(&journal.pool)
            .await
            .is_err()
    );
    drop(reader);
    sqlx::query("DELETE FROM mailbox_transport_receipts WHERE command_id=?")
        .bind(p.command_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_transport_receipts(command_id,exposed_at,received_at,recorded_at) VALUES(?,?,?,?)")
        .bind(p.command_id.to_string())
        .bind(&previous_encoding.0)
        .bind(&previous_encoding.1)
        .bind(&previous_encoding.2)
        .execute(&journal.pool)
        .await
        .unwrap();
    drop(journal);
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(
        journal
            .mailbox_command(p.command_id)
            .await
            .unwrap()
            .unwrap(),
        stored
    );
    assert_eq!(
        journal
            .mailbox_transport_receipt(p.command_id)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(
        journal.counts().await.unwrap(),
        thread_before,
        "mailbox data creates no thread command/operation/attempt/event"
    );
    sqlx::query("DELETE FROM mailbox_transport_receipts WHERE command_id=?")
        .bind(p.command_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_commands WHERE command_id=?")
        .bind(p.command_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.mailbox_claim(key).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal.mailbox_command(p.command_id).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(
        matches!(
            journal
                .record_mailbox_original(key, &command, at.into())
                .await,
            Err(MailboxJournalError::Incomplete)
        ),
        "missing required body is never repaired"
    );
    assert!(matches!(
        journal
            .prepare_mailbox_claim(key, &context, at.into())
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .record_mailbox_transport_receipt(p.command_id, exposed, received, at.into())
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    // Explicit malformed stored fixture with valid projections but bad digest.
    let bytes = serde_json::to_vec(&command).unwrap();
    sqlx::query("INSERT INTO mailbox_commands(command_id,request_id,tenant_id,recipient_role,input_message_id,root_message_id,reservation_id,lease_epoch,command_json,command_sha256,body_sha256,recorded_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(p.command_id.to_string()).bind(key.to_string()).bind(context.tenant_id.to_string()).bind(context.recipient_role.to_string())
        .bind(p.input.as_parts().message_id.as_str()).bind(p.root.root_message_id.as_str()).bind(p.reservation.reservation_id.to_string())
        .bind(p.lease_epoch).bind(std::str::from_utf8(&bytes).unwrap()).bind(vec![0_u8;32])
        .bind(Sha256::digest(p.input.as_parts().body.as_str().as_bytes()).to_vec()).bind(at.to_rfc3339())
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal.mailbox_command(p.command_id).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .record_mailbox_original(key, &command, at.into())
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    println!("mailbox journal DATA witness: file SQLite schema20/WAL/FULL/FK, exact full64KiB body/root/reservation and u64max policy/counts, first times/reopen/readonly/second connection before ACK; atomic marker/body rollback, context/body/key/receipt conflicts, no exposure-time guess or renewal, missing/bad-digest rows refuse without repair; generic thread counts unchanged, no provider, owner, current authority or channel activation");
}

mod attempts;

mod reports;

mod delivery;
