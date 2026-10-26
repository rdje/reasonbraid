//! Actual held source/private work, without a worker, key or process launch.
use super::*;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::time::Instant;

use reasonbraid_node::HostFixtureConfig;

fn relative(path: &std::path::Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_string()
}
fn config(work: &std::path::Path, lifetime: u64) -> HostFixtureConfig {
    HostFixtureConfig::new(
        "target/private/provider.json",
        &relative(work),
        12345,
        lifetime,
    )
    .unwrap()
}
fn private(path: &std::path::Path) {
    DirBuilder::new().mode(0o700).create(path).unwrap();
}

#[tokio::test]
async fn bound_host_fixture_sources_keep_original_custody_and_private_local_work() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) = host_calls::active(&stub, "held-fixture-source").await;
    let work = fixture.join("worker");
    private(&work);
    let control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let id = control.hold().call_id.clone();
    let prepared = control.prepare_fixture(config(&work, 5000)).unwrap();
    prepared.check().unwrap();
    assert_eq!(prepared.hold().call_id, id);
    assert_eq!(prepared.hold().scope_id, turn.scope().scope_id);
    assert_eq!(prepared.config().work(), relative(&work));
    assert!(!format!("{prepared:?}").contains(prepared.config().work()));
    assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    // Renaming private work and creating identical-looking replacement must
    // not rebind the held launch preparation to the new directory.
    let original = fixture.join("original-worker");
    fs::rename(&work, &original).unwrap();
    private(&work);
    assert!(prepared.check().is_err());
    drop(prepared);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());

    for case in [
        "public",
        "symlink",
        "missing",
        "mode-change",
        "over-hold",
        "transferred",
        "offered",
    ] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, turn) = host_calls::active(&stub, case).await;
        let work = fixture.join("worker");
        if case == "symlink" {
            symlink(&original, &work).unwrap();
        } else if case != "missing" {
            private(&work);
        }
        if case == "public" {
            fs::set_permissions(&work, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut control = turn
            .reserve_call(host_calls::one())
            .await
            .unwrap()
            .prepare_control()
            .unwrap();
        let id = control.hold().call_id.clone();
        let mut peer = None;
        if matches!(case, "transferred" | "offered") {
            peer = Some(UnixStream::from(control.take_worker_fd().unwrap()));
        }
        if case == "offered" {
            control
                .send_prepare(
                    &config(&work, 5000),
                    Instant::now() + Duration::from_secs(1),
                )
                .unwrap();
        }
        let cfg = config(&work, if case == "over-hold" { 11000 } else { 5000 });
        if case == "mode-change" {
            let prepared = control.prepare_fixture(cfg).unwrap();
            fs::set_permissions(&work, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(prepared.check().is_err());
            drop(prepared);
        } else {
            let (_error, original_control) = control.prepare_fixture(cfg).unwrap_err().into_parts();
            assert_eq!(original_control.hold().call_id, id);
            assert_eq!(original_control.hold().scope_id, turn.scope().scope_id);
            assert_eq!(original_control.hold().maximum, host_calls::one());
            drop(original_control);
        }
        drop(peer);
        assert_eq!(
            local.consumed().await,
            host_calls::parent(),
            "{case}: no refund"
        );
        assert!(node
            .journal()
            .host_call_facts(&id)
            .await
            .unwrap()
            .is_empty());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}
