use super::*;
use crate::state_store::{after_next_snapshot_open, MailboxRecord};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::rc::Rc;
use uuid::Uuid;

pub(super) struct Fixture {
    pub(super) cfg: Config,
    pub(super) state: StateFile,
    binding: PathBuf,
    pub(super) managed: PathBuf,
}

impl Fixture {
    pub(super) fn new(server_base: String) -> Self {
        let cfg = Config {
            server_base,
            state_dir: state_store::mailbox_workspace_root()
                .unwrap()
                .join("target/cli-state-controls")
                .join(format!("listener-{}", Uuid::now_v7())),
        };
        fs::create_dir_all(&cfg.state_dir).unwrap();
        let mut state = StateFile::default();
        state.principals.insert(
            "fixture".into(),
            StoredPrincipal {
                kind: "role".into(),
                id: AgentRoleId::new().to_string(),
                tenant: TenantId::new().to_string(),
                server: Some(cfg.server_base.clone()),
            },
        );
        let (api, role) = role_mailbox(&cfg, &state, Some("fixture"), false).unwrap();
        let binding = listener_path(&cfg, &api, &role);
        let managed = binding.join("managed");
        Self {
            cfg,
            state,
            binding,
            managed,
        }
    }

    fn status(&self) -> Result<Value, CliError> {
        run_listener_status(
            &self.cfg,
            &self.state,
            Some("fixture"),
            false,
            true,
            false,
            false,
        )
        .map(|report| serde_json::from_str(&report).unwrap())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.cfg.state_dir).unwrap();
    }
}

#[test]
fn managed_listener_status_reads_a_concurrent_stream_update() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let _binding = MailboxRecord::open(&fixture.binding).unwrap();
    let _registration = MailboxRecord::open(&fixture.managed).unwrap();
    let stream = Rc::new(MailboxRecord::open(&fixture.managed.join("stream")).unwrap());
    assert_eq!(
        fixture.status().unwrap(),
        json!({"owned": true, "managed": true, "stream": null})
    );
    stream.publish(br#""connecting""#).unwrap();
    let publisher = Rc::clone(&stream);
    after_next_snapshot_open(move |old| {
        assert_eq!(old.metadata().unwrap().nlink(), 1);
        publisher.publish(br#""ready""#).unwrap();
        assert_eq!(old.metadata().unwrap().nlink(), 0);
    });

    let status = fixture.status().unwrap();
    assert_eq!(
        status,
        json!({"owned": true, "managed": true, "stream": "ready"})
    );
    fs::hard_link(
        fixture.managed.join("stream/state.json"),
        fixture.managed.join("stream/alias"),
    )
    .unwrap();
    assert!(fixture
        .status()
        .unwrap_err()
        .to_string()
        .contains("single-link regular files"));
}

#[test]
fn listener_status_keeps_ready_stream_when_native_records_are_invalid() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let _binding = MailboxRecord::open(&fixture.binding).unwrap();
    let _worker = MailboxRecord::open(&fixture.managed).unwrap();
    let stream = MailboxRecord::open(&fixture.managed.join("stream")).unwrap();
    stream.publish(br#""ready""#).unwrap();
    let dsh = MailboxRecord::open(&fixture.binding.join("dsh-managed-wake")).unwrap();
    dsh.publish(b"{").unwrap();
    let reconcile = MailboxRecord::open(&fixture.managed.join("wake-reconcile")).unwrap();
    reconcile.publish(br#""verifying""#).unwrap();
    let observe = || {
        let report = run_listener_status(
            &fixture.cfg,
            &fixture.state,
            Some("fixture"),
            false,
            true,
            true,
            true,
        )
        .unwrap();
        serde_json::from_str::<Value>(&report).unwrap()
    };
    let partial = observe();
    assert_eq!(partial["stream"], "ready");
    assert_eq!(partial["harness"]["reason"], "unpaired");
    assert_eq!(partial["automatic_wake"], "verifying");
    assert_eq!(
        partial["dsh_wake"],
        json!({"state": "unavailable", "reason": "status_unavailable"})
    );
    assert!(partial.get("pi_wake").is_none());

    let kimi = MailboxRecord::open(&fixture.binding.join("kimi-cli-observation")).unwrap();
    kimi.publish(b"{").unwrap();
    reconcile.publish(b"{").unwrap();
    let registration = MailboxRecord::open_with_observers(&fixture.managed.join("worker")).unwrap();
    registration.publish(b"{").unwrap();
    let partial = observe();
    assert_eq!(partial["stream"], "ready");
    assert_eq!(partial["harness"]["state"], "unknown");
    assert_eq!(partial["harness"]["reason"], "status_unavailable");
    assert_eq!(partial["automatic_wake"], "status_unavailable");
    assert_eq!(partial["dsh_wake"]["state"], "unavailable");
    assert_eq!(
        partial["owner"]["worker"],
        json!({"state": "unavailable", "reason": "status_unavailable"})
    );
    assert!(partial["owner"]["lock"]["inode"].is_string());
}

#[test]
fn wake_status_reports_missing_profile_only_for_a_live_unconfigured_worker() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let worker = MailboxRecord::open(&fixture.managed).unwrap();
    let missing = MailboxRecord::open(&fixture.binding.join(WAKE_PROFILE_MISSING)).unwrap();
    let observe = |configured| {
        automatic_wake_status(&fixture.binding, configured)
            .unwrap()
            .map(|state| json!(state))
    };
    assert_eq!(observe(false), Some(json!("profile_required")));
    assert_eq!(observe(true), None);

    let check = MailboxRecord::open(&fixture.managed.join("wake-reconcile")).unwrap();
    check.publish(br#""verifying""#).unwrap();
    assert_eq!(observe(false), Some(json!("verifying")));
    assert_eq!(observe(true), Some(json!("verifying")));

    drop(worker);
    assert_eq!(observe(false), None);
    drop(missing);
    drop(check);
    assert_eq!(observe(false), None);
}

#[tokio::test]
async fn managed_listener_stop_accepts_a_concurrent_control_update() {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture = Fixture::new(format!("http://{}", socket.local_addr().unwrap()));
    let cfg = fixture.cfg.clone();
    let state = fixture.state.clone();
    after_next_snapshot_open(move |old| {
        assert_eq!(old.metadata().unwrap().nlink(), 1);
        let report = run_listener_stop(&cfg, &state, Some("fixture"), false).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&report).unwrap(),
            json!({"stop_requested": true})
        );
        assert_eq!(old.metadata().unwrap().nlink(), 0);
    });

    let result = tokio::time::timeout(
        Duration::from_secs(20),
        run_managed_listener(
            &fixture.cfg,
            &fixture.state,
            Some("fixture"),
            false,
            ActivityVerbosity::Normal,
            None,
            &mut Vec::new(),
        ),
    )
    .await
    .expect("worker did not exit after stop");
    result.unwrap();
    assert_eq!(
        fixture.status().unwrap(),
        json!({"owned": false, "managed": false, "stream": null})
    );
}
