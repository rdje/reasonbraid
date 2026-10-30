//! Refusal writers participate in the send's retained tenant transaction order.

use super::*;
use std::time::{Duration, Instant};

const PAUSE_KEY: i64 = 70_021_994;

struct Fixture<'a> {
    pool: &'a PgPool,
    client: &'a reqwest::Client,
    base: String,
    tenant: &'a str,
    sender: &'a str,
    recipient: &'a str,
}

#[derive(Debug)]
struct Observed {
    send_pid: i32,
    writer_pid: Option<i32>,
    refusal_before_release: bool,
    effects_invisible: bool,
    sent: (u16, Value),
    written: (u16, Value),
}

async fn consume<T>(mut job: tokio::task::JoinHandle<T>) -> T {
    match tokio::time::timeout(Duration::from_secs(10), &mut job).await {
        Ok(result) => result.expect("HTTP task joined"),
        Err(_) => {
            job.abort();
            let _ = job.await;
            panic!("HTTP task exceeded its consumed deadline");
        }
    }
}

impl Fixture<'_> {
    async fn blocked(&self, blocker: i32, table: &str) -> Option<i32> {
        sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity
             WHERE datname=current_database() AND wait_event_type='Lock'
               AND $1=ANY(pg_blocking_pids(pid)) AND query ILIKE '%' || $2 || '%'
             LIMIT 1",
        )
        .bind(blocker)
        .bind(table)
        .fetch_optional(self.pool)
        .await
        .unwrap()
    }

    async fn round(&self, method: reqwest::Method, target: &str, key: &str) -> Observed {
        let quota_before = quota_events_of(self.pool, self.sender).await;
        let mut blocker = reasonbraid_server::db::begin(self.pool).await.unwrap();
        let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *blocker)
            .await
            .unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(PAUSE_KEY)
            .execute(&mut *blocker)
            .await
            .unwrap();
        let (client, base, sender, recipient, key) = (
            self.client.clone(),
            self.base.clone(),
            self.sender.to_owned(),
            self.recipient.to_owned(),
            key.to_owned(),
        );
        let request =
            tokio::spawn(
                async move { send(&client, &base, &sender, question(&recipient, &key)).await },
            );
        let deadline = Instant::now() + Duration::from_secs(5);
        let send_pid = loop {
            if let Some(pid) = self.blocked(blocker_pid, "quota_events").await {
                break pid;
            }
            assert!(
                Instant::now() < deadline,
                "send never reached owned quota pause"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        let (client, base, recipient, target_id) = (
            self.client.clone(),
            self.base.clone(),
            self.recipient.to_owned(),
            target.to_owned(),
        );
        let writer =
            tokio::spawn(
                async move { refusal(&client, &base, method, &recipient, &target_id).await },
            );
        let deadline = Instant::now() + Duration::from_secs(5);
        let writer_pid = loop {
            if let Some(pid) = self.blocked(send_pid, "tenant_authority_guards").await {
                break Some(pid);
            }
            if writer.is_finished() || Instant::now() >= deadline {
                break None;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        let refusal_before_release = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM message_refusals
             WHERE tenant_id=$1 AND recipient_role=$2 AND sender_id=$3)",
        )
        .bind(self.tenant)
        .bind(self.recipient)
        .bind(target)
        .fetch_one(self.pool)
        .await
        .unwrap();
        let effects_invisible = quota_events_of(self.pool, self.sender).await == quota_before;
        blocker.commit().await.unwrap();
        Observed {
            send_pid,
            writer_pid,
            refusal_before_release,
            effects_invisible,
            sent: consume(request).await,
            written: consume(writer).await,
        }
    }
}

#[tokio::test]
async fn refusal_writers_wait_for_admitted_send_transactions() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, admin, sender, recipient) =
        tenant_with_two_roles(&client, &server.base(), "refusal-order").await;
    // Attenuate this fixture's existing recipient grants. Managing its own
    // refusals remains identity-only; no MessageSend/MessageHandle is required.
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2")
        .bind(&tenant).bind(&recipient).execute(&pool).await.unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION rb_refusal_pause() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock(70021994); RETURN NEW; END $$;
         CREATE TRIGGER rb_refusal_pause BEFORE INSERT ON quota_events
         FOR EACH ROW EXECUTE FUNCTION rb_refusal_pause();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let fixture = Fixture {
        pool: &pool,
        client: &client,
        base: server.base(),
        tenant: &tenant,
        sender: &sender,
        recipient: &recipient,
    };
    let put = fixture
        .round(reqwest::Method::PUT, &sender, "before-refusal")
        .await;
    let (status, refused) = send(
        &client,
        &server.base(),
        &sender,
        question(&recipient, "after-refusal"),
    )
    .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (403, Some("recipient_refuses"))
    );
    let (status, replay) = send(
        &client,
        &server.base(),
        &sender,
        question(&recipient, "before-refusal"),
    )
    .await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["message_id"], put.sent.1["message_id"]);
    let (status, repeated) = refusal(
        &client,
        &server.base(),
        reqwest::Method::PUT,
        &recipient,
        &sender,
    )
    .await;
    assert_eq!((status, repeated["replayed"].as_bool()), (200, Some(true)));
    let (status, cleared) = refusal(
        &client,
        &server.base(),
        reqwest::Method::DELETE,
        &recipient,
        &sender,
    )
    .await;
    assert_eq!((status, cleared["cleared"].as_bool()), (200, Some(true)));
    let (status, set) = refusal(
        &client,
        &server.base(),
        reqwest::Method::PUT,
        &recipient,
        &admin,
    )
    .await;
    assert_eq!(status, 201, "{set}");
    let delete = fixture
        .round(reqwest::Method::DELETE, &admin, "before-clear")
        .await;
    sqlx::raw_sql(
        "DROP TRIGGER rb_refusal_pause ON quota_events; DROP FUNCTION rb_refusal_pause();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let missing = "rol_00000000-0000-7000-8000-0000000000ff";
    let (status, missing_answer) = refusal(
        &client,
        &server.base(),
        reqwest::Method::PUT,
        &recipient,
        missing,
    )
    .await;
    assert_eq!(status, 400, "{missing_answer}");
    let (status, missing_answer) = refusal(
        &client,
        &server.base(),
        reqwest::Method::DELETE,
        &recipient,
        missing,
    )
    .await;
    assert_eq!(
        (status, missing_answer["cleared"].as_bool()),
        (200, Some(false))
    );
    let (status, _) = refusal(
        &client,
        &server.base(),
        reqwest::Method::PUT,
        &admin,
        &sender,
    )
    .await;
    assert_eq!(status, 403, "a person has no refusal list");
    let (status, all) = refusal(
        &client,
        &server.base(),
        reqwest::Method::PUT,
        &recipient,
        "*",
    )
    .await;
    assert_eq!(status, 201, "{all}");
    for actor in [&sender, &admin] {
        let (status, answer) = send(
            &client,
            &server.base(),
            actor,
            question(&recipient, "wildcard-refused"),
        )
        .await;
        assert_eq!(
            (status, answer["code"].as_str()),
            (403, Some("recipient_refuses"))
        );
    }
    let quota = quota_events_of(&pool, &sender).await;
    let messages = count(
        &pool,
        "SELECT count(*) FROM role_messages WHERE sender_id=$1",
        &sender,
    )
    .await;
    server._handle.abort();
    let _ = server._handle.await;
    println!(
        "refusal order witness: put={put:?} delete={delete:?} quota={quota} messages={messages}"
    );
    for outcome in [&put, &delete] {
        assert!(outcome.send_pid > 0);
        assert!(outcome.effects_invisible, "provisional quota leaked");
        assert_eq!(outcome.sent.0, 201, "{outcome:?}");
        assert!(
            outcome.writer_pid.is_some(),
            "writer must wait on admitted send: {outcome:?}"
        );
    }
    assert!(
        !put.refusal_before_release,
        "PUT must not commit ahead of admitted send"
    );
    assert!(
        delete.refusal_before_release,
        "DELETE must retain refusal until admitted send finishes"
    );
    assert_eq!(put.written.0, 201);
    assert_eq!(
        (delete.written.0, delete.written.1["cleared"].as_bool()),
        (200, Some(true))
    );
    assert_eq!((quota, messages), (2, 2));
}
