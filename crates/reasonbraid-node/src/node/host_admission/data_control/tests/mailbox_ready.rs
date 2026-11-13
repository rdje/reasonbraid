//! Physical two-pipe controls only; no original source bootstrap/Call or grant.
use super::*;
use serde_json::{json, Value};

pub(super) fn call() -> Value {
    json!({"protocol":5,"kind":"guest_mailbox_call","scope_id":"physical_ready_scope",
        "sequence":1,"work":"target/physical-ready/work","request_bytes":1,"output_tokens":1,
        "request_sha256":"a".repeat(64),"input_sha256":"b".repeat(64)})
}
fn frame(call: &Value) -> Vec<u8> {
    let bytes = serde_json::to_vec(&json!({"protocol":5,"kind":"mailbox_source_ready",
        "call":call,"response_bytes":2*1024*1024}))
    .unwrap();
    let mut frame = (bytes.len() as u32).to_be_bytes().to_vec();
    frame.extend(bytes);
    frame
}
pub(super) fn probe(writing: &str) -> (Probe, MailboxSourceControl) {
    let script = format!(
        r#"
import sys,time,selectors
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_data_control import FixedDataControl
owner=FixedDataControl.from_stdio()
cut=time.monotonic()+5
def write(data):
    with selectors.DefaultSelector() as selector:
        selector.register(owner.write_fileno(),selectors.EVENT_WRITE)
        while data:
            assert time.monotonic()<cut
            if not selector.select(.05):continue
            try:count=owner.send(data)
            except BlockingIOError:continue
            assert count>0
            data=data[count:]
def read(count):
    data=bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(owner,selectors.EVENT_READ)
        while len(data)<count:
            assert time.monotonic()<cut
            if not selector.select(.05):continue
            try:piece=owner.recv(count-len(data))
            except BlockingIOError:continue
            if not piece:break
            data.extend(piece)
    return bytes(data)
try:
{writing}
finally:
    owner.close()
    owner.finish()
"#
    );
    let mut probe = Probe::start(&script);
    probe.publish();
    let control = MailboxSourceControl {
        control: probe.control.take().unwrap(),
        ready_attempted: AtomicBool::new(false),
        dispatch_attempted: AtomicBool::new(false),
        completed_attempted: AtomicBool::new(false),
    };
    (probe, control)
}

#[test]
fn mailbox_source_dispatch_writes_actual_ready_derived_frame_for_python_once() {
    let expected = call();
    let labels = serde_json::to_string(&expected).unwrap();
    let writing = format!(
        r#"    import json
    from harness_mailbox_source_messages import ready_frame,parse_dispatch
    from harness_mailbox_call_wire import call_frame,parse_call
    call=json.loads({labels:?})
    write(ready_frame({{'protocol':5,'kind':'mailbox_source_ready','call':call,'response_bytes':2*1024*1024}}))
    size=int.from_bytes(read(4),'big')
    assert 1<=size<=4096
    payload=read(size)
    assert len(payload)==size
    dispatch=parse_dispatch(payload)
    assert dispatch.call==parse_call(call_frame(call)[4:])
    assert dispatch.response_bytes==2*1024*1024
    assert json.loads(payload)=={{'protocol':5,'kind':'mailbox_source_dispatch','call':call,'response_bytes':2*1024*1024}}
    assert read(1)==b''"#
    );
    let (probe, control) = probe(&writing);
    let cut = Instant::now() + MAX_WAIT;
    let ready = control.receive_ready(&expected, cut).unwrap();
    control.send_dispatch(&ready, cut, || Ok(())).unwrap();
    assert_eq!(
        control
            .send_dispatch(&ready, cut, || Ok(()))
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    drop(control);
    probe.finish();
}

#[test]
fn mailbox_source_dispatch_expired_and_stopped_attempts_cannot_restart_or_send() {
    let expected = call();
    let labels = serde_json::to_string(&expected).unwrap();
    let writing = format!(
        r#"    import json
    from harness_mailbox_source_messages import ready_frame
    call=json.loads({labels:?})
    write(ready_frame({{'protocol':5,'kind':'mailbox_source_ready','call':call,'response_bytes':2*1024*1024}}))
    assert read(1)==b''"#
    );
    for stopped in [false, true] {
        let (probe, control) = probe(&writing);
        let cut = Instant::now() + MAX_WAIT;
        let ready = control.receive_ready(&expected, cut).unwrap();
        if stopped {
            control.control.cancel().unwrap();
        }
        let attempted_cut = if stopped { cut } else { Instant::now() };
        assert_eq!(
            control
                .send_dispatch(&ready, attempted_cut, || Ok(()))
                .unwrap_err()
                .kind(),
            if stopped {
                io::ErrorKind::InvalidData
            } else {
                io::ErrorKind::TimedOut
            }
        );
        assert_eq!(
            control
                .send_dispatch(&ready, cut, || Ok(()))
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        drop(control);
        probe.finish();
    }
}

#[test]
fn mailbox_source_dispatch_rechecks_guard_after_backpressure_before_any_frame_bytes() {
    let barrier =
        reasonbraid_core::fixture::Fixture::create("dispatch-pipe-barrier", "guard").unwrap();
    let path = serde_json::to_string(barrier.join("released").to_str().unwrap()).unwrap();
    let expected = call();
    let labels = serde_json::to_string(&expected).unwrap();
    let writing = format!(
        r#"    import json
    from harness_mailbox_source_messages import ready_frame
    call=json.loads({labels:?})
    write(ready_frame({{'protocol':5,'kind':'mailbox_source_ready','call':call,'response_bytes':2*1024*1024}}))
    release=Path(json.loads({path:?}))
    while not release.exists():
        assert time.monotonic()<cut
        time.sleep(.005)
    expected=int(release.read_text())
    observed=0
    while True:
        piece=read(4096)
        assert piece==b'x'*len(piece)
        observed+=len(piece)
        if not piece:break
    assert observed==expected"#
    );
    let (probe, control) = probe(&writing);
    let cut = Instant::now() + MAX_WAIT;
    let ready = control.receive_ready(&expected, cut).unwrap();
    let mut filled = 0;
    {
        let writer = control.control.writer.lock().unwrap();
        let fd = &writer.as_ref().unwrap().fd;
        loop {
            match rustix::io::write(fd, &[b'x'; 512]) {
                Ok(count) if count > 0 => filled += count,
                Err(rustix::io::Errno::AGAIN) => break,
                result => panic!("actual pipe fill failed: {result:?}"),
            }
            assert!(filled <= 4 * 1024 * 1024);
        }
    }
    assert!(filled > 0);
    let checks = std::sync::atomic::AtomicUsize::new(0);
    let refused = control.send_dispatch(&ready, cut, || {
        if checks.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(())
        } else {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        }
    });
    let duplicate = control.send_dispatch(&ready, cut, || Ok(()));
    // Release and consume the actual peer before testing the decisive result.
    std::fs::write(barrier.join("released"), filled.to_string()).unwrap();
    drop(control);
    probe.finish();
    assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(duplicate.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(checks.load(Ordering::SeqCst), 2);
}

#[test]
fn mailbox_source_dispatch_guard_cannot_cross_the_original_write_cut() {
    let expected = call();
    let labels = serde_json::to_string(&expected).unwrap();
    let writing = format!(
        r#"    import json
    from harness_mailbox_source_messages import ready_frame
    call=json.loads({labels:?})
    write(ready_frame({{'protocol':5,'kind':'mailbox_source_ready','call':call,'response_bytes':2*1024*1024}}))
    assert read(1)==b''"#
    );
    let (probe, control) = probe(&writing);
    let ready = control
        .receive_ready(&expected, Instant::now() + MAX_WAIT)
        .unwrap();
    let cut = Instant::now() + Duration::from_millis(100);
    let entered = AtomicBool::new(false);
    let refused = control.send_dispatch(&ready, cut, || {
        entered.store(true, Ordering::SeqCst);
        while Instant::now() < cut {
            std::thread::sleep(cut.saturating_duration_since(Instant::now()));
        }
        Ok(())
    });
    drop(control);
    probe.finish();
    assert!(entered.load(Ordering::SeqCst));
    assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::TimedOut);
}
#[test]
fn mailbox_source_ready_reads_actual_python_encoder_fragmented_frame_once() {
    let expected = call();
    let labels = serde_json::to_string(&expected).unwrap();
    let writing = format!(
        r#"    import json
    from harness_mailbox_source_messages import ready_frame
    from harness_private_store import Refused
    call=json.loads({labels:?})
    for outer in (True,False):
        bad={{'protocol':5,'kind':'mailbox_source_ready','call':dict(call),'response_bytes':2*1024*1024}}
        if outer:bad['kind']={{'mailbox_source_ready':None}}
        else:bad['call']['kind']={{'guest_mailbox_call':None}}
        try:ready_frame(bad)
        except Refused:pass
        else:raise AssertionError('producer accepted object kind')
    data=ready_frame({{'protocol':5,'kind':'mailbox_source_ready','call':call,'response_bytes':2*1024*1024}})
    for byte in data:write(bytes([byte]))"#
    );
    let (probe, control) = probe(&writing);
    let ready = control
        .receive_ready(&expected, Instant::now() + MAX_WAIT)
        .unwrap();
    assert_eq!(ready.response_bytes(), 2 * 1024 * 1024);
    ready.check_call(&expected).unwrap();
    let mut foreign = expected.clone();
    foreign["sequence"] = json!(2);
    assert!(ready.check_call(&foreign).is_err());
    assert_eq!(
        control
            .receive_ready(&expected, Instant::now() + MAX_WAIT)
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    drop(control);
    probe.finish();
}
#[test]
fn mailbox_source_ready_refuses_closed_schema_wrong_call_and_response_bound() {
    let expected = call();
    // The public untrusted Call DATA deserializer keeps its closed literal
    // contract as well as rejecting alternate JSON representations.
    for kind in [json!("guest_call"), json!({"guest_mailbox_call":null})] {
        let mut value = expected.clone();
        value["kind"] = kind;
        assert!(serde_json::from_value::<crate::MailboxStartupCallData>(value).is_err());
    }
    let valid: Value = serde_json::from_slice(&frame(&expected)[4..]).unwrap();
    let mut cases = Vec::new();
    for (field, bad) in [
        ("protocol", json!(true)),
        ("protocol", json!(4)),
        ("kind", json!("mailbox_source_dispatch")),
        ("kind", json!({"mailbox_source_ready":null})),
        ("response_bytes", json!(2 * 1024 * 1024 - 1)),
        ("response_bytes", json!("2097152")),
        ("extra", json!(1)),
    ] {
        let mut value = valid.clone();
        value[field] = bad;
        cases.push(serde_json::to_vec(&value).unwrap());
    }
    for (field, bad) in [
        ("sequence", json!(2)),
        ("kind", json!({"guest_mailbox_call":null})),
        ("work", json!("target/foreign/work")),
        ("request_sha256", json!("c".repeat(64))),
        ("input_sha256", json!("d".repeat(64))),
        ("request_bytes", json!(true)),
        ("scope_id", json!("foreign")),
        ("extra", json!(1)),
    ] {
        let mut value = valid.clone();
        value["call"][field] = bad;
        cases.push(serde_json::to_vec(&value).unwrap());
    }
    cases.push(br#"{"protocol":5,"protocol":5,"kind":"mailbox_source_ready"}"#.to_vec());
    cases.push(vec![0xff]);
    cases.push(
        serde_json::to_vec(&valid)
            .unwrap()
            .into_iter()
            .chain(b"x".to_vec())
            .collect(),
    );
    let mut accepted = Vec::new();
    for payload in cases {
        let label = String::from_utf8_lossy(&payload).into_owned();
        let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
        bytes.extend(payload);
        let writing = format!("    write(bytes({bytes:?}))");
        let (probe, control) = probe(&writing);
        match control.receive_ready(&expected, Instant::now() + MAX_WAIT) {
            Ok(_) => accepted.push(label),
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::InvalidData),
        }
        assert_eq!(
            control
                .receive_ready(&expected, Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        drop(control);
        probe.finish();
    }
    assert!(
        accepted.is_empty(),
        "malformed Ready accepted: {accepted:?}"
    );
}
#[test]
fn mailbox_source_ready_bounds_prefix_truncation_eof_and_first_cut() {
    for (bytes, kind) in [
        (vec![0, 0, 0, 0], io::ErrorKind::InvalidData),
        (
            ((crate::HOST_CONTROL_FRAME_BYTES + 1) as u32)
                .to_be_bytes()
                .to_vec(),
            io::ErrorKind::InvalidData,
        ),
        (vec![0, 0], io::ErrorKind::UnexpectedEof),
        (vec![0, 0, 0, 2, b'{'], io::ErrorKind::UnexpectedEof),
    ] {
        let (probe, control) = probe(&format!("    write(bytes({bytes:?}))"));
        assert_eq!(
            control
                .receive_ready(&call(), Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            kind
        );
        drop(control);
        probe.finish();
    }
    // Confirm actual bootstrap adoption before an already-expired Ready read
    // returns without I/O and the parent closes the bootstrap peer.
    let (probe, control) = probe("    write(b'fixture')");
    let mut barrier = [0; 7];
    control
        .read_exact_until(&mut barrier, Instant::now() + MAX_WAIT)
        .unwrap();
    assert_eq!(&barrier, b"fixture");
    assert_eq!(
        control
            .receive_ready(&call(), Instant::now())
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert_eq!(
        control
            .receive_ready(&call(), Instant::now() + MAX_WAIT)
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    drop(control);
    probe.finish();
}
