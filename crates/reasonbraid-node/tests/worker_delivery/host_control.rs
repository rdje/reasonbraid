//! Synthetic peer declarations never confer authority or start a worker.
use super::*;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Instant;

use reasonbraid_node::HostCallControl;
use rustix::io::{fcntl_getfd, FdFlags};

fn frame(control: &HostCallControl<'_>) -> Value {
    json!({"protocol":1,"kind":"ready", "scope_id":control.hold().scope_id,
        "call_id":control.hold().call_id,"request_bytes":16,
        "output_tokens":8,"response_bytes":32})
}
fn send(peer: &mut UnixStream, bytes: &[u8]) {
    peer.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
    peer.write_all(bytes).unwrap();
}

#[tokio::test]
async fn bound_host_control_keeps_private_channel_original_custody_and_bounded_readiness() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, turn) = host_calls::active(&stub, "bound-control").await;
    let mut control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let original = control.hold().clone();
    let worker = control.take_worker_fd().unwrap();
    assert!(fcntl_getfd(&worker).unwrap().contains(FdFlags::CLOEXEC));
    assert!(control.take_worker_fd().is_err());
    let mut peer = UnixStream::from(worker);
    peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    send(&mut peer, &serde_json::to_vec(&frame(&control)).unwrap());
    let ready = control
        .receive_ready(Instant::now() + Duration::from_secs(1))
        .unwrap();
    assert_eq!(ready.request_bytes(), 16);
    assert_eq!(ready.output_tokens(), 8);
    assert_eq!(ready.response_bytes(), 32);
    assert_eq!(control.hold().call_id, original.call_id);
    assert_eq!(control.hold().scope_id, original.scope_id);
    assert_eq!(control.hold().maximum, original.maximum);
    assert!(node
        .journal()
        .host_call_facts(&original.call_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    drop(control);
    assert_eq!(
        peer.read(&mut [0; 1]).unwrap(),
        0,
        "drop closes original controller"
    );
    assert_eq!(local.consumed().await, host_calls::parent());

    // Use a fresh turn/fixture per refusal; no spend permission derives from a
    // serialized declaration or a previous channel's identifiers.
    for case in [
        "scope",
        "call",
        "version",
        "kind",
        "unknown",
        "duplicate",
        "request-cap",
        "output-cap",
        "response-cap",
        "zero",
        "oversize",
        "empty",
        "partial",
        "eof",
        "expired",
        "far-deadline",
        "timeout",
        "not-transferred",
        "twice",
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
        if case == "not-transferred" {
            assert!(control
                .receive_ready(Instant::now() + Duration::from_secs(1))
                .is_err());
            assert!(control.take_worker_fd().is_err());
        } else {
            let mut peer = UnixStream::from(control.take_worker_fd().unwrap());
            peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            let mut value = frame(&control);
            let mut deadline = Instant::now() + Duration::from_secs(1);
            match case {
                "scope" => value["scope_id"] = json!("foreign"),
                "call" => value["call_id"] = json!(original.call_id),
                "version" => value["protocol"] = json!(2),
                "kind" => value["kind"] = json!("grant"),
                "unknown" => value["authority"] = json!(true),
                "request-cap" => value["request_bytes"] = json!(33),
                "output-cap" => value["output_tokens"] = json!(11),
                "response-cap" => value["response_bytes"] = json!(33),
                "zero" => value["request_bytes"] = json!(0),
                "expired" => deadline = Instant::now(),
                "far-deadline" => deadline += Duration::from_secs(10),
                "timeout" => deadline = Instant::now() + Duration::from_millis(20),
                _ => {}
            }
            if case == "duplicate" {
                let mut bytes = serde_json::to_vec(&value).unwrap();
                bytes.pop();
                bytes.extend_from_slice(b",\"protocol\":1}");
                send(&mut peer, &bytes);
            } else if case == "oversize" {
                peer.write_all(&4097_u32.to_be_bytes()).unwrap();
            } else if case == "empty" {
                peer.write_all(&0_u32.to_be_bytes()).unwrap();
            } else if case == "partial" {
                peer.write_all(&[0, 0]).unwrap();
            } else if !matches!(case, "eof" | "timeout") {
                send(&mut peer, &serde_json::to_vec(&value).unwrap());
            }
            if matches!(case, "eof" | "partial") {
                peer.shutdown(std::net::Shutdown::Write).unwrap();
            }
            if case == "twice" {
                control.receive_ready(deadline).unwrap();
            }
            assert!(control.receive_ready(deadline).is_err(), "{case}");
            assert!(
                control
                    .receive_ready(Instant::now() + Duration::from_secs(1))
                    .is_err(),
                "no retry {case}"
            );
            // Unread invalid data can make the peer observe reset rather than
            // EOF; either way the controller must be closed, never waiting.
            match peer.read(&mut [0; 1]) {
                Ok(0) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::BrokenPipe
                    ) => {}
                other => panic!("{case}: closed controller expected, got {other:?}"),
            }
        }
        assert!(
            node.journal()
                .host_call_facts(&id)
                .await
                .unwrap()
                .is_empty(),
            "{case}: no marker"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        drop(control);
        assert_eq!(
            local.consumed().await,
            host_calls::parent(),
            "{case}: no refund"
        );
    }
}
