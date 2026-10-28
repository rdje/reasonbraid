use super::*;
use std::io::{IoSlice, Write};
use std::mem::MaybeUninit;
use std::os::fd::AsFd;

use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

fn frame(status: u8, payload: &[u8]) -> Vec<u8> {
    let mut data = b"RB-RAW-RESULT-1\n".to_vec();
    data.push(status);
    data.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    data.extend_from_slice(payload);
    data
}

#[test]
fn raw_read_wire_refuses_inexact_incomplete_and_unbounded_data() {
    assert_eq!(
        wire::request(4, 4).unwrap(),
        b"RB-RAW-READ-1\n\0\0\0\x04\0\0\0\x04"
    );
    assert_eq!(wire::parse(&frame(0, b"DATA"), 4, 4).unwrap().data, b"DATA");
    assert_eq!(wire::parse(&frame(1, b"EOF"), 4, 4).unwrap().data, b"EOF");
    assert!(wire::parse(&frame(4, b""), 4, 4)
        .unwrap()
        .records
        .is_empty());
    for (minimum, maximum) in [(0, 1), (2, 1), (1, wire::MAX_READ + 1)] {
        assert!(wire::request(minimum, maximum).is_err());
    }
    for (status, payload) in [(0, b"".as_slice()), (1, b"DATA"), (4, b"x"), (5, b"")] {
        assert!(wire::parse(&frame(status, payload), 4, 4).is_err());
    }
    let mut extra = frame(0, b"DATA");
    extra.push(0);
    assert!(wire::parse(&extra, 4, 4).is_err());
    let record = r#"{"type":"builtins.OSError","errno":5,"message":"first"}"#;
    let second = record.replace("first", "second");
    let payload = format!("[{record},{second}]");
    let parsed = wire::parse(&frame(3, payload.as_bytes()), 4, 4).unwrap();
    let values = serde_json::to_value(&parsed.records).unwrap();
    assert_eq!(values[0]["message"], "first");
    assert_eq!(values[1]["message"], "second");
    for invalid in [
        r#"[{"type":"builtins.OSError","message":"missing errno"}]"#,
        r#"[{"type":"builtins.OSError","errno":5,"errno":5,"message":"duplicate"}]"#,
        r#"[{"type":"builtins.OSError","errno":5.5,"message":"fraction"}]"#,
        r#"[{"type":"builtins.OSError","errno":true,"message":"bool"}]"#,
        r#"[{"type":"builtins.OSError","errno":2147483648,"message":"range"}]"#,
        r#"[{"type":"bad name","errno":null,"message":"name"}]"#,
    ] {
        assert!(
            wire::parse(&frame(3, invalid.as_bytes()), 4, 4).is_err(),
            "{invalid}"
        );
    }
    let unicode = serde_json::json!([{
        "type":"builtins.OSError", "errno":5, "message":"\u{80}".repeat(40)
    }]);
    assert!(wire::parse(&frame(3, &serde_json::to_vec(&unicode).unwrap()), 4, 4).is_err());
    let del = serde_json::json!([{
        "type":"builtins.OSError", "errno":5, "message":"\u{7f}".repeat(40)
    }]);
    assert!(wire::parse(&frame(3, &serde_json::to_vec(&del).unwrap()), 4, 4).is_err());
    let large = format!("[{}]", vec![record; 320].join(","));
    assert!(large.len() > 16384);
    assert_eq!(
        wire::parse(&frame(3, large.as_bytes()), 4, 4)
            .unwrap()
            .records
            .len(),
        320
    );
    let excessive = format!("[{}]", vec![record; 321].join(","));
    assert!(wire::parse(&frame(3, excessive.as_bytes()), 4, 4).is_err());
}

fn consumed(owner: &mut RawReadAttempt) {
    assert!(owner.status.is_some());
    assert!(owner.child.is_none());
    assert!(owner.cleaned);
    assert!(owner.borrow.is_none());
    assert!(owner.command.is_none());
    assert!(owner.source.is_none());
    assert!(owner.program.is_none());
    assert!(owner.work.is_none());
    assert!(owner.result.is_none());
    assert!(owner.request.is_none());
    owner.finish_cleanup().unwrap(); // No child remains to wait or signal.
    assert!(owner.run().is_err()); // Never replay an already attempted read.
}

#[test]
#[ignore = "actual fixed Python/helper sockets; run selected under local environment"]
fn bound_raw_read_actual_fixed_helper_custody() {
    let (reader, _peer) = UnixStream::pair().unwrap();
    let mut unused = RawReadAttempt::new(&reader, 1, Instant::now() + MAX_WAIT).unwrap();
    unused.finish_cleanup().unwrap();
    assert!(unused.run().is_err());
    assert!(unused.source.is_none());
    assert!(unused.work.is_none());
    assert!(unused.program.is_none());
    assert!(unused.child.is_none());
    for nonblocking in [false, true] {
        let (reader, mut peer) = UnixStream::pair().unwrap();
        reader.set_nonblocking(nonblocking).unwrap();
        let original = fcntl_getfl(&reader).unwrap();
        peer.write_all(b"DATANEXT").unwrap();
        let mut first = RawReadAttempt::new(&reader, 4, Instant::now() + MAX_WAIT).unwrap();
        assert!(first.child.is_none());
        assert_eq!(first.run().unwrap(), b"DATA");
        assert_eq!(fcntl_getfl(&reader).unwrap(), original);
        assert_eq!(first.status.unwrap().code(), Some(0));
        consumed(&mut first);
        let mut next = RawReadAttempt::new(&reader, 4, Instant::now() + MAX_WAIT).unwrap();
        drop(reader); // The attempt owns the actual independent read borrow.
        drop(peer); // Valid queued bytes outlive the full peer.
        assert_eq!(next.run().unwrap(), b"NEXT");
        consumed(&mut next);
    }
    let (reader, mut peer) = UnixStream::pair().unwrap();
    let original = fcntl_getfl(&reader).unwrap();
    peer.write_all(b"DATA").unwrap();
    drop(peer);
    let mut partial = RawReadAttempt::new(&reader, 8, Instant::now() + MAX_WAIT).unwrap();
    assert_eq!(
        partial.run().unwrap_err().kind(),
        io::ErrorKind::UnexpectedEof
    );
    assert_eq!(fcntl_getfl(&reader).unwrap(), original);
    consumed(&mut partial);

    let (reader, peer) = UnixStream::pair().unwrap();
    let original = fcntl_getfl(&reader).unwrap();
    let root = reasonbraid_core::repository_root().unwrap();
    let known = std::fs::File::open(root.join("Cargo.toml")).unwrap();
    let pin = fstat(&known).unwrap();
    let rights = [known.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    assert!(ancillary.push(SendAncillaryMessage::ScmRights(&rights)));
    assert_eq!(
        sendmsg(
            &peer,
            &[IoSlice::new(b"DATA")],
            &mut ancillary,
            SendFlags::empty()
        )
        .unwrap(),
        4
    );
    let mut forbidden = RawReadAttempt::new(&reader, 4, Instant::now() + MAX_WAIT).unwrap();
    assert_eq!(
        forbidden.run().unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    let helper = forbidden.errors[0]
        .get_ref()
        .unwrap()
        .downcast_ref::<wire::HelperFailure>()
        .unwrap();
    assert_eq!(helper.status, 2);
    assert!(!helper.records.is_empty());
    assert_eq!(fcntl_getfl(&reader).unwrap(), original);
    let held = fstat(&known).unwrap();
    assert_eq!((held.st_dev, held.st_ino), (pin.st_dev, pin.st_ino));
    consumed(&mut forbidden);

    let (reader, _peer) = UnixStream::pair().unwrap();
    let original = fcntl_getfl(&reader).unwrap();
    let mut expired =
        RawReadAttempt::new(&reader, 1, Instant::now() + Duration::from_millis(250)).unwrap();
    assert_eq!(expired.run().unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert_eq!(fcntl_getfl(&reader).unwrap(), original);
    consumed(&mut expired);
    println!("fixed Rust helper: 4 exact/next reads, partial EOF, native rights refusal and deadline; every actual child consumed, original modes restored; helper mechanism only, original Node collection separate");
}

#[test]
#[ignore = "actual fixed helper and labeled wait-loss state; run selected"]
fn bound_raw_read_wait_loss_retains_original_resources_and_causes() {
    let (reader, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(b"DATA").unwrap();
    let mut owner = RawReadAttempt::new(&reader, 4, Instant::now() + MAX_WAIT).unwrap();
    owner.launch().unwrap();
    let response = owner.collect().unwrap();
    assert_eq!(wire::parse(&response, 4, 4).unwrap().data, b"DATA");
    // The test consumes its exact actual helper, then labels the outer owner's
    // loss state. This is a state-machine control, not a native ECHILD claim.
    let actual = owner.child.as_mut().unwrap().wait().unwrap();
    assert_eq!(actual.code(), Some(0));
    owner.wait_lost = true;
    owner.remember(io::Error::other("labeled lost wait ownership"));
    let first = owner.errors[0].clone();
    for _ in 0..2 {
        assert!(owner.finish_cleanup().is_err());
        assert!(owner.status.is_none()); // No repeated cached/native wait.
        assert!(owner.child.is_some());
        assert!(!owner.cleaned);
        owner.source.as_ref().unwrap().check().unwrap();
        owner.program.as_ref().unwrap().check().unwrap();
        owner.work.as_ref().unwrap().check().unwrap();
        owner.check_borrow(true).unwrap();
        assert_eq!(owner.errors.len(), 1);
        assert!(Arc::ptr_eq(&owner.errors[0], &first));
    }
    // Only this test knows the child was actually consumed. Dropping its held
    // resources is fixture cleanup, never a production confirmed-cleanup fact.
    println!("fixed Rust helper consumed by probe; labeled wait-loss owner/resources/first cause retained across two cleanup refusals, no repeated wait");
}
