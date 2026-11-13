//! Actual private pipes and Python wire codec, not original source custody.
use super::mailbox_ready::{call, probe};
use super::*;
use crate::HOST_CONTROL_FRAME_BYTES;
use serde_json::{json, Value};

fn message() -> Value {
    json!({"protocol":5,"kind":"mailbox_source_completed","call":call(),
        "response_bytes":17,"response_sha256":"c".repeat(64),"calls":1,
        "input_tokens":null,"output_tokens":0})
}
fn frame(payload: &[u8]) -> Vec<u8> {
    let mut result = (payload.len() as u32).to_be_bytes().to_vec();
    result.extend(payload);
    result
}
fn assert_spent(control: &MailboxSourceControl) {
    assert_eq!(
        control
            .receive_completed(&call(), Instant::now() + MAX_WAIT)
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
}

#[test]
fn mailbox_source_completed_physical_python_wire_preserves_null_zero_and_max_counts() {
    for (input, output, negative_zero) in [
        (None, None, false),
        (None, Some(0), false),
        (Some(0), None, false),
        (Some(i64::MAX as u64), Some(i64::MAX as u64), false),
        (Some(0), Some(0), true),
    ] {
        let mut value = message();
        value["input_tokens"] = json!(input);
        value["output_tokens"] = json!(output);
        value["response_bytes"] = json!(if negative_zero { 2 * 1024 * 1024 } else { 17 });
        let labels = serde_json::to_string(&value).unwrap();
        let patch = if negative_zero {
            "    payload=payload.replace(b'\"input_tokens\":0',b'\"input_tokens\":-0')\n    assert parse_completed(payload).input_tokens==0"
        } else {
            "    assert parse_completed(payload).calls==1"
        };
        let writing = format!(
            r#"    import json
    from harness_mailbox_source_messages import completed_frame,parse_completed
    payload=completed_frame(json.loads({labels:?}))[4:]
{patch}
    data=len(payload).to_bytes(4,'big')+payload
    for offset in range(0,len(data),3):write(data[offset:offset+3])"#
        );
        let (peer, control) = probe(&writing);
        let received = control
            .receive_completed(&call(), Instant::now() + MAX_WAIT)
            .unwrap();
        assert_eq!(
            received.response_bytes(),
            value["response_bytes"].as_u64().unwrap()
        );
        assert_eq!(received.response_sha256(), "c".repeat(64));
        assert_eq!(received.calls(), 1);
        assert_eq!(received.input_tokens(), input);
        assert_eq!(received.output_tokens(), output);
        received.check_call(&call()).unwrap();
        let mut foreign = call();
        foreign["sequence"] = json!(2);
        assert!(received.check_call(&foreign).is_err());
        assert!(!format!("{received:?}").contains("physical_ready_scope"));
        assert_spent(&control);
        drop(control);
        peer.finish();
    }
}

#[test]
fn mailbox_source_completed_physical_closed_faults_and_eof_spend_the_read() {
    let good = message();
    let mut faults = Vec::new();
    for (name, bad) in [
        ("protocol", json!(1)),
        ("kind", json!("mailbox_source_ready")),
        ("calls", json!(true)),
        ("calls", json!(0)),
        ("calls", json!(1.0)),
        ("response_bytes", json!(0)),
        ("response_bytes", json!(2 * 1024 * 1024 + 1)),
        ("response_bytes", json!(true)),
        ("response_sha256", json!("C".repeat(64))),
        ("response_sha256", json!("c".repeat(63))),
        ("input_tokens", json!(true)),
        ("input_tokens", json!(-1)),
        ("input_tokens", json!(0.0)),
        ("input_tokens", json!(-0.0)),
        ("output_tokens", json!(i64::MAX as u64 + 1)),
        ("output_tokens", json!("0")),
        ("output_tokens", json!([])),
    ] {
        let mut value = good.clone();
        value[name] = bad;
        faults.push(frame(&serde_json::to_vec(&value).unwrap()));
    }
    for field in ["input_tokens", "output_tokens", "response_sha256"] {
        let mut value = good.clone();
        value.as_object_mut().unwrap().remove(field);
        faults.push(frame(&serde_json::to_vec(&value).unwrap()));
    }
    for (field, bad) in [("sequence", json!(2)), ("work", json!("/foreign"))] {
        let mut value = good.clone();
        value["call"][field] = bad;
        faults.push(frame(&serde_json::to_vec(&value).unwrap()));
    }
    let mut value = good.clone();
    value["unknown"] = Value::Null;
    faults.push(frame(&serde_json::to_vec(&value).unwrap()));
    let raw = serde_json::to_string(&good).unwrap();
    for duplicate in [
        raw.replace("\"calls\":1", "\"calls\":1,\"calls\":1"),
        raw.replace("\"sequence\":1", "\"sequence\":1,\"sequence\":1"),
        raw.replace("\"output_tokens\":0", "\"output_tokens\":0e0"),
    ] {
        faults.push(frame(duplicate.as_bytes()));
    }
    faults.push(frame(&[0xff]));
    faults.push(vec![0, 0, 0, 0]);
    faults.push(
        ((HOST_CONTROL_FRAME_BYTES + 1) as u32)
            .to_be_bytes()
            .to_vec(),
    );
    let mut extra = frame(raw.as_bytes());
    extra.push(b'x');
    faults.push(extra);
    for bytes in faults {
        let (peer, control) = probe(&format!("    write(bytes({bytes:?}))"));
        assert_eq!(
            control
                .receive_completed(&call(), Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_spent(&control);
        drop(control);
        peer.finish();
    }
    for bytes in [vec![], vec![0, 0], vec![0, 0, 0, 10, b'{', b'}']] {
        let (peer, control) = probe(&format!("    write(bytes({bytes:?}))"));
        assert_eq!(
            control
                .receive_completed(&call(), Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_spent(&control);
        drop(control);
        peer.finish();
    }
}

#[test]
fn mailbox_source_completed_physical_first_cut_and_stopped_reader_cannot_retry() {
    let bytes = frame(&serde_json::to_vec(&message()).unwrap());
    let writing = format!(
        "    write(bytes({bytes:?}))\n    sys.stdout.buffer.write(b'R')\n    sys.stdout.buffer.flush()\n    assert read(1)==b''"
    );
    let (peer, control) = probe(&writing);
    // The independent marker is sent only after the complete metadata frame.
    // Establish actual EOF backpressure before starting the original read cut.
    let output = peer.child.as_ref().unwrap().stdout.as_ref().unwrap();
    fcntl_setfl(output, fcntl_getfl(output).unwrap() | OFlags::NONBLOCK).unwrap();
    let marker_cut = Instant::now() + Duration::from_secs(2);
    loop {
        assert!(Instant::now() < marker_cut);
        let mut marker = [0];
        match rustix::io::read(output, &mut marker) {
            Ok(1) => {
                assert_eq!(marker, [b'R']);
                break;
            }
            Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => {
                std::thread::sleep(Duration::from_millis(1));
            }
            result => panic!("actual completed-frame marker required: {result:?}"),
        }
    }
    let cut = Instant::now() + Duration::from_millis(40);
    assert_eq!(
        control.receive_completed(&call(), cut).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    assert!(Instant::now() >= cut);
    assert_spent(&control);
    drop(control);
    peer.finish();

    let control = MailboxSourceControl::create().unwrap();
    control.stop_handle().cancel().unwrap();
    assert_eq!(
        control
            .receive_completed(&call(), Instant::now() + MAX_WAIT)
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidData
    );
    assert_spent(&control);
}
