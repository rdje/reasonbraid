//! Actual HTTP forwarding control with a private controlled lease fixture.
//! This does not qualify signed session issuance, TLS or mailbox custody.
use super::*;
use axum::{
    body::to_bytes,
    extract::Request,
    http::{header, StatusCode},
    response::IntoResponse,
    routing::any,
    Json, Router,
};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

const TOKEN: &str = "fnc_controlled_redirect_body_canary";
fn answer() -> HeartbeatResponse {
    HeartbeatResponse {
        channel_version: CHANNEL_VERSION,
        fencing_token: TOKEN.into(),
        lease_expires_at: (chrono::Utc::now() + chrono::Duration::minutes(5)).into(),
        extensions: None,
    }
}

#[tokio::test]
async fn channel_keeps_lease_bodies_at_the_original_endpoint() {
    let forwarded = Arc::new(Mutex::new(Vec::new()));
    let receiver = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let location = format!("http://{}/redirect-target", receiver.local_addr().unwrap());
    let capture = forwarded.clone();
    let router = Router::new().route(
        "/redirect-target",
        any(move |request: Request| {
            let capture = capture.clone();
            async move {
                let post = request.method() == axum::http::Method::POST;
                let bytes = to_bytes(request.into_body(), 4096).await.unwrap();
                let token_matches = serde_json::from_slice::<serde_json::Value>(&bytes)
                    .ok()
                    .is_some_and(|value| value["fencing_token"] == TOKEN);
                capture.lock().unwrap().push((post, token_matches));
                Json(answer())
            }
        }),
    );
    let receiver = tokio::spawn(async move { axum::serve(receiver, router).await.unwrap() });

    let mode = Arc::new(AtomicU16::new(0));
    let original_requests = Arc::new(AtomicUsize::new(0));
    let original = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", original.local_addr().unwrap());
    let current = mode.clone();
    let count = original_requests.clone();
    let router = Router::new().route(
        "/v1/nodes/heartbeat",
        any(move |request: Request| {
            let (current, count, location) = (current.clone(), count.clone(), location.clone());
            async move {
                count.fetch_add(1, Ordering::SeqCst);
                let bytes = to_bytes(request.into_body(), 4096).await.unwrap();
                let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(value["fencing_token"], TOKEN);
                let status = current.load(Ordering::SeqCst);
                if status == 0 {
                    Json(answer()).into_response()
                } else {
                    (
                        StatusCode::from_u16(status).unwrap(),
                        [(header::LOCATION, location)],
                        Json(serde_json::json!({"code":TOKEN,"message":TOKEN})),
                    )
                        .into_response()
                }
            }
        }),
    );
    let original = tokio::spawn(async move { axum::serve(original, router).await.unwrap() });
    let channel =
        NodeChannel::for_enrollment(url, "nod_00000000-0000-7000-8000-000000001158".into());
    channel.install_lease_for_test(TOKEN.into(), 7);
    let direct = channel.heartbeat().await;
    let mut observations = Vec::new();
    for (status, replacement) in [(307, false), (302, false), (308, true)] {
        mode.store(status, Ordering::SeqCst);
        let selected = if replacement {
            channel.clone().with_timeouts(ChannelTimeouts {
                connect: Duration::from_secs(1),
                request: Duration::from_secs(2),
            })
        } else {
            channel.clone()
        };
        let result = selected.heartbeat().await;
        let refused = matches!(&result, Err(ChannelError::Server { status: actual, code, message })
            if *actual==status && code=="redirect_refused" && message=="node channel redirects are refused");
        let sanitized = !format!("{result:?}").contains(TOKEN)
            && result
                .as_ref()
                .err()
                .is_none_or(|error| !error.to_string().contains(TOKEN));
        observations.push((status, refused, sanitized));
    }
    mode.store(0, Ordering::SeqCst);
    let replacement = channel.clone().with_timeouts(ChannelTimeouts {
        connect: Duration::from_secs(1),
        request: Duration::from_secs(2),
    });
    let direct_replacement = replacement.heartbeat().await;
    drop(replacement);
    drop(channel);
    original.abort();
    receiver.abort();
    assert!(original.await.unwrap_err().is_cancelled());
    assert!(receiver.await.unwrap_err().is_cancelled());
    let captured = forwarded.lock().unwrap();
    println!("redirect wire observations: original requests{}, forwarded{}, POST{}, exact controlled-token bodies{}; fixed/sanitized decisions{:?}; both listeners reaped",original_requests.load(Ordering::SeqCst),captured.len(),captured.iter().filter(|(post,_)| *post).count(),captured.iter().filter(|(_,token)| *token).count(),observations);
    assert!(
        direct.is_ok() && direct_replacement.is_ok(),
        "direct heartbeat works with both clients"
    );
    assert_eq!(original_requests.load(Ordering::SeqCst), 5);
    assert!(
        captured.is_empty(),
        "a channel redirect forwarded a request to another endpoint"
    );
    assert!(observations
        .iter()
        .all(|(_, refused, sanitized)| *refused && *sanitized));
}
