//! Owned raw HTTP fixture observes the actual client, including chunk framing.
//! Controlled lease installation does not qualify signed session issuance.
use super::*;
use reasonbraid_core::{AuthorizationRecordId, MailboxCommandId, NodeId, RequestId};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const TOKEN: &str = "controlled-private-mailbox-token";
const JSON: &str = "Content-Type: application/json\r\n";
const T0: &str = "2000-01-01T00:00:00Z";
const T1: &str = "2000-01-01T00:00:01Z";
struct Fixture {
    tenant: TenantId,
    role: AgentRoleId,
    node: NodeId,
    key: RequestId,
    command: MailboxCommandId,
}
enum LeaseChange {
    None,
    Pair,
    Protocol,
}
impl Fixture {
    fn new() -> Self {
        Self {
            tenant: TenantId::new(),
            role: AgentRoleId::new(),
            node: NodeId::new(),
            key: RequestId::new(),
            command: MailboxCommandId::new(),
        }
    }
    fn claim(&self) -> MailboxWireOperation {
        MailboxWireOperation::Claim {
            request_id: self.key,
        }
    }
    fn receipt(&self) -> MailboxWireOperation {
        MailboxWireOperation::Receipt {
            command_id: self.command,
        }
    }
    fn original(&self) -> Value {
        json!({"channel_version":9,"result":{"kind":"original","request_id":self.key,"command":{
            "command_id":self.command,"input":{"tenant_id":self.tenant,"message_id":"input",
                "sender_role":AgentRoleId::new(),"recipient_role":self.role,"kind":"question","body":"\u{1}".repeat(65536),
                "created_at":T0,"expires_at":T1},
            "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
                "max_reply_depth":1,"max_concurrent":1,"issued_at":T0,"expires_at":T1}},
            "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":T0,"expires_at":T1},
            "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}})
    }
    fn received(&self) -> Vec<u8> {
        serde_json::to_vec(&json!({"channel_version":9,"result":{"kind":"received","command_id":self.command,"exposed_at":T0,"received_at":T1,"replayed":false}})).unwrap()
    }
    /// Each case owns/reaps one listener; no assertion precedes its join.
    async fn exchange(
        &self,
        operation: MailboxWireOperation,
        response: Option<Vec<u8>>,
        replace_lease: bool,
    ) -> Result<PreparedMailboxExchange, MailboxExchangeError> {
        self.exchange_with_change(
            operation,
            response,
            if replace_lease {
                LeaseChange::Pair
            } else {
                LeaseChange::None
            },
        )
        .await
    }
    async fn exchange_with_change(
        &self,
        operation: MailboxWireOperation,
        response: Option<Vec<u8>>,
        change: LeaseChange,
    ) -> Result<PreparedMailboxExchange, MailboxExchangeError> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let channel = NodeChannel::for_enrollment(&url, self.node.to_string()).with_timeouts(
            ChannelTimeouts {
                connect: Duration::from_millis(500),
                request: Duration::from_secs(1),
            },
        );
        channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
        let shared = channel.clone();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut socket, _) = tokio::time::timeout(Duration::from_secs(2), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let (head, body) =
                tokio::time::timeout(Duration::from_secs(2), read_request(&mut socket))
                    .await
                    .unwrap();
            match change {
                LeaseChange::None => (),
                LeaseChange::Pair => {
                    shared.install_mailbox_lease_for_test("controlled-new-token".into(), 8)
                }
                // Controlled private-state drift, not a real signed exchange.
                LeaseChange::Protocol => {
                    shared
                        .lease
                        .lock()
                        .unwrap()
                        .as_mut()
                        .unwrap()
                        .handshake_version = Some(8);
                }
            }
            if let Some(response) = response {
                // An early refusal can close the peer while this fixture writes.
                let _ = socket.write_all(&response).await;
                let _ = socket.shutdown().await;
            } else {
                let _ = stop_rx.await;
            }
            (head, body)
        });
        let result = channel
            .prepared_mailbox_exchange(operation, self.tenant, self.role)
            .await;
        let _ = stop_tx.send(());
        let (head, body) = server.await.unwrap();
        if let Ok(PreparedMailboxExchange::Original(receive)) = &result {
            assert!(receive.was_received_by(&channel));
            assert!(receive.was_received_by(&channel.clone().with_timeouts(channel.timeouts())));
            for origin in [&url, "http://127.0.0.1:1"] {
                let independent = NodeChannel::for_enrollment(origin, self.node.to_string());
                independent.install_mailbox_lease_for_test(TOKEN.into(), 7);
                assert!(!receive.was_received_by(&independent));
            }
        }
        assert!(head.starts_with("POST /v1/nodes/mailbox HTTP/1.1\r\n"));
        let request = MailboxWireRequest::from_json_slice(&body).unwrap();
        assert_eq!(request.as_parts().node_id, self.node.to_string());
        assert_eq!(request.as_parts().fencing_token, TOKEN);
        assert_eq!(request.as_parts().lease_epoch, 7);
        assert_eq!(request.as_parts().channel_version, 9);
        let diagnostic = format!("{result:?}");
        assert!(!diagnostic.contains(TOKEN) && !diagnostic.contains("controlled-new-token"));
        if let Err(error) = &result {
            assert!(!error.to_string().contains(TOKEN));
        }
        result
    }
}
fn resources() -> Value {
    json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
}
async fn read_request(socket: &mut tokio::net::TcpStream) -> (String, Vec<u8>) {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    let (end, length) = loop {
        let size = socket.read(&mut chunk).await.unwrap();
        assert!(size > 0);
        assert!(bytes.len() + size <= crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES + 8192);
        bytes.extend_from_slice(&chunk[..size]);
        if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
            let head = std::str::from_utf8(&bytes[..end + 4]).unwrap();
            let length = head
                .lines()
                .find_map(|line| {
                    line.split_once(':')
                        .filter(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                        .map(|(_, value)| value.trim().parse::<usize>().unwrap())
                })
                .unwrap();
            assert!(length <= crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES);
            break (end + 4, length);
        }
    };
    while bytes.len() - end < length {
        let size = socket.read(&mut chunk).await.unwrap();
        assert!(size > 0);
        assert!(bytes.len() + size <= crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES + 8192);
        bytes.extend_from_slice(&chunk[..size]);
    }
    assert_eq!(bytes.len() - end, length);
    (
        String::from_utf8(bytes[..end].to_vec()).unwrap(),
        bytes[end..].to_vec(),
    )
}
fn response(status: u16, headers: &str, body: &[u8], chunked: bool) -> Vec<u8> {
    let mut bytes =
        format!("HTTP/1.1 {status} Controlled\r\nConnection: close\r\n{headers}").into_bytes();
    if chunked {
        bytes.extend_from_slice(b"Transfer-Encoding: chunked\r\n\r\n");
        for chunk in body.chunks(4096) {
            bytes.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
            bytes.extend_from_slice(chunk);
            bytes.extend_from_slice(b"\r\n");
        }
        bytes.extend_from_slice(b"0\r\n\r\n");
    } else {
        bytes.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        bytes.extend_from_slice(body);
    }
    bytes
}

#[tokio::test]
async fn prepared_exchange_bounds_actual_http_and_only_creates_original_after_final_context_check()
{
    let f = Fixture::new();
    let original = f.original();
    let mut body = serde_json::to_vec(&original).unwrap();
    body.resize(MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES, b' ');
    let result = f
        .exchange(f.claim(), Some(response(200, JSON, &body, true)), false)
        .await
        .unwrap();
    let PreparedMailboxExchange::Original(receive) = result else {
        panic!("expected actual original receive")
    };
    assert_eq!(receive.data().request_id(), f.key);
    assert_eq!(receive.node_id(), f.node.to_string());
    assert_eq!(receive.lease_epoch(), 7);
    assert_eq!(
        receive
            .data()
            .command()
            .as_parts()
            .input
            .as_parts()
            .body
            .as_str(),
        "\u{1}".repeat(65536)
    );
    let copied = receive.data().clone();
    assert_eq!(copied.request_id(), f.key);
    // Cloning DATA has no route back to this noncopyable actual receive type.
    drop(receive);
    body.push(0xff);
    for chunked in [false, true] {
        assert_eq!(
            f.exchange(f.claim(), Some(response(200, JSON, &body, chunked)), false)
                .await
                .unwrap_err(),
            MailboxExchangeError::ResponseTooLarge {
                maximum: MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES
            }
        );
    }
    let mut metadata = f.received();
    metadata.resize(MAX_MAILBOX_WIRE_METADATA_JSON_BYTES, b' ');
    assert!(matches!(
        f.exchange(
            f.receipt(),
            Some(response(200, JSON, &metadata, true)),
            false
        )
        .await
        .unwrap(),
        PreparedMailboxExchange::Metadata(_)
    ));
    metadata.push(0xff);
    for chunked in [false, true] {
        assert_eq!(
            f.exchange(
                f.receipt(),
                Some(response(200, JSON, &metadata, chunked)),
                false
            )
            .await
            .unwrap_err(),
            MailboxExchangeError::ResponseTooLarge {
                maximum: MAX_MAILBOX_WIRE_METADATA_JSON_BYTES
            }
        );
    }
    let mut claim_metadata = serde_json::to_vec(
        &json!({"channel_version":9,"result":{"kind":"not_admitted","scanned":0}}),
    )
    .unwrap();
    claim_metadata.resize(MAX_MAILBOX_WIRE_METADATA_JSON_BYTES, b' ');
    assert!(matches!(
        f.exchange(
            f.claim(),
            Some(response(200, JSON, &claim_metadata, false)),
            false
        )
        .await
        .unwrap(),
        PreparedMailboxExchange::Metadata(_)
    ));
    claim_metadata.push(b' ');
    assert!(matches!(
        f.exchange(
            f.claim(),
            Some(response(200, JSON, &claim_metadata, false)),
            false
        )
        .await,
        Err(MailboxExchangeError::Wire(MailboxWireError::TooLarge {
            maximum: MAX_MAILBOX_WIRE_METADATA_JSON_BYTES,
            ..
        }))
    ));
    let mut wrong_scope = original.clone();
    wrong_scope["result"]["command"]["input"]["tenant_id"] = json!(TenantId::new());
    assert_eq!(
        f.exchange(
            f.claim(),
            Some(response(
                200,
                JSON,
                &serde_json::to_vec(&wrong_scope).unwrap(),
                false
            )),
            false
        )
        .await
        .unwrap_err(),
        MailboxExchangeError::Wire(MailboxWireError::MismatchedResponse)
    );
    let mut wrong_command: Value = serde_json::from_slice(&f.received()).unwrap();
    wrong_command["result"]["command_id"] = json!(MailboxCommandId::new());
    assert_eq!(
        f.exchange(
            f.receipt(),
            Some(response(
                200,
                JSON,
                &serde_json::to_vec(&wrong_command).unwrap(),
                false
            )),
            false
        )
        .await
        .unwrap_err(),
        MailboxExchangeError::Wire(MailboxWireError::MismatchedResponse)
    );
    assert_eq!(
        f.exchange(
            f.claim(),
            Some(response(
                200,
                JSON,
                &serde_json::to_vec(&original).unwrap(),
                false
            )),
            true
        )
        .await
        .unwrap_err(),
        MailboxExchangeError::SessionChanged
    );
    // Same endpoint, no automatic redirect or interpretation of driver text.
    let redirect_target = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let location = format!(
        "Location: http://{}/controlled-private-mailbox-token\r\n",
        redirect_target.local_addr().unwrap()
    );
    for status in [302, 307, 308, 401, 409, 500, 201, 204] {
        assert_eq!(
            f.exchange(
                f.claim(),
                Some(response(status, &location, TOKEN.as_bytes(), false)),
                false
            )
            .await
            .unwrap_err(),
            MailboxExchangeError::Http { status }
        );
    }
    // No receiver task exists: this finite accept observes whether anything was forwarded.
    assert!(
        tokio::time::timeout(Duration::from_millis(50), redirect_target.accept())
            .await
            .is_err()
    );
    drop(redirect_target);
    for headers in [
        "",
        "Content-Type: text/plain\r\n",
        "Content-Type: application/json\r\nContent-Encoding: gzip\r\n",
    ] {
        assert_eq!(
            f.exchange(
                f.receipt(),
                Some(response(200, headers, &f.received(), false)),
                false
            )
            .await
            .unwrap_err(),
            MailboxExchangeError::InvalidResponseHeaders
        );
    }
    assert!(matches!(
        f.exchange(
            f.receipt(),
            Some(response(
                200,
                JSON,
                b"controlled-private-mailbox-token",
                false
            )),
            false
        )
        .await,
        Err(MailboxExchangeError::Wire(_))
    ));
    let mut truncated = response(200, JSON, &f.received(), false);
    truncated.pop();
    assert_eq!(
        f.exchange(f.receipt(), Some(truncated), false)
            .await
            .unwrap_err(),
        MailboxExchangeError::Transport
    );
    assert_eq!(
        f.exchange(f.receipt(), None, false).await.unwrap_err(),
        MailboxExchangeError::Timeout
    );
    let unauthenticated = NodeChannel::for_enrollment("http://127.0.0.1:1", f.node.to_string());
    assert_eq!(
        unauthenticated
            .prepared_mailbox_exchange(f.claim(), f.tenant, f.role)
            .await
            .unwrap_err(),
        MailboxExchangeError::NotAuthenticated
    );
    for base in [
        "http://127.0.0.1:1/path",
        "http://127.0.0.1:1?controlled-private-mailbox-token",
        "http://controlled-private-mailbox-token@127.0.0.1:1",
        "http://127.0.0.1:1#fragment",
    ] {
        let channel = NodeChannel::for_enrollment(base, f.node.to_string());
        channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
        assert_eq!(
            channel
                .prepared_mailbox_exchange(f.claim(), f.tenant, f.role)
                .await
                .unwrap_err(),
            MailboxExchangeError::InvalidEndpoint
        );
    }
    println!("prepared Node actual HTTP witness: exact original413166/full64KiB body and metadata22528, Content-Length/chunked excess before growth, strict headers/decoding/context, fixed sanitized status/redirect/truncation/timeout refusals, final atomic replacement fence, opaque origin family accepts clones and rejects independent same-ID/token/epoch channels at same or different origins; original only from actual successful response; every listener joined/closed. Controlled lease fixture, no signed issuer/TLS/server interoperability/journal/producer/feature qualification");
}

#[tokio::test]
async fn captured_request_keeps_one_actual_pair_across_wait_and_refuses_changed_or_foreign_send() {
    let f = Fixture::new();
    // Exercise the old one-shot facade after it delegates to capture/send.
    assert!(matches!(
        f.exchange(
            f.receipt(),
            Some(response(200, JSON, &f.received(), false)),
            false
        )
        .await
        .unwrap(),
        PreparedMailboxExchange::Metadata(_)
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let channel = NodeChannel::for_enrollment(&origin, f.node.to_string());
    assert!(matches!(
        channel.prepare_mailbox_exchange(f.claim(), f.tenant, f.role),
        Err(MailboxExchangeError::NotAuthenticated)
    ));
    channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
    let capture = channel
        .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
        .unwrap();
    let context = capture.context_data();
    assert_eq!(context.tenant_id, f.tenant);
    assert_eq!(context.recipient_role, f.role);
    assert_eq!(context.node_id, f.node.to_string());
    assert_eq!(context.lease_epoch, 7);
    assert!(!format!("{capture:?} {context:?}").contains(TOKEN));
    let mut edited = context.clone();
    edited.lease_epoch = 99;
    assert_eq!(capture.context_data(), context);
    assert_ne!(capture.context_data(), edited);
    tokio::task::yield_now().await; // The actual Node intent write is a later slice.
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err(),
        "capture opened transport before consuming send"
    );
    channel.install_mailbox_lease_for_test("controlled-new-token".into(), 7);
    assert_eq!(
        channel
            .send_prepared_mailbox_exchange(capture)
            .await
            .unwrap_err(),
        MailboxExchangeError::SessionChanged
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
    let capture = channel
        .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
        .unwrap();
    channel.install_mailbox_lease_for_test(TOKEN.into(), 8);
    assert_eq!(
        channel
            .send_prepared_mailbox_exchange(capture)
            .await
            .unwrap_err(),
        MailboxExchangeError::SessionChanged
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
    let capture = channel
        .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
        .unwrap();
    let independent = NodeChannel::for_enrollment(&origin, f.node.to_string());
    independent.install_mailbox_lease_for_test(TOKEN.into(), 7);
    assert_eq!(
        independent
            .send_prepared_mailbox_exchange(capture)
            .await
            .unwrap_err(),
        MailboxExchangeError::WrongChannel
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    let capture = channel
        .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
        .unwrap();
    let context = capture.context_data();
    tokio::task::yield_now().await;
    assert_eq!(capture.context_data(), context);
    let original = serde_json::to_vec(&f.original()).unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let (head, body) = read_request(&mut socket).await;
        socket
            .write_all(&response(200, JSON, &original, true))
            .await
            .unwrap();
        socket.shutdown().await.unwrap();
        (head, body)
    });
    let sender = channel.clone().with_timeouts(ChannelTimeouts {
        connect: Duration::from_secs(1),
        request: Duration::from_secs(2),
    });
    let result = sender.send_prepared_mailbox_exchange(capture).await;
    let (head, bytes) = server.await.unwrap(); // Reap before inspecting the result.
    assert!(head.starts_with("POST /v1/nodes/mailbox HTTP/1.1\r\n"));
    let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
    assert_eq!(request.as_parts().node_id, context.node_id);
    assert_eq!(request.as_parts().lease_epoch, context.lease_epoch);
    assert_eq!(request.as_parts().fencing_token, TOKEN);
    let PreparedMailboxExchange::Original(receive) = result.unwrap() else {
        panic!("expected actual creating receive")
    };
    assert!(receive.was_received_by(&channel) && receive.was_received_by(&sender));
    assert!(!receive.was_received_by(&independent));
    assert_eq!(receive.data().request_id(), f.key);
    assert_eq!(receive.lease_epoch(), context.lease_epoch);
    assert!(!format!("{receive:?}").contains(TOKEN));
    println!("actual request capture witness: context DATA stable across await, no socket before consuming send; changed token/epoch and independent same-visible-credential channel refuse with no request; clone/timeout-clone sends exact captured pair and receives actual original with same opaque family; one-shot facade remains functional. No journal write/issuer/TLS/server interoperability/Node admission/producer/full feature qualification");
}

#[test]
fn original_prepared_mailbox_pair_pin_rechecks_same_epoch_token_after_waits() {
    let fixture = Fixture::new();
    let channel = NodeChannel::for_enrollment("http://127.0.0.1:1", fixture.node.to_string());
    channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
    let capture = channel
        .prepare_mailbox_exchange(fixture.receipt(), fixture.tenant, fixture.role)
        .unwrap();
    let data = capture.context_data();
    let pin = capture.lease_pin();
    drop(capture);
    pin.check_current().unwrap();
    channel.install_mailbox_lease_for_test("controlled-replacement-mailbox-token".into(), 7);
    let current = channel
        .prepare_mailbox_exchange(fixture.receipt(), fixture.tenant, fixture.role)
        .unwrap();
    assert_eq!(
        current.context_data(),
        data,
        "public context DATA omits token and cannot be the pair fence"
    );
    assert!(matches!(
        pin.check_current(),
        Err(MailboxExchangeError::SessionChanged)
    ));
    channel.install_mailbox_lease_for_test(TOKEN.into(), 8);
    assert!(matches!(
        pin.check_current(),
        Err(MailboxExchangeError::SessionChanged)
    ));
    println!("mailbox actual-pair pin witness: original captured channel lease retained after request loss; same visible scope/epoch DATA with replaced token refuses, epoch change refuses. No server/current producer/source authority from this fence");
}

#[tokio::test]
async fn original_protocol_capture_fences_send_response_and_retained_pin() {
    let f = Fixture::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let channel = NodeChannel::for_enrollment(origin, f.node.to_string());
    // Neither unknown fixture metadata nor a signed8 context becomes9 merely
    // because this client knows the new request body. No socket may open.
    for version in [None, Some(8)] {
        channel.install_lease_for_test(TOKEN.into(), 7);
        channel
            .lease
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .handshake_version = version;
        assert_eq!(
            channel
                .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
                .unwrap_err(),
            MailboxExchangeError::RequiresChannel9
        );
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    channel.install_mailbox_lease_for_test(TOKEN.into(), 7);
    let capture = channel
        .prepare_mailbox_exchange(f.claim(), f.tenant, f.role)
        .unwrap();
    let pin = capture.lease_pin();
    let data = capture.context_data();
    assert_eq!(capture.handshake_channel_version_data(), Some(9));
    pin.check_current().unwrap();
    // A controlled metadata-only mutation leaves the visible original pair
    // untouched. Neither copied DATA nor a later snapshot can amend capture.
    channel
        .lease
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .handshake_version = Some(8);
    assert_eq!(capture.handshake_channel_version_data(), Some(9));
    assert_eq!(capture.context_data(), data);
    assert_eq!(
        pin.check_current(),
        Err(MailboxExchangeError::SessionChanged)
    );
    assert_eq!(
        channel
            .send_prepared_mailbox_exchange(capture)
            .await
            .unwrap_err(),
        MailboxExchangeError::SessionChanged
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    drop(listener);
    // The same drift after the actual HTTP request refuses before constructing
    // an original receive, even though response/request DATA still match.
    let original = serde_json::to_vec(&f.original()).unwrap();
    let result = f
        .exchange_with_change(
            f.claim(),
            Some(response(200, JSON, &original, true)),
            LeaseChange::Protocol,
        )
        .await;
    assert!(matches!(result, Err(MailboxExchangeError::SessionChanged)));
}
