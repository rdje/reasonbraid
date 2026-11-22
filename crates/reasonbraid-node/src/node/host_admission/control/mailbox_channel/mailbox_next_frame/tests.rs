//! Routing DATA and actual untouched-creator claim controls; no Native outcome.
use super::*;
use serde_json::json;
use std::io::{Cursor, Read};

fn encoded(payload: &[u8]) -> Vec<u8> {
    let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
    bytes.extend(payload);
    bytes
}
fn route(bytes: &[u8]) -> io::Result<Frame> {
    let mut input = Cursor::new(bytes);
    read(
        |out, _| input.read_exact(out),
        Instant::now() + Duration::from_secs(2),
        Duration::from_secs(1),
    )
}
#[test]
fn next_frame_routes_closed_families_without_accepting_semantics_or_reencoding() {
    for (kind, family) in [
        ("guest_mailbox_call", Family::Call),
        ("guest_mailbox_answer", Family::Terminal),
        ("guest_mailbox_nonpublishable", Family::Terminal),
        ("guest_mailbox_lifecycle", Family::Terminal),
    ] {
        // Intentionally incomplete semantic DATA. Routing creates no valid Call,
        // worker completion or physical owner; full original decoders follow.
        let payload = format!("{{ \"kind\" : \"{kind}\" , \"extra\": 1 }}");
        let bytes = encoded(payload.as_bytes());
        let frame = route(&bytes).unwrap();
        assert_eq!(frame.family, family);
        assert_eq!(frame.prefix, bytes[..4]);
        assert_eq!(frame.payload, payload.as_bytes());
        assert!(serde_json::from_slice::<crate::MailboxStartupCallData>(&frame.payload).is_err());
    }
}
#[test]
fn next_frame_refuses_unknown_bounds_and_partial_payload_before_handoff() {
    for bytes in [
        vec![],
        vec![0, 0],
        vec![0, 0, 0, 0],
        4097_u32.to_be_bytes().to_vec(),
        vec![0, 0, 0, 8, b'{'],
        encoded(b"null"),
        encoded(b"[]"),
        encoded(br#"{"kind":1}"#),
        encoded(br#"{"kind":"unknown"}"#),
        encoded(b"{"),
    ] {
        assert!(route(&bytes).is_err());
    }
    let mut payload = br#"{"kind":"guest_mailbox_call","padding":""#.to_vec();
    payload.resize(crate::HOST_CONTROL_FRAME_BYTES - 2, b'x');
    payload.extend(b"\"}");
    assert_eq!(payload.len(), crate::HOST_CONTROL_FRAME_BYTES);
    assert_eq!(route(&encoded(&payload)).unwrap().payload, payload);
}
#[test]
fn next_frame_keeps_original_header_instant_and_payload_cut() {
    let bytes = encoded(br#"{"kind":"guest_mailbox_call"}"#);
    let mut input = Cursor::new(&bytes);
    let mut deadlines = Vec::new();
    let before = Instant::now();
    let root = before + Duration::from_secs(2);
    let frame = read(
        |out, cut| {
            deadlines.push(cut);
            input.read_exact(out)
        },
        root,
        Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(deadlines.len(), 2);
    assert_eq!(deadlines[0], root);
    assert!(frame.header_at >= before);
    assert_eq!(deadlines[1], frame.header_at + Duration::from_secs(1));
    let mut input = Cursor::new(&bytes);
    let root = Instant::now() + Duration::from_secs(1);
    read(
        |out, cut| {
            assert!(cut <= root);
            input.read_exact(out)
        },
        root,
        Duration::from_secs(2),
    )
    .unwrap();
    let mut input = Cursor::new(&bytes);
    let mut first = true;
    assert_eq!(
        read(
            |out, _| {
                if !first {
                    std::thread::sleep(Duration::from_millis(10));
                }
                first = false;
                input.read_exact(out)
            },
            Instant::now() + Duration::from_secs(1),
            Duration::from_millis(1)
        )
        .err()
        .unwrap()
        .kind(),
        io::ErrorKind::TimedOut
    );
}
#[test]
fn next_frame_actual_creator_spends_once_claim_before_missing_ready_refusal() {
    let root = Instant::now() + Duration::from_secs(1);
    let channel = MailboxChannel::create(2, root).unwrap();
    assert!(channel
        .receive_next_frame(root, Duration::from_secs(1))
        .is_err());
    let state = channel.state.lock().unwrap();
    let first = state.first_error.clone().unwrap();
    assert_eq!(state.next.as_ref().unwrap().after_calls, 0);
    assert!(state.next.as_ref().unwrap().frame.is_none());
    assert!(state.call_payloads.is_empty());
    drop(state);
    assert_eq!(
        channel
            .receive_next_frame(root, Duration::from_secs(1))
            .unwrap_err()
            .kind(),
        io::ErrorKind::AlreadyExists
    );
    assert!(Arc::ptr_eq(
        channel.state.lock().unwrap().first_error.as_ref().unwrap(),
        &first
    ));
}
#[test]
fn next_frame_first_terminal_bytes_feed_unchanged_strict_decoder_once() {
    use crate::node::host_admission::data_control::mailbox_terminal;
    let answer = crate::GuestMailboxAnswer::from_bytes(b"exact answer")
        .frames("next_scope", 1)
        .unwrap()
        .concat();
    let lifecycle = json!({"protocol":5,"kind":"guest_mailbox_lifecycle","scope_id":"next_scope","source_sequence":1,
        "vm_thread":"joined","call_flow_completed":true,"answer_published":true,"failure_observed":false,"work_stopped":true,
        "capture":{"child_exit":0,"outcome":"completed","direct_child_reaped":true,"group_signals_confirmed":true,
            "output_complete":true,"final_cpu_observed":true,"input_and_boot_reverified":true}});
    let stream = [answer, encoded(&serde_json::to_vec(&lifecycle).unwrap())].concat();
    let mut input = Cursor::new(&stream);
    let cut = Instant::now() + Duration::from_secs(1);
    let first = read(|out, _| input.read_exact(out), cut, Duration::from_secs(1)).unwrap();
    assert_eq!(first.family, Family::Terminal);
    let mut prefix = Cursor::new([first.prefix.to_vec(), first.payload].concat());
    let data = mailbox_terminal::read(
        |out| {
            let count = prefix.read(out)?;
            if count < out.len() {
                input.read_exact(&mut out[count..])?;
            }
            Ok(())
        },
        "next_scope",
        1,
        cut,
    )
    .unwrap();
    assert!(
        matches!(data.answer(),Some(crate::GuestMailboxAnswer::Answer(body)) if body.as_str()=="exact answer")
    );
    assert_eq!(input.position(), stream.len() as u64);
}
