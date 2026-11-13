//! Real Python/private pipe framing only; no original serial worker or grant.
use super::super::mailbox_terminal as terminal;
use super::mailbox_ready::probe;
use super::*;
use crate::GuestMailboxAnswer;
use serde_json::{json, Value};

const SCOPE: &str = "physical_terminal_scope";
fn lifecycle(published: bool) -> Value {
    json!({"protocol":5,"kind":"guest_mailbox_lifecycle","scope_id":SCOPE,
        "source_sequence":if published {json!(1)} else {Value::Null},
        "vm_thread":if published {"joined"} else {"not_created"},
        "call_flow_completed":published,"answer_published":published,
        "failure_observed":!published,"work_stopped":true,
        "capture":if published {json!({"child_exit":0,"outcome":"completed",
            "direct_child_reaped":true,"group_signals_confirmed":true,"output_complete":true,
            "final_cpu_observed":true,"input_and_boot_reverified":true})} else {Value::Null}})
}
fn frame(value: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(value).unwrap();
    let mut result = (payload.len() as u32).to_be_bytes().to_vec();
    result.extend(payload);
    result
}
fn read(
    control: &MailboxSourceControl,
    cut: Instant,
) -> io::Result<terminal::MailboxWorkerTerminalData> {
    terminal::read(
        |bytes| control.control.read_exact_until(bytes, cut),
        SCOPE,
        1,
        cut,
    )
}
#[test]
fn mailbox_worker_terminal_physical_python_full_answer_named_and_failure_only() {
    for mode in ["full", "named", "failure"] {
        let life = serde_json::to_string(&lifecycle(mode != "failure")).unwrap();
        let writing = format!(
            r#"    import json
    from harness_mailbox_answer_wire import answer_frames,classify_output
    from harness_mailbox_lifecycle_wire import lifecycle_frame
    mode={mode:?}
    body=('€'*21845+'x').encode() if mode=='full' else b''
    frames=[] if mode=='failure' else answer_frames({SCOPE:?},1,classify_output(body))
    stream=b''.join(frames)+lifecycle_frame(json.loads({life:?}))
    for offset in range(0,len(stream),113):
        write(stream[offset:offset+113])"#
        );
        let (peer, control) = probe(&writing);
        let data = read(&control, Instant::now() + MAX_WAIT).unwrap();
        match (mode, data.answer()) {
            ("full", Some(GuestMailboxAnswer::Answer(body))) => {
                assert_eq!(body.as_str(), "€".repeat(21845) + "x");
                assert_eq!(body.as_str().len(), 65536);
            }
            ("named", Some(GuestMailboxAnswer::Nonpublishable(reason))) => {
                assert_eq!(
                    *reason,
                    reasonbraid_core::MailboxNonpublishableReason::Empty
                );
            }
            ("failure", None) => {}
            other => panic!("actual complete terminal DATA required: {other:?}"),
        }
        assert_eq!(data.lifecycle().answer_published, mode != "failure");
        assert_eq!(data.lifecycle().failure_observed, mode == "failure");
        assert!(!format!("{data:?}").contains("€"));
        drop(control);
        peer.finish();
    }
}
#[test]
fn mailbox_worker_terminal_physical_strict_frames_truncation_and_extra_bytes_refuse() {
    let answer = GuestMailboxAnswer::from_bytes(b"ok")
        .frames(SCOPE, 1)
        .unwrap()
        .concat();
    let life = frame(&lifecycle(true));
    let complete = [answer.clone(), life.clone()].concat();
    let mut duplicate: Value = serde_json::from_slice(&answer[4..]).unwrap();
    duplicate["scope_id"] = json!("foreign_scope");
    let foreign = frame(&duplicate);
    let payload = String::from_utf8(answer[4..].to_vec()).unwrap();
    let duplicate_payload = payload.replacen("\"protocol\":5", "\"protocol\":5,\"protocol\":5", 1);
    assert_ne!(payload, duplicate_payload);
    let mut duplicate = (duplicate_payload.len() as u32).to_be_bytes().to_vec();
    duplicate.extend(duplicate_payload.as_bytes());
    let mut extra_life = lifecycle(true);
    extra_life["extra"] = json!(1);
    let mut wrong_sequence = lifecycle(true);
    wrong_sequence["source_sequence"] = json!(2);
    let faults = [
        (vec![0, 0, 0, 0], io::ErrorKind::InvalidData),
        (
            (4097_u32).to_be_bytes().to_vec(),
            io::ErrorKind::InvalidData,
        ),
        (vec![0, 0], io::ErrorKind::UnexpectedEof),
        (vec![0, 0, 0, 10, b'{'], io::ErrorKind::UnexpectedEof),
        (answer.clone(), io::ErrorKind::UnexpectedEof),
        (life.clone(), io::ErrorKind::InvalidData),
        ([complete, vec![b'X']].concat(), io::ErrorKind::InvalidData),
        ([foreign, life.clone()].concat(), io::ErrorKind::InvalidData),
        (
            [duplicate, life.clone()].concat(),
            io::ErrorKind::InvalidData,
        ),
        (
            [answer.clone(), frame(&extra_life)].concat(),
            io::ErrorKind::InvalidData,
        ),
        (
            [answer, frame(&wrong_sequence)].concat(),
            io::ErrorKind::InvalidData,
        ),
        (
            frame(&json!({"kind":"unknown"})),
            io::ErrorKind::InvalidData,
        ),
    ];
    for (stream, expected) in faults {
        let (peer, control) = probe(&format!("    write(bytes({stream:?}))"));
        assert_eq!(
            read(&control, Instant::now() + MAX_WAIT)
                .unwrap_err()
                .kind(),
            expected
        );
        drop(control);
        peer.finish();
    }
    assert_eq!(
        terminal::read(
            |_| panic!("invalid source context must refuse before IO"),
            SCOPE,
            0,
            Instant::now() + MAX_WAIT
        )
        .unwrap_err()
        .kind(),
        io::ErrorKind::InvalidData
    );
}
#[test]
fn mailbox_worker_terminal_physical_final_eof_uses_the_same_cut_and_stop_refuses() {
    let bytes = frame(&lifecycle(false));
    let writing=format!(
        "    write(bytes({bytes:?}))\n    sys.stdout.buffer.write(b'R')\n    sys.stdout.buffer.flush()\n    assert read(1)==b''");
    let (peer, control) = probe(&writing);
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
            result => panic!("actual complete lifecycle marker required: {result:?}"),
        }
    }
    let cut = Instant::now() + Duration::from_millis(40);
    assert_eq!(
        read(&control, cut).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    assert!(Instant::now() >= cut);
    drop(control);
    peer.finish();
    let control = MailboxSourceControl::create().unwrap();
    control.stop_handle().cancel().unwrap();
    assert_eq!(
        read(&control, Instant::now() + MAX_WAIT)
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidData
    );
}
