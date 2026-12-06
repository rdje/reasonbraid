//! Original-call preparation data over the owned pair, with no worker/grant.
use super::*;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Instant;

use reasonbraid_node::HostFixtureConfig;

fn config(lifetime_ms: u64) -> HostFixtureConfig {
    HostFixtureConfig::new(
        "target/private/provider.json",
        "target/private/attempts/worker",
        12345,
        lifetime_ms,
    )
    .unwrap()
}

#[tokio::test]
async fn bound_host_prepare_offer_preserves_original_binding_caps_and_single_use() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, turn) = host_calls::active(&stub, "bound-prepare-offer").await;
    let mut control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let original = control.hold().clone();
    let mut peer = UnixStream::from(control.take_worker_fd().unwrap());
    peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let data = config(5000);
    assert_eq!(data.profile(), "target/private/provider.json");
    assert_eq!(data.work(), "target/private/attempts/worker");
    assert_eq!(data.port(), 12345);
    assert_eq!(data.lifetime_ms(), 5000);
    assert!(!format!("{data:?}").contains(data.profile()));
    control
        .send_prepare(&data, Instant::now() + Duration::from_secs(1))
        .unwrap();
    let mut prefix = [0; 4];
    peer.read_exact(&mut prefix).unwrap();
    let size = u32::from_be_bytes(prefix) as usize;
    assert!(size > 0 && size <= 4096);
    let mut bytes = vec![0; size];
    peer.read_exact(&mut bytes).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        json!({
            "protocol":1,"kind":"prepare","scope_id":original.scope_id,
            "call_id":original.call_id,"profile":data.profile(),"work":data.work(),
            "port":12345,"lifetime_ms":5000
        })
    );
    assert!(control
        .send_prepare(&config(1), Instant::now() + Duration::from_secs(1))
        .is_err());
    assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
    assert!(node
        .journal()
        .host_call_facts(&original.call_id)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    drop(control);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());

    for path in [
        "",
        "/outside",
        "target/../outside",
        "target//private",
        ".git/config",
        "target/./private",
        "target/private/",
        "target/private name",
        "target/é",
    ] {
        assert!(
            HostFixtureConfig::new(path, "target/work", 1, 1).is_err(),
            "{path}"
        );
        assert!(
            HostFixtureConfig::new("target/profile", path, 1, 1).is_err(),
            "{path}"
        );
    }
    for path in [
        "a".repeat(1025),
        (0..17).map(|_| "part").collect::<Vec<_>>().join("/"),
        "a".repeat(256),
    ] {
        assert!(HostFixtureConfig::new(&path, "target/work", 1, 1).is_err());
    }
    for (profile, work, port, lifetime) in [
        ("same", "same", 1, 1),
        ("p", "w", 0, 1),
        ("p", "w", 1, 0),
        ("p", "w", 1, 30001),
    ] {
        assert!(HostFixtureConfig::new(profile, work, port, lifetime).is_err());
    }

    for case in [
        "not-transferred",
        "expired",
        "far",
        "over-hold",
        "peer-closed",
        "after-ready",
    ] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, turn) = host_calls::active(&stub, case).await;
        let mut control = turn
            .reserve_call(host_calls::one())
            .await
            .unwrap()
            .prepare_control()
            .unwrap();
        let id = control.hold().call_id.clone();
        let mut peer = if case == "not-transferred" {
            None
        } else {
            let stream = UnixStream::from(control.take_worker_fd().unwrap());
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            Some(stream)
        };
        if case == "after-ready" {
            let raw = serde_json::to_vec(&json!({"protocol":1,"kind":"ready",
                "scope_id":control.hold().scope_id,"call_id":control.hold().call_id,
                "request_bytes":16,"output_tokens":8,"response_bytes":32}))
            .unwrap();
            let stream = peer.as_mut().unwrap();
            stream.write_all(&(raw.len() as u32).to_be_bytes()).unwrap();
            stream.write_all(&raw).unwrap();
            control
                .receive_ready(Instant::now() + Duration::from_secs(5))
                .unwrap();
        }
        if case == "peer-closed" {
            drop(peer.take());
        }
        let deadline = match case {
            "expired" => Instant::now(),
            "far" => Instant::now() + Duration::from_secs(10),
            _ => Instant::now() + Duration::from_secs(1),
        };
        let data = config(if case == "over-hold" { 11000 } else { 5000 });
        assert!(control.send_prepare(&data, deadline).is_err(), "{case}");
        assert!(
            control
                .send_prepare(&config(1), Instant::now() + Duration::from_secs(1))
                .is_err(),
            "no retry {case}"
        );
        if let Some(peer) = peer.as_mut() {
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
        }
        assert_eq!(control.hold().call_id, id);
        assert!(node
            .journal()
            .host_call_facts(&id)
            .await
            .unwrap()
            .is_empty());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        drop(control);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(stub.events().is_empty());
    }
}
