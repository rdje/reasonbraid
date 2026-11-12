//! Actual producer-backed original preparation/Ready, never a source-use grant.
use super::*;

#[tokio::test]
#[ignore = "requires optimized Rust (--release), pinned assets/RAM admission; original producer-backed Ready/canceled SQL"]
async fn original_mailbox_source_preparation_ready_and_canceled_observer_keep_custody() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceReady,
        ExecutionCase::SourceReadyCanceled,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    inputs: &crate::PreparedMailboxHostSourceInputs,
    writer: &sqlx::SqlitePool,
    case: ExecutionCase,
) {
    let cut = consumer.monotonic_deadline();
    consumer
        .send_preparation()
        .await
        .unwrap_or_else(|error| match error {
            MailboxHostError::Source(error) => panic!(
                "actual original preparation source refusal: kind={:?}, detail={error}",
                error.kind()
            ),
            other => panic!("actual original preparation refusal: {other:?}"),
        });
    remaining(inputs, "preparation");
    match consumer.send_preparation().await {
        Err(MailboxHostError::Source(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::Other);
            assert_eq!(error.to_string(), "source preparation already claimed");
        }
        other => panic!("original preparation once claim required: {other:?}"),
    }
    consumer
        .bind_work_certificate()
        .await
        .expect("actual original work certificate");
    remaining(inputs, "work certificate");
    assert!(matches!(
        consumer.bind_work_certificate().await,
        Err(MailboxHostError::CredentialInputsClaimed)
    ));
    consumer
        .prepare_input_files()
        .await
        .expect("actual original input files");
    remaining(inputs, "input files");
    assert!(matches!(
        consumer.prepare_input_files().await,
        Err(MailboxHostError::CredentialInputsClaimed)
    ));
    if case == ExecutionCase::SourceReadyCanceled {
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut receiving = Box::pin(consumer.receive_ready());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut receiving)
                .await
                .is_err()
        );
        drop(receiving);
        block.rollback().await.unwrap();
        match consumer.receive_ready().await {
            Err(MailboxHostError::Source(error)) => {
                assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
                assert_eq!(error.to_string(), "source Ready job already attempted");
            }
            other => panic!("canceled original Ready must not retry: {other:?}"),
        }
        assert!(matches!(
            consumer.check_ready().await,
            Err(MailboxHostError::CredentialInputsIncomplete)
        ));
        println!("mailbox original source canceled Ready witness: actual preparation/work certificate/eight original input files and root-retained native Ready reader; observer dropped during current SQLite wait, claim cannot retry or complete from received bytes; root must consume native reader/source/drain before key closure");
    } else {
        consumer
            .receive_ready()
            .await
            .expect("actual original producer-backed Ready");
        remaining(inputs, "Ready");
        consumer
            .check_ready()
            .await
            .expect("actual original Ready currentness");
        remaining(inputs, "Ready check");
        println!("mailbox original source Ready witness: actual original preparation/work certificate/eight input files/publisher eight received leases/current key/native Ready agreement under same first cut; no supplied frame/owner/cut, Ready grants no source use/provider/usage/refund");
    }
    assert_eq!(consumer.monotonic_deadline(), cut);
}
