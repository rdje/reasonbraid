//! Controlled reply mismatch through the real Node client. This endpoint does
//! not verify certificates; the adjacent signed9/8 PostgreSQL test owns that proof.
use axum::{routing::post, Json, Router};
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{ChannelVersionRange, HandshakeRequest, HandshakeResponse, NodeChannel};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

#[tokio::test]
async fn wrong_handshake_protocol_reply_preserves_original_node_session() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let app = Router::new().route(
        "/v1/nodes/handshake",
        post(move |Json(request): Json<HandshakeRequest>| {
            let seen = seen.clone();
            async move {
                let first = seen.fetch_add(1, Ordering::SeqCst) == 0;
                let at = UtcTimestamp::now();
                Json(HandshakeResponse {
                    channel_version: if first { request.channel_version } else { 7 },
                    current_cursor: 0,
                    replay: vec![],
                    directives: vec![],
                    known_events: vec![],
                    fencing_token: if first {
                        "fnc_original"
                    } else {
                        "fnc_wrong_version"
                    }
                    .into(),
                    lease_expires_at: at.checked_add_duration(Duration::from_secs(30)).unwrap(),
                    lease_epoch: if first { 1 } else { 2 },
                    revocation_epochs: BTreeMap::new(),
                    server_time: at,
                    offers_pending: 0,
                    serves: Some(ChannelVersionRange { min: 8, max: 9 }),
                    extensions: None,
                })
            }
        }),
    );
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    let mut server = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = stop_rx.await;
            })
            .await
    });
    let channel = NodeChannel::new(
        format!("http://{address}"),
        "nod_00000000-0000-7000-8000-000000000149".into(),
        vec![],
        rcgen::KeyPair::generate().unwrap(),
    );
    let request = HandshakeRequest {
        channel_version: 8,
        node_id: channel.node_id().into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    let absent = channel.handshake_channel_version();
    let first = channel.handshake(&request).await;
    let first_version = channel.handshake_channel_version();
    let second = channel.handshake(&request).await;
    let retained_version = channel.handshake_channel_version();
    drop(channel);
    let _ = stop_tx.send(());
    let stopped = tokio::time::timeout(Duration::from_secs(2), &mut server).await;
    if stopped.is_err() {
        server.abort();
        let _ = server.await;
    }
    assert!(
        matches!(stopped, Ok(Ok(Ok(())))),
        "owned controlled HTTP endpoint must finish"
    );
    assert_eq!(count.load(Ordering::SeqCst), 2);
    assert!(matches!(
        absent,
        Err(reasonbraid_node::ChannelError::NotAuthenticated)
    ));
    assert_eq!(first_version.unwrap(), Some(8));
    assert_eq!(retained_version.unwrap(), Some(8));
    assert_eq!(first.unwrap().channel_version, 8);
    assert!(
        matches!(second,Err(reasonbraid_node::ChannelError::Malformed(ref message)) if message=="handshake response version differs from signed request")
    );
}
