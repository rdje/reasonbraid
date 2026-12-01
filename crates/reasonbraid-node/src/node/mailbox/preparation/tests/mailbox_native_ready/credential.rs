//! Actual original credential, source preparation and system Ready controls.
use super::*;
use crate::{MailboxHostCredentialInputsPhase as Phase, PreparedMailboxHostCredentialInputs};
use std::sync::mpsc;

pub(super) fn write_key(path: &Path) {
    private_json(
        path,
        &json!({"version":"v1","kind":"api-key","value":"synthetic-mailbox-only"}),
    );
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original key/consumer preparation and joined native custody"]
async fn original_mailbox_credential_factory_borrow_expiry_and_cancellation_keep_custody() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::CredentialExpired,
        ExecutionCase::Credential,
        ExecutionCase::CredentialCanceled,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original system synthetic key and joined native custody"]
async fn original_system_mailbox_credential_uses_one_protected_key_pipe() {
    run_system_case(ExecutionCase::Credential).await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original system source through Ready, synthetic key"]
async fn original_system_mailbox_source_reaches_ready_without_dispatch() {
    run_system_case(ExecutionCase::SourceReady).await;
}

#[tokio::test]
#[ignore = "explicit pinned assets/RAM admission; original system source after local denial with zero dispatch"]
async fn original_system_mailbox_source_dispatch_retains_denied_check_start() {
    run_system_case(ExecutionCase::SourceDispatchDenied).await;
}

async fn run_system_case(case: ExecutionCase) {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case_with_profile(&assets, &artifacts, false, Some(case), false, true).await;
}

// A test borrower, never a registered production SourceJob. The actual original
// owner stays live until this thread joins. Even failed assertions release/join
// this handle before the original host can unwind or close its outer scopes.
struct Borrower {
    release: Option<mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Borrower {
    fn start(owner: Arc<PreparedMailboxHostCredentialInputs>) -> Self {
        let (ready, entered) = mpsc::sync_channel(1);
        let (release, released) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mailbox-native-key-control".into())
            .spawn(move || {
                let loan = owner.prepare_credential_stdin().unwrap();
                loan.check().unwrap();
                ready.send(()).unwrap();
                released.recv_timeout(Duration::from_secs(30)).unwrap();
                match loan.check() {
                    Err(MailboxHostError::Source(error)) => {
                        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
                    }
                    other => panic!("expired actual borrowed key required: {other:?}"),
                }
                drop(loan);
            })
            .unwrap();
        let guard = Self {
            release: Some(release),
            thread: Some(thread),
        };
        entered.recv_timeout(Duration::from_secs(5)).unwrap();
        guard
    }
    fn finish(mut self) {
        let released = self.release.take().unwrap().send(());
        let joined = self.thread.take().unwrap().join();
        joined.unwrap();
        released.unwrap();
    }
}
impl Drop for Borrower {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            let _ = release.send(());
        }
        if let Some(thread) = self.thread.take() {
            let joined = thread.join();
            eprintln!(
                "original credential borrower joined during failure cleanup: {}",
                joined.is_ok()
            );
        }
    }
}

pub(super) async fn run(
    request: &crate::PreparedMailboxHostRequestSources,
    binding: &crate::PreparedMailboxHostCallSource,
    foreign: &crate::PreparedMailboxHostCallSource,
    writer: &sqlx::SqlitePool,
    policy_path: &Path,
    policy_data: &Value,
    case: ExecutionCase,
) -> crate::PreparedMailboxHostSourceInputs {
    assert!(matches!(
        request.prepare_source_inputs(foreign).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    let inputs = request.prepare_source_inputs(binding).await.unwrap();
    let cut = inputs.monotonic_deadline();
    eprintln!(
        "credential input prepared: remaining_ms={}",
        cut.saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
    assert_eq!(
        cut,
        request
            .monotonic_deadline()
            .min(binding.monotonic_deadline())
    );
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Unclaimed);
    assert!(matches!(
        inputs.prepare_system_credential_inputs().await,
        Err(MailboxHostError::SourceInputsIncomplete)
    ));
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Unclaimed);
    if case == ExecutionCase::CredentialCanceled {
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut preparing = Box::pin(inputs.prepare_credential_inputs());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut preparing)
                .await
                .is_err()
        );
        assert_eq!(inputs.local_credential_inputs_phase(), Phase::Claimed);
        drop(preparing);
        block.rollback().await.unwrap();
        assert!(inputs.retained_credential_inputs().is_none());
        assert!(matches!(
            inputs.prepare_credential_inputs().await,
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
        assert_eq!(inputs.monotonic_deadline(), cut);
        println!("mailbox original credential canceled-factory witness: actual original input/cell claimed before SQLite wait, canceled factory retains no alias/no retry/full hold/first cut; root still owns incomplete cell for cleanup");
        return inputs;
    }
    let (left, right) = tokio::join!(
        inputs.prepare_credential_inputs(),
        inputs.prepare_credential_inputs()
    );
    eprintln!(
        "credential factory returned: remaining_ms={}",
        cut.saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (credential, error) = if let Ok(owner) = left {
        (owner, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::CredentialInputsClaimed));
    assert_eq!(credential.credential_version(), "v1");
    assert_eq!(credential.monotonic_deadline(), cut);
    let alias = inputs.retained_credential_inputs().unwrap();
    assert!(alias.is_same_credential_inputs(&credential));
    drop(credential);
    let alias = Arc::new(alias);
    let mut disabled = policy_data.clone();
    disabled["enabled"] = json!(false);
    private_json(policy_path, &disabled);
    assert!(matches!(
        alias.check_local().await,
        Err(MailboxHostError::Budget(_))
    ));
    eprintln!(
        "credential policy refusal returned: remaining_ms={}",
        cut.saturating_duration_since(std::time::Instant::now())
            .as_millis()
    );
    private_json(policy_path, policy_data);
    alias.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(alias.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    block.rollback().await.unwrap();
    alias.check_local().await.unwrap();
    if case == ExecutionCase::CredentialExpired {
        let borrower = Borrower::start(alias.clone());
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut checking = Box::pin(alias.check_local());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut checking)
                .await
                .is_err()
        );
        tokio::time::sleep_until(tokio::time::Instant::from_std(
            cut + Duration::from_millis(1),
        ))
        .await;
        block.rollback().await.unwrap();
        match checking.await {
            Err(MailboxHostError::Source(error)) => {
                eprintln!("mailbox original credential post-SQL cut: {error:?}");
                assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
            }
            Err(MailboxHostError::Expired) => {}
            Err(MailboxHostError::Budget(error)) => {
                match &*error {
                    crate::MailboxBudgetError::Journal(crate::MailboxJournalError::Storage(
                        sqlx::Error::Database(database),
                    )) => assert_eq!(database.code().as_deref(), Some("5")),
                    other => panic!("original SQLite busy refusal required: {other:?}"),
                }
                eprintln!("original credential held-SQL first cause retained: {error:?}");
            }
            other => panic!("original credential cut refusal required: {other:?}"),
        }
        match alias.check_local().await {
            Err(MailboxHostError::Source(error)) => {
                assert_eq!(error.kind(), std::io::ErrorKind::InvalidData)
            }
            other => panic!("expired original key lease required: {other:?}"),
        }
        borrower.finish();
        assert_eq!(inputs.local_credential_inputs_phase(), Phase::Held);
        assert_eq!(alias.monotonic_deadline(), cut);
        println!("mailbox original credential expiry witness: actual key/stdin loan held on joined native thread while current SQLite wait crosses first cut; actual earlier held-SQL refusal retained/fresh key InvalidData, borrowed key refuses expiry, full hold/no renewal; original root still owns key storage until drain");
    } else {
        let count = alias.prepare_consumer_sources().await.unwrap();
        assert!(count > 0);
        alias.check_consumer_sources().await.unwrap();
        alias.prepare_consumer_environment().await.unwrap();
        alias.check_consumer_environment().await.unwrap();
        eprintln!(
            "credential consumer prepared: remaining_ms={}",
            cut.saturating_duration_since(std::time::Instant::now())
                .as_millis()
        );
        for error in [
            alias.prepare_consumer_sources().await.unwrap_err(),
            alias.prepare_consumer_environment().await.unwrap_err(),
        ] {
            match error {
                MailboxHostError::Source(error) => {
                    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists)
                }
                other => panic!("original consumer once claim required: {other:?}"),
            }
        }
        {
            let loan = alias.prepare_credential_stdin().unwrap();
            loan.check().unwrap();
            assert!(matches!(
                alias.prepare_credential_stdin(),
                Err(MailboxHostError::CredentialInputsClaimed)
            ));
            match alias.close_credential_inputs() {
                Err(MailboxHostError::Source(error)) => {
                    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock)
                }
                other => panic!("same-thread key storage close must retain loan: {other:?}"),
            }
            assert_eq!(inputs.local_credential_inputs_phase(), Phase::Closing);
            assert!(matches!(
                loan.check(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
        }
        assert_eq!(inputs.local_credential_inputs_phase(), Phase::Closing);
        println!("mailbox original credential preparation witness: actual factory/concurrent once/alias loss/current policy/canceled SQLite check; consumer_files={count}, untouched fixed environment, duplicate preparation refuses; checked once stdin/same-thread close WouldBlock retains key until loan returns and original root drains. No source child/grant/provider/usage/refund");
    }
    inputs
}

pub(super) async fn run_system(
    request: &crate::PreparedMailboxHostRequestSources,
    binding: &crate::PreparedMailboxHostCallSource,
    node: &crate::Node,
    case: ExecutionCase,
) -> crate::PreparedMailboxHostSourceInputs {
    let inputs = request.prepare_source_inputs(binding).await.unwrap();
    assert_eq!(inputs.certificate_bytes(), 0);
    assert!(matches!(
        inputs.prepare_credential_inputs().await,
        Err(MailboxHostError::SourceInputsIncomplete)
    ));
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Unclaimed);
    let credential = inputs.prepare_system_credential_inputs().await.unwrap();
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Held);
    assert_eq!(credential.credential_version(), "v1");
    assert_eq!(credential.monotonic_deadline(), inputs.monotonic_deadline());
    assert!(credential.is_same_credential_inputs(&inputs.retained_credential_inputs().unwrap()));
    assert!(matches!(
        inputs.prepare_system_credential_inputs().await,
        Err(MailboxHostError::CredentialInputsClaimed)
    ));
    if case == ExecutionCase::Credential {
        let loan = credential.prepare_credential_stdin().unwrap();
        loan.check().unwrap();
        assert!(matches!(
            credential.prepare_credential_stdin(),
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
    }
    assert!(matches!(
        credential.prepare_system_input_files().await,
        Err(MailboxHostError::SourceEndpointIncomplete)
    ));
    let endpoint = inputs.prepare_source_endpoint().await.unwrap();
    assert_eq!(
        endpoint.monotonic_deadline(),
        credential.monotonic_deadline()
    );
    credential.prepare_system_input_files().await.unwrap();
    credential.check_system_input_files().await.unwrap();
    assert!(matches!(
        credential.prepare_system_input_files().await,
        Err(MailboxHostError::CredentialInputsClaimed)
    ));
    assert!(matches!(
        credential.prepare_consumer().await,
        Err(MailboxHostError::SourceInputsIncomplete)
    ));
    credential.assert_no_native_consumer_for_test();
    if case.uses_source() {
        credential.prepare_consumer_sources().await.unwrap();
        credential.prepare_consumer_environment().await.unwrap();
        let consumer = credential.prepare_system_consumer().await.unwrap();
        assert_eq!(consumer.monotonic_deadline(), endpoint.monotonic_deadline());
        consumer.receive_clock().await.unwrap();
        consumer.send_preparation().await.unwrap();
        consumer.receive_ready().await.unwrap();
        consumer.check_ready().await.unwrap();
        assert!(matches!(
            consumer.receive_ready().await,
            Err(MailboxHostError::Source(error)) if error.kind() == std::io::ErrorKind::AlreadyExists
        ));
        if case == ExecutionCase::SourceDispatchDenied {
            let Err(MailboxHostError::SourceDispatchFailed(first)) =
                node.publish_mailbox_source_dispatch(&consumer).await
            else {
                panic!("actual fresh system CheckStart refusal required");
            };
            assert!(matches!(&*first, MailboxHostError::SourceDispatchRefused));
            assert!(matches!(
                consumer
                    .source_dispatch_server_check_data()
                    .unwrap()
                    .result(),
                crate::MailboxWireMetadataResult::NotFound {}
            ));
            assert!(Arc::ptr_eq(
                &first,
                &consumer.source_dispatch_failure().unwrap()
            ));
            assert!(matches!(
                node.publish_mailbox_source_dispatch(&consumer).await,
                Err(MailboxHostError::SourceDispatchClaimed)
            ));
        }
        consumer.assert_no_dispatch_for_test();
        println!("mailbox system source Ready witness: exact original Call and seven protected roles; one Ready read and no dispatch; case={case:?}");
    } else {
        println!("mailbox system credential witness: one protected synthetic key and anonymous loan; seven input roles on the original endpoint and cutoff; no consumer start");
    }
    inputs
}

pub(super) async fn assert_root_closed(
    inputs: &crate::PreparedMailboxHostSourceInputs,
    case: ExecutionCase,
) {
    assert_eq!(inputs.local_credential_inputs_phase(), Phase::Closed);
    let alias = inputs.retained_credential_inputs();
    if case == ExecutionCase::CredentialCanceled {
        assert!(alias.is_none());
    } else {
        let alias = alias.unwrap();
        assert!(matches!(
            alias.prepare_credential_stdin(),
            Err(MailboxHostError::CredentialInputsClaimed)
        ));
        // check_local's cell gate refuses before any now-closed source/SQL use.
        assert!(matches!(
            alias.check_local().await,
            Err(MailboxHostError::CredentialInputsClosed)
        ));
    }
    println!("mailbox original credential root-cleanup witness: actual original registered complete/incomplete key cell is Closed only after native jobs/direct wait/root drain; alias is historical DATA, no source-use/completion/refund credit; case={case:?}");
}
