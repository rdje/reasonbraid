use super::*;
use reasonbraid_core::UtcTimestamp;
use serde_json::{json, Value};

fn configuration() -> Value {
    json!({
        "version":1,"enabled":true,"disclose_full_input":true,
        "tenant_id":"ten_00000000-0000-7000-8000-000000000001",
        "recipient_role":"rol_00000000-0000-7000-8000-000000000001",
        "allowed_senders":["rol_00000000-0000-7000-8000-000000000002"],
        "allowed_kinds":["question","bug_report","feature_request","reply","other"],
        "runtime_profile":"target/unopened-mailbox/runtime.json",
        "provider_profile":"target/unopened-mailbox/provider.json",
        "max_input_bytes":65536,"max_answer_bytes":65536,
        "limits":{
            "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
            "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "max_reply_depth":0,"max_concurrent":u32::MAX,
            "issued_at":"2026-11-01T00:00:00Z","expires_at":"2026-11-02T00:00:00Z"
        }
    })
}
fn parse(value: &Value) -> Result<MailboxPolicy, MailboxPolicyError> {
    MailboxPolicy::parse(&serde_json::to_vec(value).unwrap())
}
fn input() -> MailboxInputMessage {
    serde_json::from_value(json!({
        "tenant_id":"ten_00000000-0000-7000-8000-000000000001",
        "message_id":"msg_local-policy-test",
        "sender_role":"rol_00000000-0000-7000-8000-000000000002",
        "recipient_role":"rol_00000000-0000-7000-8000-000000000001",
        "kind":"question","body":"é".repeat(32768),"reply_to":null,
        "created_at":"2026-11-01T00:00:00Z","expires_at":"2026-11-02T00:00:00Z"
    }))
    .unwrap()
}

#[test]
fn local_policy_is_bounded_closed_restriction_data_without_file_or_authority() {
    let configuration = configuration();
    let bytes = serde_json::to_vec(&configuration).unwrap();
    let policy = MailboxPolicy::parse(&bytes).unwrap();
    assert_eq!(policy.digest(), <[u8; 32]>::from(Sha256::digest(&bytes)));
    assert_eq!(policy.clone(), policy);
    assert!(policy.enabled());
    assert!(policy.discloses_full_input());
    assert_eq!(policy.max_input_bytes(), 65536);
    assert_eq!(policy.max_answer_bytes(), 65536);
    assert_eq!(policy.allowed_senders().len(), 1);
    assert_eq!(policy.allowed_kinds().len(), 5);
    assert_eq!(
        policy.runtime_profile(),
        "target/unopened-mailbox/runtime.json"
    );
    assert_eq!(
        policy.provider_profile(),
        "target/unopened-mailbox/provider.json"
    );
    assert!(!format!("{policy:?}").contains("unopened"));
    let limits = policy.limits().as_parts();
    assert_eq!(limits.per_attempt.input_tokens, 0);
    assert_eq!(limits.per_attempt.output_tokens, 0);
    assert_eq!(limits.per_root.calls, u64::MAX);
    assert_eq!(limits.max_reply_depth, 0);
    assert_eq!(limits.max_concurrent.get(), u32::MAX);
    assert_eq!(
        limits.expires_at,
        "2026-11-02T00:00:00Z".parse::<UtcTimestamp>().unwrap()
    );
    // Membership can match while depth, wall/budget and current time independently
    // prevent any actual execution. It is deliberately not admission.
    let input = input();
    assert!(policy.matches_input_data(&input));
    for (field, replacement) in [
        ("enabled", json!(false)),
        ("disclose_full_input", json!(false)),
        ("tenant_id", json!(TenantId::new())),
        ("recipient_role", json!(AgentRoleId::new())),
        ("allowed_senders", json!([AgentRoleId::new()])),
        ("allowed_kinds", json!(["reply"])),
        ("max_input_bytes", json!(65535)),
    ] {
        let mut changed = configuration.clone();
        changed[field] = replacement;
        assert!(
            !parse(&changed).unwrap().matches_input_data(&input),
            "{field}"
        );
    }
    let mut padded = bytes.clone();
    padded.resize(MAX_MAILBOX_POLICY_JSON_BYTES, b' ');
    let full = MailboxPolicy::parse(&padded).unwrap();
    assert!(full.matches_input_data(&input));
    assert_ne!(full.digest(), policy.digest());
    padded.push(b' ');
    assert!(MailboxPolicy::parse(&padded).is_err());
    assert!(MailboxPolicy::parse(b"").is_err());
    assert!(MailboxPolicy::parse(b"{} {}").is_err());
    for (pointer, replacement) in [
        ("/version", json!(2)),
        ("/enabled", json!(1)),
        ("/disclose_full_input", json!("true")),
        ("/tenant_id", Value::Null),
        ("/allowed_senders", json!([])),
        ("/allowed_kinds", json!([])),
        (
            "/allowed_senders",
            json!([policy.allowed_senders()[0], policy.allowed_senders()[0]]),
        ),
        ("/allowed_kinds", json!(["question", "question"])),
        ("/allowed_kinds", json!(["invitation"])),
        ("/max_input_bytes", json!(0)),
        ("/max_answer_bytes", json!(65537)),
        ("/limits/per_attempt/calls", json!(0)),
        ("/limits/per_attempt/input_tokens", Value::Null),
        ("/limits/per_attempt/wall_clock_seconds", json!(0)),
        ("/limits/per_root/calls", json!(0)),
        ("/limits/max_concurrent", json!(0)),
        (
            "/limits/expires_at",
            configuration["limits"]["issued_at"].clone(),
        ),
        ("/runtime_profile", json!("/outside/runtime.json")),
        ("/provider_profile", json!("target/../provider.json")),
        ("/runtime_profile", json!("target/.git/runtime.json")),
        ("/provider_profile", json!("target//provider.json")),
    ] {
        let mut changed = configuration.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        assert!(parse(&changed).is_err(), "{pointer}");
    }
    for field in [
        "version",
        "enabled",
        "disclose_full_input",
        "tenant_id",
        "recipient_role",
        "allowed_senders",
        "allowed_kinds",
        "runtime_profile",
        "provider_profile",
        "max_input_bytes",
        "max_answer_bytes",
        "limits",
    ] {
        let mut changed = configuration.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert!(parse(&changed).is_err(), "missing {field}");
    }
    let mut excess = configuration.clone();
    excess["allowed_senders"] = json!((0..33).map(|_| AgentRoleId::new()).collect::<Vec<_>>());
    assert!(parse(&excess).is_err());
    excess["allowed_senders"].as_array_mut().unwrap().pop();
    assert_eq!(parse(&excess).unwrap().allowed_senders().len(), 32);
    for (pointer, key) in [
        ("", "node_id"),
        ("/limits", "profile"),
        ("/limits/per_attempt", "extra"),
    ] {
        let mut changed = configuration.clone();
        changed
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.into(), json!("participant-controlled-secret"));
        let error = parse(&changed).unwrap_err();
        assert_eq!(error.to_string(), "invalid bounded mailbox policy data");
        assert!(!format!("{error:?}").contains("secret"));
    }
    let text = String::from_utf8(bytes).unwrap();
    for (original, duplicate) in [
        ("\"enabled\":true", "\"enabled\":true,\"enabled\":true"),
        (
            "\"max_reply_depth\":0",
            "\"max_reply_depth\":0,\"max_reply_depth\":0",
        ),
        ("\"calls\":1", "\"calls\":1,\"calls\":1"),
    ] {
        assert!(text.contains(original));
        assert!(MailboxPolicy::parse(text.replacen(original, duplicate, 1).as_bytes()).is_err());
    }
    for scalar in [
        "-1",
        "1.0",
        "true",
        "\"1\"",
        "18446744073709551616",
        "1e999",
    ] {
        let scalar = text.replacen("\"calls\":1", &format!("\"calls\":{scalar}"), 1);
        assert!(MailboxPolicy::parse(scalar.as_bytes()).is_err());
    }
    println!("mailbox local policy DATA witness: closed bounded8192 version1, explicit enabled/disclosure/identity/sender/kind/full64KiB cap match only; independent finite root/attempt zero-max counts/depth/slots/window retained, canonical relative unopened profile names and exact-byte digest correlation; unknown/duplicate/missing/scalar/oversize/path refusals; no file/profile/key/journal/worker/owner/current authority or execution");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod files;
