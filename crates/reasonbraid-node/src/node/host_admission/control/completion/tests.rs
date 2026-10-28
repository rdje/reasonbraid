//! Actual local streams; peer data is synthetic and proves no producer origin.
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use super::super::ControlChannel;
use super::*;
use serde_json::json;

fn original() -> Value {
    json!({"protocol":1,"kind":"completed","scope_id":"original-scope","call_id":"original-call",
        "calls":1,"input_tokens":null,"output_tokens":0})
}
fn packet(body: &[u8]) -> Vec<u8> {
    let mut bytes = (body.len() as u32).to_be_bytes().to_vec();
    bytes.extend_from_slice(body);
    bytes
}
fn through(bytes: &[u8]) -> io::Result<HostFixtureCompletion> {
    let (reader, mut peer) = UnixStream::pair().unwrap();
    let mut reader = ControlChannel::legacy(reader);
    peer.write_all(bytes).unwrap();
    drop(peer);
    read_completion(
        &mut reader,
        "original-scope",
        "original-call",
        Instant::now() + Duration::from_secs(1),
    )
}

#[test]
fn fixture_completion_queued_closed_peer_and_independent_counts() {
    for (input, output) in [
        (None, Some(0)),
        (Some(i64::MAX as u64), None),
        (Some(7), Some(9)),
    ] {
        let mut value = original();
        value["input_tokens"] = json!(input);
        value["output_tokens"] = json!(output);
        let completion = through(&packet(&serde_json::to_vec(&value).unwrap())).unwrap();
        assert_eq!(completion.calls(), 1);
        assert_eq!(completion.input_tokens(), input);
        assert_eq!(completion.output_tokens(), output);
        assert!(!format!("{completion:?}").contains("original-scope"));
    }
}

#[test]
fn fixture_completion_strict_binding_schema_and_count_refusals() {
    for key in [
        "protocol",
        "kind",
        "scope_id",
        "call_id",
        "calls",
        "input_tokens",
        "output_tokens",
    ] {
        let mut value = original();
        value.as_object_mut().unwrap().remove(key);
        assert!(
            through(&packet(&serde_json::to_vec(&value).unwrap())).is_err(),
            "missing {key}"
        );
    }
    for (key, bad) in [
        ("protocol", json!(true)),
        ("protocol", json!(2)),
        ("kind", json!("ready")),
        ("scope_id", json!("foreign")),
        ("call_id", json!("foreign")),
        ("calls", json!(0)),
        ("calls", json!(2)),
        ("calls", json!(true)),
        ("input_tokens", json!(-1)),
        ("input_tokens", json!(true)),
        ("input_tokens", json!(1.0)),
        ("input_tokens", json!([])),
        ("output_tokens", json!({})),
        ("output_tokens", json!("0")),
        ("input_tokens", json!(i64::MAX as u64 + 1)),
        ("authority", json!(true)),
    ] {
        let mut value = original();
        value[key] = bad;
        assert!(
            through(&packet(&serde_json::to_vec(&value).unwrap())).is_err(),
            "field {key}"
        );
    }
    let duplicate = serde_json::to_string(&original())
        .unwrap()
        .replace("\"calls\":1", "\"calls\":1,\"calls\":1");
    assert!(through(&packet(duplicate.as_bytes())).is_err());
    for body in [b"not JSON".as_slice(), b"\xff".as_slice()] {
        assert!(through(&packet(body)).is_err());
    }
}

#[test]
fn fixture_completion_bounds_partial_eof_and_absolute_deadline() {
    for bytes in [
        vec![0, 0],
        vec![0; 4],
        (4097_u32).to_be_bytes().to_vec(),
        [30_u32.to_be_bytes().as_slice(), b"{}"].concat(),
        Vec::new(),
    ] {
        assert!(through(&bytes).is_err());
    }
    let (reader, _peer) = UnixStream::pair().unwrap();
    let mut reader = ControlChannel::legacy(reader);
    for deadline in [Instant::now(), Instant::now() + Duration::from_secs(6)] {
        assert!(read_completion(&mut reader, "original-scope", "original-call", deadline).is_err());
    }
    let error = read_completion(
        &mut reader,
        "original-scope",
        "original-call",
        Instant::now() + Duration::from_millis(20),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}
