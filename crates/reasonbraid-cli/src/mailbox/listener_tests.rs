use super::*;
use crate::state_store::{after_next_snapshot_open, MailboxRecord};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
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

    fn health(&self, expected: Option<&ListenerNativeSession>) -> Value {
        let report =
            run_listener_health(&self.cfg, &self.state, Some("fixture"), false, expected).unwrap();
        serde_json::from_str(&report).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.cfg.state_dir).unwrap();
    }
}

#[test]
fn listener_reminder_target_requires_the_verified_saved_binding() {
    let mut fixture = Fixture::new("http://127.0.0.1:1".into());
    let binding = fixture.binding.file_name().unwrap().to_str().unwrap();
    let resolve = |state: &StateFile| {
        run_listener_reminder_target(&fixture.cfg, state, Some("fixture"), false, binding)
    };
    let target: Value = serde_json::from_str(&resolve(&fixture.state).unwrap()).unwrap();
    let saved_id = fixture.state.principals["fixture"].id.clone();
    assert_eq!(
        target,
        json!({
            "binding": binding,
            "role_id": saved_id,
            "tenant_id": fixture.state.principals["fixture"].tenant,
            "server": "http://127.0.0.1:1",
        })
    );
    fixture.state.principals.get_mut("fixture").unwrap().id = AgentRoleId::new().to_string();
    assert!(resolve(&fixture.state)
        .unwrap_err()
        .to_string()
        .contains("no longer matches"));

    let saved = fixture.state.principals.get_mut("fixture").unwrap();
    saved.id = saved_id;
    saved.server = Some("http://127.0.0.1:2".into());
    assert!(resolve(&fixture.state)
        .unwrap_err()
        .to_string()
        .contains("no longer matches"));

    fixture.state.principals.get_mut("fixture").unwrap().server = None;
    assert!(resolve(&fixture.state)
        .unwrap_err()
        .to_string()
        .contains("verified origin"));
}

#[test]
fn listener_health_distinguishes_standalone_and_unverified_ownership() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let health = || {
        let report =
            run_listener_health(&fixture.cfg, &fixture.state, Some("fixture"), false, None)
                .unwrap();
        serde_json::from_str::<Value>(&report).unwrap()
    };
    assert_eq!(health()["supervision"]["state"], "absent");
    let _binding = MailboxRecord::open(&fixture.binding).unwrap();
    let _registration = MailboxRecord::open_with_observers(&fixture.managed).unwrap();
    assert_eq!(health()["supervision"]["state"], "unverified");

    let standalone = listener_worker::publish(&fixture.managed, None).unwrap();
    let observed = health();
    assert_eq!(observed["supervision"]["state"], "standalone");
    assert!(observed.get("native_pairing").is_none());
    assert!(observed["supervision"]["worker_registration"].is_string());
    drop(standalone);
    assert_eq!(health()["supervision"]["state"], "unverified");
}

#[test]
fn listener_health_reports_missing_pairing_for_each_expected_harness() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let id = Uuid::now_v7().to_string();
    for harness in ["codex", "claude", "kimi", "pi", "dsh"] {
        let expected = format!("{harness}:{id}").parse().unwrap();
        let report = run_listener_health(
            &fixture.cfg,
            &fixture.state,
            Some("fixture"),
            false,
            Some(&expected),
        )
        .unwrap();
        assert!(!report.contains(&id));
        let observed = serde_json::from_str::<Value>(&report).unwrap();
        assert_eq!(observed["supervision"]["state"], "absent");
        assert_eq!(
            observed["native_pairing"],
            json!({"harness": harness, "state": "missing"})
        );
    }
}

#[test]
fn listener_health_rejects_an_unverified_replacement_enrollment_profile() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let health = || {
        let report =
            run_listener_enrolled_health(&fixture.cfg, &fixture.state, Some("fixture"), false)
                .unwrap();
        assert!(!report.contains("private-fixture-session"));
        serde_json::from_str::<Value>(&report).unwrap()
    };
    assert_eq!(health()["enrollment_expectation"]["state"], "missing");

    let profile = fixture.cfg.state_dir.join("profile.json");
    fs::write(
        &profile,
        json!({
            "server": fixture.cfg.server_base,
            "tenant_id": fixture.state.principals["fixture"].tenant,
            "role": "canonical-fixture",
            "grant": {
                "session": "private-fixture-session",
                "senders": [AgentRoleId::new().to_string()],
                "kinds": ["question"],
                "since": "2026-01-01T00:00:00Z",
                "expiresAt": "2099-01-01T00:00:00Z",
            },
        })
        .to_string(),
    )
    .unwrap();
    fs::set_permissions(&profile, fs::Permissions::from_mode(0o600)).unwrap();
    let workspace = state_store::mailbox_workspace_root().unwrap();
    let source = HostWakeSource {
        harness: HostWakeHarness::Pi,
        path: profile.strip_prefix(workspace).unwrap().to_path_buf(),
    };
    drop(source.save_for_listener(&fixture.binding).unwrap());
    assert_eq!(health()["enrollment_expectation"]["state"], "missing");
    host_wake_expectation::remember(&fixture.binding, &source, "canonical-fixture").unwrap();

    let verified = health();
    assert_eq!(verified["enrollment_expectation"]["state"], "verified");
    assert_eq!(
        verified["native_pairing"],
        json!({"harness": "pi", "state": "missing"})
    );

    let replacement = HostWakeSource {
        path: source.path.with_file_name("replacement.json"),
        ..source
    };
    drop(replacement.save_for_listener(&fixture.binding).unwrap());
    let unavailable = health();
    assert_eq!(
        unavailable["enrollment_expectation"]["state"],
        "unavailable"
    );
    assert!(unavailable.get("native_pairing").is_none());
}

#[test]
fn listener_health_distinguishes_retained_native_exits() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let native: ListenerNativeSession = "pi:departed-session".parse().unwrap();
    let other: ListenerNativeSession = "pi:another-session".parse().unwrap();
    let state = |expected| fixture.health(expected)["lifecycle"]["state"].clone();
    assert_eq!(state(Some(&native)), "clear");

    let control_path = fixture.managed.join("control");
    let control = MailboxRecord::open(&control_path).unwrap();
    control.publish(b"stop").unwrap();
    assert_eq!(state(Some(&native)), "unverified");
    drop(control);
    assert_eq!(state(Some(&native)), "retained_stop");

    let worker = listener_worker::publish(&fixture.managed, None)
        .unwrap()
        .unwrap();
    let registration = listener_worker::last_registered(&fixture.managed)
        .unwrap()
        .unwrap()
        .registration_id()
        .parse()
        .unwrap();
    drop(worker);
    let control = MailboxRecord::open(&control_path).unwrap();
    let mut exit = ListenerSessionExit {
        registration,
        native: Some(native.clone()),
    };
    exit.publish(&fixture.managed).unwrap();
    drop(control);
    let observed = fixture.health(Some(&native));
    assert_eq!(observed["lifecycle"]["state"], "expected_session_exit");
    assert_eq!(observed["supervision"]["state"], "absent");
    assert!(!observed.to_string().contains("departed-session"));
    assert_eq!(state(Some(&other)), "different_session_exit");
    assert_eq!(state(None), "unscoped_session_exit");

    let control = MailboxRecord::open(&control_path).unwrap();
    exit.native = None;
    exit.publish(&fixture.managed).unwrap();
    drop(control);
    assert_eq!(state(Some(&native)), "unscoped_session_exit");

    let control = MailboxRecord::open(&control_path).unwrap();
    control.publish(b"running").unwrap();
    drop(control);
    assert_eq!(state(Some(&native)), "clear");

    let control = MailboxRecord::open(&control_path).unwrap();
    control.publish(b"stop").unwrap();
    MailboxRecord::open(&fixture.managed.join("session-exit"))
        .unwrap()
        .publish(b"unreadable exit")
        .unwrap();
    drop(control);
    assert_eq!(state(Some(&native)), "unverified");
}

#[test]
fn native_session_exit_accepts_only_the_live_initial_supervisor_gap() {
    let fixture = Fixture::new("http://127.0.0.1:1".into());
    let generation = Uuid::now_v7();
    let running = MailboxRecord::open(&fixture.managed.join("control")).unwrap();
    running.publish(b"running").unwrap();
    drop(running);
    let supervisor_path = fixture.binding.join("supervisor");
    let native: ListenerNativeSession = "pi:fixture-session".parse().unwrap();
    let gap = ListenerSupervisorGap {
        generation,
        last_worker_registration: None,
    };
    let stop = |gap| {
        run_listener_supervisor_exit(
            &fixture.cfg,
            &fixture.state,
            Some("fixture"),
            false,
            gap,
            native.clone(),
        )
        .map(|report| {
            serde_json::from_str::<Value>(&report).unwrap()["stop_requested"]
                .as_bool()
                .unwrap()
        })
        .unwrap()
    };
    assert!(!stop(gap.clone()));
    {
        let supervisor = MailboxRecord::open(&supervisor_path).unwrap();
        supervisor
            .publish(Uuid::now_v7().to_string().as_bytes())
            .unwrap();
        assert!(!stop(gap.clone()));
    }
    let supervisor = MailboxRecord::open(&supervisor_path).unwrap();
    supervisor
        .publish(gap.generation.to_string().as_bytes())
        .unwrap();
    assert_eq!(
        ListenerSupervisorGap::observe(&fixture.binding).unwrap(),
        Some(gap.clone())
    );
    stop_after_native_exit(&fixture.binding, native.clone()).unwrap();
    assert!(stop(gap.clone()));
    let record = MailboxRecord::read_current(&fixture.managed.join("session-exit"))
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&record).unwrap(),
        json!({
            "registration": generation.to_string(),
            "native": {"harness": "pi", "session": "fixture-session"},
        })
    );
    assert_eq!(
        ListenerSessionExit::for_native(&fixture.managed, &native).unwrap(),
        Some(ListenerSessionExit {
            registration: generation,
            native: Some(native.clone()),
        })
    );
    assert_eq!(
        fixture.health(Some(&native))["lifecycle"]["state"],
        "expected_session_exit"
    );
    run_listener_stop(&fixture.cfg, &fixture.state, Some("fixture"), false).unwrap();
    assert!(!stop(gap));
    assert!(ListenerSessionExit::read(&fixture.managed)
        .unwrap()
        .is_none());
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
    {
        let _missing = MailboxRecord::open(&fixture.binding.join(WAKE_PROFILE_MISSING)).unwrap();
        let unpaired = observe();
        assert_eq!(unpaired["stream"], "ready");
        assert_eq!(
            unpaired["harness"],
            json!({"state": "unknown", "reason": "unpaired"})
        );
        assert_eq!(unpaired["automatic_wake"], "profile_required");
        assert!(unpaired.get("codex_wake").is_none());
    }

    let dsh = MailboxRecord::open(&fixture.binding.join("dsh-managed-wake")).unwrap();
    dsh.publish(b"{").unwrap();
    let reconcile = MailboxRecord::open(&fixture.managed.join("wake-reconcile")).unwrap();
    reconcile.publish(br#""verifying""#).unwrap();
    let partial = observe();
    assert_eq!(partial["stream"], "ready");
    assert_eq!(
        partial["harness"],
        json!({"state": "unknown", "reason": "unpaired"})
    );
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
    assert_eq!(
        partial["harness"],
        json!({"observer": "kimi_code_cli", "state": "unknown", "reason": "status_unavailable"})
    );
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
